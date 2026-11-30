#![cfg(target_os = "macos")]

use assert_cmd::cargo::cargo_bin_cmd;
use std::{fs, time::Duration};

#[test]
fn an_old_macos_record_with_a_live_pid_stays_for_manual_close() {
    let dir = tempfile::tempdir().unwrap();
    let session = dir.path().join("bykit/sessions/old");
    fs::create_dir_all(&session).unwrap();
    let pid = std::process::id();
    let record = session.join("session.json");
    let old = format!(r#"{{"pid":{pid},"started":123,"target":"T"}}"#);
    fs::write(&record, &old).unwrap();

    for flag in ["--tabs", "--close"] {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(dir.path())
            .env("XDG_STATE_HOME", dir.path())
            .env("BYKIT_STATS", "off")
            .args(["page", "--session", "old", flag])
            .timeout(Duration::from_secs(10))
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!(
                "pid {pid} has an older macOS start record; close the browser manually"
            )),
            "{stderr}"
        );
        assert_eq!(fs::read_to_string(&record).unwrap(), old);
    }
}
