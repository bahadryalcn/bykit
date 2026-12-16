//! Git for Windows normally starts a second git.exe. Only skip a launcher
//! whose exact target selection and environment we can reproduce.
use crate::sha256::Sha256;
use std::{env, fs, io::Read, path::Path, process::Command};

// Git for Windows 2.56.1.windows.1 x64, cmd/git.exe (UCRT64).
// Check git-wrapper.c setup_environment and the trace2 parity test before
// admitting another build. Never select a sibling based on its name alone.
const LAUNCHER: &str = "177bc8a9af84fa3a400c694c975fda731d048279c074e1a93947ce8b067ebb48";

fn known_launcher(path: &Path) -> Option<()> {
    // The wrapper resolves links before looking for its installation root.
    // Decline aliases, relative paths, UNC shares and extended paths.
    let name = path.to_str()?;
    if !path.is_absolute() || name.starts_with('\\') || !name.ends_with(r"\cmd\git.exe") {
        return None;
    }
    let resolved = path.canonicalize().ok()?;
    if resolved.to_str()?.strip_prefix(r"\\?\")? != name {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() != 44_872 {
        return None;
    }
    let mut bytes = Vec::with_capacity(44_872);
    file.take(44_872 + 1).read_to_end(&mut bytes).ok()?;
    let mut hash = Sha256::new();
    hash.update(&bytes);
    (data_encoding::HEXLOWER.encode(&hash.finalize()) == LAUNCHER).then_some(())
}

fn home() -> Option<String> {
    if env::var_os("HOME").is_some() {
        return env::var("HOME").ok();
    }
    // For roaming profiles or nonstandard home directories let the wrapper
    // choose between HOMEDRIVE/HOMEPATH and USERPROFILE.
    let home = env::var("USERPROFILE").ok()?;
    let drive_home = env::var("HOMEDRIVE").ok()? + &env::var("HOMEPATH").ok()?;
    (home == drive_home
        && !home.to_ascii_lowercase().ends_with(r"\system32")
        && Path::new(&home).is_dir())
    .then_some(home)
}

pub(super) fn direct(launcher: &Path) -> Option<Command> {
    known_launcher(launcher)?;
    let root = launcher.parent()?.parent()?;
    let bin = root.join(r"ucrt64\bin");
    let exe = bin.join("git.exe");
    let usr = root.join(r"usr\bin");
    if root.join(r"etc\git-bash.config").try_exists().ok()? || !exe.is_file() || !usr.is_dir() {
        return None;
    }
    let home = home()?;
    let root = root.to_str()?;
    if !Path::new(&home).is_absolute()
        || home.ends_with(['\\', '/'])
        || home.contains(';')
        || root.contains(';')
        || home.encode_utf16().count() >= 4089
        || root.encode_utf16().count() > 240
    {
        return None;
    }
    // Match the launcher's order, including HOME\bin *after* Git's tools.
    // Keep the existing PATH suffix verbatim, including quoting and empty entries.
    let mut path = bin.into_os_string();
    path.push(";");
    path.push(usr);
    path.push(";");
    path.push(&home);
    path.push(r"\bin;");
    path.push(env::var_os("PATH")?);
    let mut cmd = Command::new(exe);
    cmd.env("HOME", home)
        .env("MSYSTEM", "UCRT64")
        .env("PATH", path);
    if env::var_os("PLINK_PROTOCOL").is_none() {
        cmd.env("PLINK_PROTOCOL", "ssh");
    }
    Some(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_launcher_with_the_same_layout_and_size_is_not_bypassed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for dir in ["cmd", r"usr\bin", r"ucrt64\bin"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        let launcher = root.join(r"cmd\git.exe");
        fs::write(&launcher, vec![0; 44_872]).unwrap();
        fs::write(root.join(r"ucrt64\bin\git.exe"), b"other").unwrap();
        assert!(direct(&launcher).is_none());
        assert!(direct(Path::new(r".\cmd\git.exe")).is_none());
    }

    #[test]
    fn installed_launcher_and_direct_git_have_the_same_helper_environment() {
        use std::collections::BTreeMap;
        use std::os::windows::process::CommandExt;

        fn trace(mut cmd: Command) -> BTreeMap<String, String> {
            let output = cmd
                .creation_flags(0x08000000)
                .env("GIT_TRACE2_EVENT", "1")
                .env(
                    "GIT_TRACE2_ENV_VARS",
                    "PATH,HOME,MSYSTEM,PLINK_PROTOCOL,GIT_EXEC_PATH,MSYS",
                )
                .arg("--version")
                .output()
                .unwrap();
            assert!(output.status.success());
            let mut vars = BTreeMap::new();
            for line in output.stderr.split(|&b| b == b'\n') {
                let Ok(event) = serde_json::from_slice::<serde_json::Value>(line) else {
                    continue;
                };
                if event["event"] == "def_param" {
                    vars.insert(event["param"].to_string(), event["value"].to_string());
                }
            }
            assert!(vars.contains_key("\"PATH\""));
            vars
        }

        let launcher = crate::files::formatter_program("git");
        // Portable Git, unrecognized releases and custom setups use the normal path.
        let Some(cmd) = direct(&launcher) else {
            return;
        };
        assert_ne!(cmd.get_program(), launcher);
        assert!(trace(Command::new(&launcher)) == trace(cmd));

        // The wrapper may read installation-specific MSYS settings.
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for dir in ["cmd", "etc", r"usr\bin", r"ucrt64\bin"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        let copy = root.join(r"cmd\git.exe");
        fs::copy(launcher, &copy).unwrap();
        assert!(direct(&copy).is_none());
        fs::write(root.join(r"ucrt64\bin\git.exe"), b"fixture").unwrap();
        assert!(direct(&copy).is_some());
        fs::write(root.join(r"etc\git-bash.config"), b"MSYS=fixture").unwrap();
        assert!(direct(&copy).is_none());
    }
}
