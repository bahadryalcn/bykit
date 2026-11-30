//! A "browser" that never becomes ready, built by `tests/capture.rs`. It starts a child that
//! keeps a file in the profile open, writes both pids to `FAKE_PIDS`, and then, as
//! `FAKE_MODE` says, hangs, exits, or names a DevTools port that nobody listens on.
use std::{
    env, fs,
    path::Path,
    process::{exit, id, Command, Stdio},
    thread::sleep,
    time::Duration,
};

fn main() {
    let profile = env::args()
        .find_map(|arg| arg.strip_prefix("--user-data-dir=").map(str::to_owned))
        .expect("a profile");
    let held = Path::new(&profile).join("held");
    if env::args().any(|arg| arg == "--child") {
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true);
        #[cfg(windows)]
        {
            // Nobody can delete the file, or the profile, while this process runs.
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        let _held = options.open(held).expect("a file in the profile");
        sleep(Duration::from_secs(60));
        return;
    }
    let child = Command::new(env::current_exe().unwrap())
        .args(["--child", &format!("--user-data-dir={profile}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    while !held.exists() {
        sleep(Duration::from_millis(10));
    }
    fs::write(
        env::var_os("FAKE_PIDS").unwrap(),
        format!("{} {}", id(), child.id()),
    )
    .unwrap();
    match env::var("FAKE_MODE").as_deref() {
        Ok("exit") => exit(3),
        Ok("refuse") => {
            let port = Path::new(&profile).join("DevToolsActivePort");
            fs::write(port, "1\n/devtools/browser/fake\n").unwrap();
        }
        _ => {}
    }
    sleep(Duration::from_secs(60));
}
