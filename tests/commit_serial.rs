//! `commit` renames in path order and stops at the first failure: files after it are never
//! replaced, so a rollback cannot overwrite a change someone else made to them meanwhile.
#![cfg(windows)]

use assert_cmd::cargo::cargo_bin_cmd;
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime},
};
use tempfile::tempdir;

#[test]
fn a_middle_rename_failure_leaves_later_files_untouched() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let names: Vec<String> = (0..40).map(|i| format!("d{}/f{i:02}.txt", i % 4)).collect();
    let mut sorted = names.clone();
    sorted.sort();
    // an old timestamp survives only on files that were never renamed over
    let old = SystemTime::now() - Duration::from_secs(3 * 24 * 3600);
    for name in &names {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "x one\r\nx two\r\n").unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    let locked_at = sorted.len() / 2;
    let locked = dir.path().join(&sorted[locked_at]);
    let original = fs::metadata(&locked).unwrap().permissions();
    let mut readonly = original.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&locked, readonly).unwrap();

    let output = cargo_bin_cmd!("bykit")
        .current_dir(dir.path())
        .env("APPDATA", home.path())
        .env("LOCALAPPDATA", home.path())
        .args(["replace", "x", "y", ".", "--apply"])
        .output()
        .unwrap();
    fs::set_permissions(&locked, original).unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains(&format!("{}: ", sorted[locked_at])),
        "{stderr}"
    );
    assert!(stderr.contains("rollback errors: []"), "{stderr}");
    for (index, name) in sorted.iter().enumerate() {
        let path = dir.path().join(name);
        assert_eq!(fs::read(&path).unwrap(), b"x one\r\nx two\r\n", "{name}");
        if index >= locked_at {
            assert_eq!(modified(&path), old, "{name} must never be replaced");
        } else {
            assert_ne!(modified(&path), old, "{name} must be restored by rename");
        }
    }
    let mut left = Vec::new();
    for sub in 0..4 {
        left.extend(fs::read_dir(dir.path().join(format!("d{sub}"))).unwrap());
    }
    assert_eq!(left.len(), names.len(), "temporaries must be removed");
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}
