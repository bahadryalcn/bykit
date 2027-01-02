//! `bykit update`: replace a standalone binary with the latest release and refresh the global
//! guides that bykit wrote. The work is done by the published install script, which checks the
//! archive against the release checksums.
use crate::{failed, input, jobs, process, setup, Result};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

#[derive(clap::Args)]
pub struct Args {
    /// Only say whether a newer release exists
    #[arg(long, conflicts_with = "auto")]
    pub check: bool,
    /// Look for a release once a day, in the background after a bykit call (default: off)
    #[arg(long, value_name = "on|off", value_parser = ["on", "off"])]
    pub auto: Option<String>,
}

const LATEST: &str = "https://github.com/bahadryalcn/bykit/releases/latest";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
#[cfg(windows)]
const INSTALLER: (&str, &str) = (".ps1", include_str!("../site/install.ps1"));
#[cfg(unix)]
const INSTALLER: (&str, &str) = (".sh", include_str!("../site/install.sh"));

pub fn run(args: &Args) -> Result<String> {
    let current = env!("CARGO_PKG_VERSION");
    if args.auto.as_deref() == Some("off") {
        return match fs::remove_file(auto_file()?) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok("automatic updates: off".into()),
        };
    }
    let latest = latest()?;
    let newer = version(&latest) > version(current);
    if args.check {
        return Ok(if newer {
            format!("bykit {current} is installed, {latest} is available: bykit update")
        } else {
            format!("bykit {current} is up to date")
        });
    }
    let exe = own_binary()?;
    if let Some(advice) = managed(&exe, &latest) {
        return Err(input(advice));
    }
    let mut report = if newer {
        install(&exe, &latest)?;
        format!("updated bykit {current} to {latest}: {}", exe.display())
    } else {
        format!("bykit {current} is up to date")
    };
    // The new binary writes its own guide text. Only guides that already exist are touched;
    // MCP entries and hooks stay as they are.
    let agents = setup::guided_agents()?;
    if !agents.is_empty() {
        let mut command = vec![exe.to_string_lossy().into_owned(), "setup".into()];
        command.extend(["--global", "--no-mcp", "--no-hooks"].map(String::from));
        for agent in agents {
            command.extend(["--agent".into(), agent.name().into()]);
        }
        report.push('\n');
        report.push_str(process::output(&command, 60)?.text.trim_end());
    }
    if args.auto.is_some() {
        let file = auto_file()?;
        fs::create_dir_all(file.parent().expect("state file has a parent"))?;
        fs::write(file, "")?;
        report.push_str("\nautomatic updates: on, checked once a day");
    }
    Ok(report)
}

/// Start the daily update when it was turned on. One file lookup when it is off.
pub fn background() {
    // `state_directory` may create folders on Unix, so it is asked only when the file may exist.
    #[cfg(unix)]
    {
        let base = |name: &str, below: &str| Some(PathBuf::from(env::var_os(name)?).join(below));
        if ![base("XDG_STATE_HOME", ""), base("HOME", ".local/state")]
            .into_iter()
            .flatten()
            .any(|state| state.join("bykit/update/auto").is_file())
        {
            return;
        }
    }
    let Ok(file) = auto_file() else { return };
    if crate::config::absent(&file) {
        return;
    }
    let due = fs::metadata(&file)
        .and_then(|meta| meta.modified())
        .is_ok_and(|at| {
            SystemTime::now()
                .duration_since(at)
                .is_ok_and(|age| age > DAY)
        });
    // Written first, so that calls running at the same time do not start it too.
    if !due || fs::write(&file, "").is_err() {
        return;
    }
    if let (Ok(exe), Ok(log)) = (own_binary(), fs::File::create(file.with_extension("log"))) {
        let _ = jobs::spawn_command(&[exe.to_string_lossy().into_owned(), "update".into()], &log);
    }
}

fn auto_file() -> Result<PathBuf> {
    Ok(process::state_directory("update")?.join("auto"))
}

fn own_binary() -> Result<PathBuf> {
    let exe = env::current_exe()?;
    // Homebrew and npm put a link on PATH. Windows would answer with a `\\?\` path.
    Ok(if cfg!(unix) { exe.canonicalize()? } else { exe })
}

/// How to update a copy that a package manager or Bycoda owns.
fn managed(exe: &Path, latest: &str) -> Option<String> {
    let has = |name: &str| exe.components().any(|part| part.as_os_str() == name);
    if has(".bycoda-host") {
        Some("Bycoda updates this copy itself; run the bykit on your PATH instead".into())
    } else if has("node_modules") {
        Some(format!("installed with npm; update with: npm install -g https://github.com/bahadryalcn/bykit/releases/download/v{latest}/bykit-{latest}.tgz"))
    } else if has("Cellar") {
        Some("installed with Homebrew; update with: brew update && brew upgrade bykit".into())
    } else if exe.file_stem().is_none_or(|name| name != "bykit") {
        Some(format!("{} is not named bykit", exe.display()))
    } else {
        None
    }
}

fn latest() -> Result<String> {
    if let Ok(chosen) = env::var("BYKIT_VERSION") {
        let chosen = chosen.trim_start_matches('v');
        return version(chosen)
            .map(|_| chosen.into())
            .ok_or_else(|| input("BYKIT_VERSION is not a version such as 0.4.36"));
    }
    // The latest release redirects to an address that ends in its tag: no token, no rate limit.
    let sink = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let command = [
        "curl",
        "-fsSLI",
        "--max-time",
        "20",
        "-o",
        sink,
        "-w",
        "%{url_effective}",
        LATEST,
    ];
    let url = process::output(&command.map(String::from), 30)?.text;
    url.trim()
        .rsplit_once("/v")
        .map(|(_, tag)| tag.to_owned())
        .filter(|tag| version(tag).is_some())
        .ok_or_else(|| {
            failed(format!(
                "could not read the latest version from {}",
                url.trim()
            ))
        })
}

/// Ordered so that a preview comes before the release with the same number.
fn version(text: &str) -> Option<([u32; 3], bool)> {
    let (numbers, preview) = text
        .split_once('-')
        .map_or((text, false), |(n, _)| (n, true));
    let parts: Vec<u32> = numbers
        .split('.')
        .map(|n| n.parse().ok())
        .collect::<Option<_>>()?;
    Some((parts.try_into().ok()?, !preview))
}

fn install(exe: &Path, latest: &str) -> Result<()> {
    let mut script = tempfile::Builder::new().suffix(INSTALLER.0).tempfile()?;
    script.write_all(INSTALLER.1.as_bytes())?;
    // Closed before the shell opens it, which Windows needs.
    let script = script.into_temp_path();
    let mut command = if cfg!(windows) {
        let mut command = std::process::Command::new("powershell.exe");
        command.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ]);
        // PowerShell 7 hands down module folders that Windows PowerShell cannot load.
        command.env_remove("PSModulePath");
        command
    } else {
        std::process::Command::new("sh")
    };
    let result = command
        .arg(&script)
        .env("BYKIT_VERSION", latest)
        .env("BYKIT_INSTALL_DIR", exe.parent().unwrap_or(exe))
        .env("BYKIT_NO_SETUP", "1")
        .stdin(std::process::Stdio::null())
        .output()?;
    if result.status.success() {
        return Ok(());
    }
    Err(failed(format!(
        "update failed: {}",
        String::from_utf8_lossy(&result.stderr).trim()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_ordered_by_number_and_previews_come_first() {
        assert!(version("0.4.10") > version("0.4.9"));
        assert!(version("0.4.30") > version("0.4.30-preview.46"));
        assert!(version("0.4.30-preview.46") > version("0.4.29"));
        assert_eq!(version("latest"), None);
        assert_eq!(version("1.2"), None);
    }

    #[test]
    fn copies_with_another_owner_are_left_to_it() {
        for (path, advice) in [
            ("/h/.bycoda-host/bin/bykit", "Bycoda"),
            ("/usr/lib/node_modules/bykit/bin/bykit", "npm install -g"),
            (
                "/opt/homebrew/Cellar/bykit/0.4.36/bin/bykit",
                "brew upgrade",
            ),
            ("/h/bin/other", "not named bykit"),
        ] {
            assert!(
                managed(Path::new(path), "0.4.36").unwrap().contains(advice),
                "{path}"
            );
        }
        assert_eq!(managed(Path::new("/h/.cargo/bin/bykit"), "0.4.36"), None);
    }
}
