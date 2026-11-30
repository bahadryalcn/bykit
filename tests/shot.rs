use assert_cmd::cargo::cargo_bin_cmd;
use std::path::Path;
use tempfile::tempdir;

fn write_png(path: &Path, width: u32, height: u32, paint: impl Fn(u32, u32) -> [u8; 4]) {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(&paint(x, y));
        }
    }
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
}

fn bykit(dir: &Path, args: &[&str]) -> (i32, String) {
    let output = cargo_bin_cmd!("bykit")
        // Keep test calls out of the real stats log.
        .env("BYKIT_STATS", "off")
        .env("LOCALAPPDATA", dir.join("state"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("APPDATA", dir.join("config"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code().unwrap_or(-1), text)
}

#[test]
fn shot_inspects_compares_and_crops() {
    let dir = tempdir().unwrap();
    let white = |_, _| [255, 255, 255, 255];
    write_png(&dir.path().join("blank.png"), 40, 30, white);
    write_png(&dir.path().join("after.png"), 40, 30, |x, y| {
        if (10..12).contains(&x) && y == 5 {
            [255, 0, 0, 255]
        } else if x == 39 && y == 29 {
            [250, 250, 250, 255] // within the default tolerance
        } else {
            [255, 255, 255, 255]
        }
    });
    write_png(&dir.path().join("small.png"), 4, 3, white);
    write_png(&dir.path().join("screen.png"), 320, 240, white);

    // A small solid image is a plausible crop; only a screen-sized one is flagged as blank.
    let (code, text) = bykit(dir.path(), &["shot", "blank.png"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text.trim_end(), "40×30 px\ncolors: #ffffff 100.0%");
    let (_, text) = bykit(dir.path(), &["shot", "screen.png"]);
    assert!(text.contains("likely a blank"), "{text}");

    let (code, text) = bykit(
        dir.path(),
        &[
            "shot",
            "blank.png",
            "--compare",
            "after.png",
            "--out",
            "diff.png",
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.trim_end(),
        "2 pixels differ (0.2%), tolerance 8\nchanged region: x 10, y 5, 2×1 px\nchanged pixels: before #ffffff 100.0% → after #ff0000 100.0%\ndiff image: diff.png"
    );
    let (_, text) = bykit(dir.path(), &["shot", "diff.png"]);
    assert!(text.starts_with("40×30 px"), "{text}");

    let (_, text) = bykit(dir.path(), &["shot", "blank.png", "--compare", "small.png"]);
    assert_eq!(text.trim_end(), "sizes differ: 40×30 vs 4×3 px");

    let (code, text) = bykit(
        dir.path(),
        &[
            "shot",
            "after.png",
            "--crop",
            "8,4,6,3",
            "--out",
            "crop.png",
        ],
    );
    assert_eq!(code, 0, "{text}");
    let (_, text) = bykit(dir.path(), &["shot", "crop.png"]);
    assert!(
        text.starts_with("6×3 px\ncolors: #ffffff 88.9% · #ff0000 11.1%"),
        "{text}"
    );

    for args in [
        &[
            "shot",
            "after.png",
            "--crop",
            "35,0,10,10",
            "--out",
            "x.png",
        ][..],
        &["shot", "after.png", "--crop", "1,2"],
        &["shot", "missing.png"],
    ] {
        let (code, text) = bykit(dir.path(), args);
        assert_eq!(code, 2, "{args:?}: {text}");
    }
}
