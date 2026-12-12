//! Screenshot a URL with an installed Chromium-family browser over the DevTools protocol.
//!
//! Transport is a websocket on `--remote-debugging-port=0` (the browser writes the chosen port
//! to `DevToolsActivePort` in the profile), not `--remote-debugging-pipe`: the pipe needs
//! inherited fds 3 and 4, which `std::process::Command` cannot hand over on Windows. The port
//! listens on 127.0.0.1 only and lives as long as the throwaway profile.
use crate::{failed, files, input, output, page, page::network, port, Error, Result};
use serde::{
    de::{DeserializeOwned, IgnoredAny},
    Deserialize,
};
use serde_json::{json, Map, Value};
use std::{
    fs,
    io::{self, Write as _},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};
use tungstenite::{Message, Utf8Bytes, WebSocket};

pub(crate) mod annotation;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// What to do with a JavaScript dialog that opens on the page.
#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub enum OnDialog {
    #[default]
    Leave,
    Dismiss,
    Accept,
}

pub struct Options<'a> {
    pub url: Option<&'a str>,
    pub out: &'a Path,
    pub sizes: Vec<(u32, u32)>,
    pub themes: Vec<Theme>,
    pub selector: Option<&'a str>,
    pub wait_ms: u64,
    pub wait_for: Option<&'a str>,
    pub full_page: bool,
    pub reduced_motion: bool,
    pub timeout: Duration,
}

pub fn is_url(text: &str) -> bool {
    ["http://", "https://", "file://"].iter().any(|scheme| {
        text.len() > scheme.len() && text[..scheme.len()].eq_ignore_ascii_case(scheme)
    })
}

/// `1280x900,800x900`; a bare width keeps the default 900 px height.
pub fn parse_sizes(spec: &str) -> Result<Vec<(u32, u32)>> {
    let bad = || input("--size expects WIDTHxHEIGHT[,WIDTHxHEIGHT…], e.g. 1280x900,800x900");
    let mut sizes = Vec::new();
    for part in spec.split(',') {
        let part = part.trim().to_ascii_lowercase();
        let (width, height) = match part.split_once('x') {
            Some((w, h)) => (w, h),
            None => (part.as_str(), "900"),
        };
        let (width, height): (u32, u32) = (
            width.parse().map_err(|_| bad())?,
            height.parse().map_err(|_| bad())?,
        );
        if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
            return Err(input("--size width and height must be 1-16384 px"));
        }
        if !sizes.contains(&(width, height)) {
            sizes.push((width, height));
        }
    }
    Ok(sizes)
}

/// `light,dark`; empty means "leave the browser default".
pub fn parse_themes(spec: &str) -> Result<Vec<Theme>> {
    let mut themes = Vec::new();
    for part in spec.split(',') {
        let theme = match part.trim().to_ascii_lowercase().as_str() {
            "light" => Theme::Light,
            "dark" => Theme::Dark,
            other => {
                return Err(input(format!(
                    "--theme expects light or dark (comma separated), got `{other}`"
                )))
            }
        };
        if !themes.contains(&theme) {
            themes.push(theme);
        }
    }
    Ok(themes)
}

/// One file per theme × size: `a.png` alone, else `a-dark-1280.png`. The size part is the
/// width, or `WxH` when two sizes share a width.
pub fn output_names(
    out: &Path,
    sizes: &[(u32, u32)],
    themes: &[Theme],
) -> Vec<(PathBuf, Option<Theme>, (u32, u32))> {
    let stem = out
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "shot".into());
    let widths_unique = sizes
        .iter()
        .all(|a| sizes.iter().filter(|b| b.0 == a.0).count() == 1);
    let mut names = Vec::new();
    let theme_options: Vec<Option<Theme>> = if themes.is_empty() {
        vec![None]
    } else {
        themes.iter().copied().map(Some).collect()
    };
    for theme in theme_options {
        for &(width, height) in sizes {
            let mut name = stem.clone();
            if themes.len() > 1 {
                name.push('-');
                name.push_str(theme.map_or("", Theme::name));
            }
            if sizes.len() > 1 {
                name.push_str(&if widths_unique {
                    format!("-{width}")
                } else {
                    format!("-{width}x{height}")
                });
            }
            let file = format!("{name}.png");
            names.push((out.with_file_name(file), theme, (width, height)));
        }
    }
    names
}

/// Element box in page CSS pixels, or `None` when the selector matches nothing.
fn element_box(tab: &mut Tab, selector: &str) -> Result<Option<[f64; 4]>> {
    let selector = serde_json::to_string(selector)?;
    let value = tab
        .eval(format!(
            "(()=>{{const e=document.querySelector({selector});if(!e)return null;\
             e.scrollIntoView({{block:'nearest',inline:'nearest'}});\
             const r=e.getBoundingClientRect();\
             return [r.x+scrollX,r.y+scrollY,r.width,r.height]}})()"
        ))
        .map_err(|e| invalid_selector(e, "--selector", &selector))?;
    Ok(value.as_array().map(|a| {
        let n = |i: usize| a[i].as_f64().unwrap_or(0.0);
        [n(0), n(1), n(2), n(3)]
    }))
}

/// Longest side of one captured piece. Beyond the graphics texture limit, usually 16,384
/// px, Chromium repeats the start of the page without an error; some limits are lower.
const MAX_PIECE: f64 = 8192.0;

/// Start and length of the pieces that cover `length` from `start`. All but the last are
/// whole pixels long, so their edges meet exactly, and none is tiny.
fn pieces(start: f64, length: f64) -> Vec<(f64, f64)> {
    let count = (length / MAX_PIECE).ceil().max(1.0);
    let step = (length / count).ceil();
    (0..count as usize)
        .map(|n| {
            let offset = n as f64 * step;
            (start + offset, step.min(length - offset))
        })
        .collect()
}

/// A PNG of the viewport or, with `clip` (`[x, y, width, height]`), of that part of the page.
pub(crate) fn screenshot(tab: &mut Tab, clip: Option<[f64; 4]>) -> Result<Vec<u8>> {
    let mut take = |params: Value| -> Result<Vec<u8>> {
        let shot = tab.call("Page.captureScreenshot", params)?;
        data_encoding::BASE64
            .decode(shot["data"].as_str().unwrap_or_default().as_bytes())
            .map_err(|e| failed(format!("browser returned an invalid screenshot: {e}")))
    };
    let Some([x, y, width, height]) = clip else {
        return take(json!({"format": "png"}));
    };
    let most = crate::shot::MAX_PIXELS;
    let too_large = |width: f64, height: f64| {
        page::because(
            "refused",
            failed(format!(
                "a capture of {width}×{height} px is too large (at most {most} pixels): \
                 capture a smaller part with --selector"
            )),
        )
    };
    // Before any part is taken, as each can need a lot of memory.
    let (whole_width, whole_height) = (width.ceil(), height.ceil());
    if whole_width * whole_height > most as f64 {
        return Err(too_large(whole_width, whole_height));
    }
    let mut rows = Vec::new();
    for (y, height) in pieces(y, height) {
        let mut row = Vec::new();
        for (x, width) in pieces(x, width) {
            row.push(take(json!({
                "format": "png",
                "clip": {"x": x, "y": y, "width": width, "height": height, "scale": 1},
                "captureBeyondViewport": true,
            }))?);
        }
        rows.push(row);
    }
    let png = if rows.len() == 1 && rows[0].len() == 1 {
        rows.remove(0).remove(0)
    } else {
        crate::shot::join(rows)?
    };
    // The browser can round the size up further, and `shot` must be able to read its files.
    let (width, height) = png_size(&png);
    if u64::from(width) * u64::from(height) > most {
        return Err(too_large(f64::from(width), f64::from(height)));
    }
    Ok(png)
}

pub(crate) fn validate_evidence_path(path: &Path, size: (u32, u32)) -> Result<()> {
    validate_png_path(path, size, "--evidence")
}

pub(crate) fn validate_png_path(path: &Path, size: (u32, u32), flag: &str) -> Result<()> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return Err(input(format!("{flag} needs a .png output path")));
    }
    if u64::from(size.0) * u64::from(size.1) > crate::shot::MAX_PIXELS {
        return Err(input(format!("{flag} viewport is too large")));
    }
    let parent = output_parent(path);
    if !parent.is_dir() {
        return Err(input(format!(
            "{flag}: directory {} does not exist",
            parent.display()
        )));
    }
    match std::fs::symlink_metadata(path) {
        Ok(_) => Err(input(format!("{flag}: {} already exists", path.display()))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failed(format!("{flag} {}: {error}", path.display()))),
    }
}

fn output_parent(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

pub(crate) fn save_evidence_png(tab: &mut Tab, path: &Path) -> Result<()> {
    let png = screenshot(tab, None)?;
    let (width, height) = png_size(&png);
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") || width == 0 || height == 0 {
        return Err(failed("browser returned an invalid evidence PNG"));
    }
    save_new_png(path, &png, "--evidence")
}

pub(crate) fn save_new_png(path: &Path, png: &[u8], flag: &str) -> Result<()> {
    use std::io::Write;
    let mut temporary = tempfile::NamedTempFile::new_in(output_parent(path))?;
    temporary.write_all(png)?;
    temporary
        .persist_noclobber(path)
        .map_err(|err| failed(format!("{flag} {}: {}", path.display(), err.error)))?;
    Ok(())
}

pub(crate) fn png_size(bytes: &[u8]) -> (u32, u32) {
    let at = |i: usize| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap_or([0; 4]));
    if bytes.len() >= 24 {
        (at(16), at(20))
    } else {
        (0, 0)
    }
}

pub fn run(options: &Options) -> Result<String> {
    one_shot(options.timeout, OnDialog::Dismiss, |tab| {
        capture(tab, options, false)
    })
}

/// Take the screenshots. The output is a line for each file, then the section about
/// dialogs if any opened.
pub fn capture(tab: &mut Tab, options: &Options, session: bool) -> Result<String> {
    let mut written = Vec::new();
    match capture_files(tab, options, session, &mut written) {
        Ok(mut lines) => {
            lines.extend(tab.finish_dialogs());
            Ok(lines.join("\n"))
        }
        Err(mut e) => {
            if !written.is_empty() {
                e.message.push_str("\nwritten before the error: ");
                e.message.push_str(&written.join(", "));
            }
            Err(tab.finish_failed(e))
        }
    }
}

/// The output lines. `written` gets the path of each file once it is in place, so that a
/// later error can name them.
fn capture_files(
    tab: &mut Tab,
    options: &Options,
    session: bool,
    written: &mut Vec<String>,
) -> Result<Vec<String>> {
    let names = output_names(options.out, &options.sizes, &options.themes);
    let grouped = names.len() > 1
        && names
            .iter()
            .all(|(path, _, _)| path.parent() == names[0].0.parent());
    let directory = names
        .first()
        .and_then(|(path, _, _)| path.parent())
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut lines = if grouped {
        vec![format!(
            "{} files in {}",
            names.len(),
            files::display(directory)
        )]
    } else {
        Vec::new()
    };
    if let Some(parent) = options.out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    for (index, (path, theme, (width, height))) in names.into_iter().enumerate() {
        tab.emulate((width, height), theme, options.reduced_motion)
            .map_err(|e| e.in_phase("tab_setup"))?;
        if let Some(url) = options.url.filter(|_| !session || index == 0) {
            tab.load(url)?;
        }
        if let Some(wait_for) = options.wait_for {
            tab.wait_for(wait_for, "--wait-for")
                .map_err(|e| e.in_phase("selector"))?;
        }
        tab.pause(options.wait_ms).map_err(|e| e.in_phase("wait"))?;
        let mut clip = None;
        let mut boxed = None;
        if let Some(selector) = options.selector {
            let Some([x, y, w, h]) =
                element_box(tab, selector).map_err(|e| e.in_phase("selector"))?
            else {
                return Err(failed(format!(
                    "selector not found: {selector} (page: {})",
                    options.url.unwrap_or("current page")
                )));
            };
            if w < 1.0 || h < 1.0 {
                return Err(failed(format!(
                    "selector {selector} matched an element with no size ({w}×{h})"
                )));
            }
            boxed = Some([x, y, w, h]);
            clip = boxed;
        } else if options.full_page {
            let metrics = tab
                .call("Page.getLayoutMetrics", json!({}))
                .map_err(|e| e.in_phase("capture"))?;
            let size = &metrics["cssContentSize"];
            let (w, h) = (
                size["width"].as_f64().unwrap_or(width as f64).ceil(),
                size["height"].as_f64().unwrap_or(height as f64).ceil(),
            );
            clip = Some([0.0, 0.0, w, h]);
        }
        let bytes = screenshot(tab, clip).map_err(|e| e.in_phase("capture"))?;
        files::atomic_shared(&path, &bytes)?
            .persist(&path)
            .map_err(|e| failed(format!("{}: {}", files::display(&path), e.error)))?;
        written.push(files::display(&path));
        let (w, h) = png_size(&bytes);
        let shown = if grouped {
            Path::new(path.file_name().unwrap_or_default())
        } else {
            &path
        };
        let mut line = format!("{}: {w}×{h} px", files::display(shown));
        if let Some([x, y, bw, bh]) = boxed {
            line.push_str(&format!(
                " · {} at x {}, y {}, {}×{}",
                options.selector.unwrap_or_default(),
                x.round(),
                y.round(),
                bw.round(),
                bh.round()
            ));
        }
        lines.push(line);
    }
    Ok(lines)
}

mod cdp;
mod launch;
mod tab;
#[cfg(test)]
pub(crate) mod tests;

use cdp::DIALOG_GRACE;
pub(crate) use cdp::{timed_out, Browser};
#[cfg(test)]
use cdp::{Dialogs, Stream, MAX_DIALOGS, MAX_NAVIGATIONS};
#[cfg(test)]
use launch::discover;
pub use launch::find_browser;
pub(crate) use launch::{
    browser_args, from_now, one_shot, read_endpoint, remove_profile, report_leftovers,
};
pub use tab::{invalid_selector, Tab};
