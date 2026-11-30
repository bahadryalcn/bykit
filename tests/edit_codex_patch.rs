use assert_cmd::cargo::cargo_bin_cmd;
use std::{fs, path::Path, process::Output, time::Duration};
use tempfile::tempdir;

fn edit(root: &Path, patch: &str) -> Output {
    cargo_bin_cmd!("bykit")
        .current_dir(root)
        .env("APPDATA", root)
        .env("LOCALAPPDATA", root)
        .env("XDG_CONFIG_HOME", root)
        .env("XDG_STATE_HOME", root)
        .env("HOME", root)
        .arg("edit")
        .timeout(Duration::from_secs(30))
        .write_stdin(patch)
        .output()
        .unwrap()
}

#[test]
fn framed_patch_adds_and_updates() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("old.txt"), "one\nkeep\nthree\n").unwrap();
    let output = edit(
        root,
        "*** Begin Patch\n*** Add File: nested/new.txt\n+new\n+\n*** Update File: old.txt\n@@ ignored\n-one\n+first\n@@\n keep\n-three\n+third\n*** End Patch\n",
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read(root.join("nested/new.txt")).unwrap(), b"new\n\n");
    assert_eq!(
        fs::read(root.join("old.txt")).unwrap(),
        b"first\nkeep\nthird\n"
    );
}

#[test]
fn invalid_framed_patches_write_nothing() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("old.txt"), " exact\nrepeat\nrepeat\n").unwrap();
    let update = "*** Update File: old.txt";
    for (section, message) in [
        (
            "*** Delete File: old.txt".into(),
            "unsupported patch directive: *** Delete File:",
        ),
        (
            "*** Move to: other.txt".into(),
            "unsupported patch directive: *** Move to:",
        ),
        (
            "*** Something: old.txt".into(),
            "unsupported patch directive: *** Something:",
        ),
        (
            format!("{update}\n-repeat\n+new\n*** End of File"),
            "unsupported patch directive: *** End of File",
        ),
        (format!("{update}\n-exact\n+new"), "hunk matched 0 times"),
        (format!("{update}\n-repeat\n+new"), "hunk matched 2 times"),
        ("*** Add File: old.txt\n+new".into(), "file exists"),
    ] {
        let output = edit(
            root,
            &format!(
                "*** Begin Patch\n*** Add File: nested/new.txt\n+new\n{section}\n*** End Patch\n"
            ),
        );
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains(message));
        assert!(!root.join("nested").exists());
        assert_eq!(
            fs::read(root.join("old.txt")).unwrap(),
            b" exact\nrepeat\nrepeat\n"
        );
    }
}

#[test]
fn legacy_begin_patch_can_still_name_a_file() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("Begin Patch"), "old\n").unwrap();
    let output = edit(dir.path(), "*** Begin Patch\n-old\n+new\n");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read(dir.path().join("Begin Patch")).unwrap(), b"new\n");
}
