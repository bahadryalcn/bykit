use assert_cmd::cargo::cargo_bin_cmd;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::Duration,
};
use tempfile::tempdir;

fn edit_with(root: &Path, extra_args: &[&str], env: &[(&str, &str)], patch: &str) -> Output {
    let mut cmd = cargo_bin_cmd!("bykit");
    cmd.current_dir(root)
        .env("APPDATA", root)
        .env("LOCALAPPDATA", root)
        .env("XDG_CONFIG_HOME", root)
        .env("XDG_STATE_HOME", root)
        .env("HOME", root)
        .arg("edit")
        .args(extra_args)
        .timeout(Duration::from_secs(30))
        .write_stdin(patch);
    for (key, value) in env {
        cmd.env(key, value);
    }
    cmd.output().unwrap()
}

fn edit(root: &Path, patch: &str) -> Output {
    edit_with(root, &[], &[], patch)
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
            "*** Delete File: old.txt\n-exact".into(),
            "Delete File takes no content lines",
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
        (format!("{update}\n-absent\n+new"), "hunk matched 0 times"),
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

#[test]
fn unified_diff_updates_existing_files_with_unique_context() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("space name.txt"), "giriş\r\nönce\r\nson\r\n").unwrap();
    fs::write(root.join("second.txt"), "one\ntwo\nthree\n").unwrap();
    let patch = "diff --git a/space name.txt b/space name.txt\n\
                 index abcd..ef01 100644\n\
                 --- a/space name.txt\t\n+++ b/space name.txt\t\n\
                 @@ -1,2 +1,3 @@\n giriş\n-önce\n+sonra\n+ekle\n\
                 diff --git second.txt second.txt\n\
                 --- second.txt\n+++ second.txt\n\
                 @@ -1 +1 @@\n-one\n+first\n\
                 @@ -3 +3 @@\n-three\n+third\n";
    let output = edit(root, &patch.replace('\n', "\r\n"));
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read(root.join("space name.txt")).unwrap(),
        "giriş\r\nsonra\r\nekle\r\nson\r\n".as_bytes()
    );
    assert_eq!(
        fs::read(root.join("second.txt")).unwrap(),
        b"first\ntwo\nthird\n"
    );
}

#[test]
fn git_diff_requires_real_terminated_lines_and_keeps_batch_atomic() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let git = |args: &[&str]| {
        Command::new("git")
            .current_dir(root)
            .args(["-c", "core.autocrlf=false", "-c", "core.safecrlf=false"])
            .args(args)
            .output()
            .unwrap()
    };
    let assert_git = |args: &[&str]| {
        let output = git(args);
        assert!(output.status.success(), "{args:?}: {output:?}");
        output.stdout
    };
    assert_git(&["init", "-q"]);
    let blank = root.join("blank.txt");
    let newline = root.join("newline.txt");
    let other = root.join("other.txt");
    for (path, before) in [
        (&blank, "anchor\n\n"),
        (&newline, "old\n"),
        (&other, "other\n"),
    ] {
        fs::write(path, before).unwrap();
    }
    assert_git(&["add", "--", "blank.txt", "newline.txt", "other.txt"]);
    fs::write(&blank, "anchor\nupdated\n").unwrap();
    fs::write(&newline, "new\n").unwrap();
    fs::write(&other, "edited\n").unwrap();
    let patch = assert_git(&["diff", "--no-ext-diff", "--no-textconv", "--"]);
    fs::write(root.join("example.diff"), &patch).unwrap();
    let patch = String::from_utf8(patch).unwrap();
    for (blank_text, newline_text, diagnostic) in [
        ("anchor\n", "old\n", "hunk matched 0 times"),
        ("anchor\n\n", "old", "the final line has no newline"),
    ] {
        fs::write(&blank, blank_text).unwrap();
        fs::write(&newline, newline_text).unwrap();
        fs::write(&other, "other\n").unwrap();
        let checked = git(&["apply", "--check", "example.diff"]);
        assert!(!checked.status.success(), "{checked:?}");
        let output = edit(root, &patch);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(diagnostic), "{error}");
        assert_eq!(fs::read_to_string(&blank).unwrap(), blank_text);
        assert_eq!(fs::read_to_string(&newline).unwrap(), newline_text);
        assert_eq!(fs::read_to_string(&other).unwrap(), "other\n");
    }

    fs::write(&blank, "anchor\n\n").unwrap();
    fs::write(&newline, "old\n").unwrap();
    assert_git(&["apply", "--check", "example.diff"]);
    let output = edit(root, &patch);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(&blank).unwrap(), "anchor\nupdated\n");
    assert_eq!(fs::read_to_string(&newline).unwrap(), "new\n");
    assert_eq!(fs::read_to_string(&other).unwrap(), "edited\n");
}

#[test]
fn malformed_unsafe_or_stale_unified_diff_writes_nothing() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let original = b"one\nrepeat\nrepeat\n";
    fs::write(root.join("one.txt"), original).unwrap();
    fs::write(root.join("two.txt"), original).unwrap();
    let first = "--- a/one.txt\n+++ b/one.txt\n@@ -1 +1 @@\n-one\n+done\n";
    for (second, message) in [
        (
            "--- a/two.txt\n+++ b/two.txt\n@@ -1,2 +1 @@\n-one\n+new\n",
            "declared line counts",
        ),
        (
            "--- a/two.txt\n+++ b/two.txt\n@@ -1 +1 @@\n-wrong\n+new\n",
            "hunk matched 0 times",
        ),
        (
            "--- a/two.txt\n+++ b/two.txt\n@@ -2 +2 @@\n-repeat\n+new\n",
            "hunk matched 2 times",
        ),
        (
            "--- a/two.txt\n+++ b/moved.txt\n@@ -1 +1 @@\n-one\n+new\n",
            "unified diff must update",
        ),
        (
            "--- a/two.txt\n+++ /dev/null\n@@ -1 +0,0 @@\n-one\n",
            "unified diff must update",
        ),
        (
            "--- /dev/null\n+++ b/new.txt\n@@ -0,0 +1 @@\n+new\n",
            "unified diff must update",
        ),
        (
            "--- ../outside\n+++ ../outside\n@@ -1 +1 @@\n-one\n+new\n",
            "relative file path",
        ),
        (
            "--- a/two.txt\n+++ b/two.txt\n@@ -1,0 +1 @@\n+new\n",
            "regenerate the diff with context",
        ),
        (
            "--- a/two.txt\n+++ b/two.txt\n@@ -1 +1 @@\n-one\n+new\n\\ No newline at end of file\n",
            "markers are unsupported",
        ),
        (
            "diff --git a/two.txt b/two.txt\nold mode 100755\nnew mode 100644\n",
            "unified diff must update",
        ),
    ] {
        let output = edit(root, &format!("{first}{second}"));
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{second}: {output:?}");
        assert!(error.contains(message), "{second}: {error}");
        assert_eq!(fs::read(root.join("one.txt")).unwrap(), original);
        assert_eq!(fs::read(root.join("two.txt")).unwrap(), original);
        assert!(!root.join("moved.txt").exists());
        assert!(!root.join("new.txt").exists());
    }
}

#[test]
fn search_replace_accepts_fenced_and_unfenced_existing_file_blocks() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("one.txt"), "before\n  token\n").unwrap();
    fs::write(root.join("two.txt"), "second").unwrap();
    let patch =
        "one.txt\n```text\n<<<<<<< SEARCH\n  token\n=======\n  updated\n>>>>>>> REPLACE\n```\n\n\
                 two.txt\n<<<<<<< SEARCH\nsecond\n=======\nnew\n>>>>>>> REPLACE\n";
    let output = edit(root, patch);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read(root.join("one.txt")).unwrap(),
        b"before\n  updated\n"
    );
    assert_eq!(fs::read(root.join("two.txt")).unwrap(), b"new");
}

#[test]
fn search_replace_rejects_stale_or_ambiguous_blocks_atomically() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let original = b"one\nrepeat\nrepeat\n";
    fs::write(root.join("one.txt"), original).unwrap();
    let first = "one.txt\n<<<<<<< SEARCH\none\n=======\ndone\n>>>>>>> REPLACE\n";
    for (second, message) in [
        (
            "one.txt\n<<<<<<< SEARCH\nrepeat\n=======\nnext\n>>>>>>> REPLACE\n",
            "hunk matched 2 times",
        ),
        (
            "one.txt\n<<<<<<< SEARCH\nmissing\n=======\nnext\n>>>>>>> REPLACE\n",
            "hunk matched 0 times",
        ),
        (
            "one.txt\n<<<<<<< SEARCH\n=======\nnext\n>>>>>>> REPLACE\n",
            "SEARCH needs at least one exact line",
        ),
        (
            "one.txt\n```text\n<<<<<<< SEARCH\nrepeat\n=======\nnext\n>>>>>>> REPLACE\n",
            "missing closing code fence",
        ),
        (
            "one.txt\n<<<<<<< SEARCH\nrepeat\n=======\nnext\n",
            "missing `>>>>>>> REPLACE`",
        ),
    ] {
        let output = edit(root, &format!("{first}{second}"));
        assert_eq!(output.status.code(), Some(2), "{second}: {output:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(message), "{second}: {error}");
        assert_eq!(fs::read(root.join("one.txt")).unwrap(), original);
    }
}

#[test]
fn framed_raw_and_json_deletes_succeed() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("framed_gone.txt"), "bye\n").unwrap();
    fs::write(root.join("raw_gone.txt"), "raw\n").unwrap();
    fs::write(root.join("json_gone.txt"), "one\ntwo\n").unwrap();
    fs::write(root.join("keep.txt"), "one\n").unwrap();

    let output = edit(
        root,
        "*** Begin Patch\n*** Delete File: framed_gone.txt\n\n*** Update File: keep.txt\n-one\n+two\n*** End Patch\n",
    );
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("deleted framed_gone.txt"), "{stdout}");
    assert!(!root.join("framed_gone.txt").exists());
    assert_eq!(fs::read(root.join("keep.txt")).unwrap(), b"two\n");

    let output = edit(
        root,
        "*** delete raw_gone.txt\n*** keep.txt\n-two\n+three\n",
    );
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("deleted raw_gone.txt"), "{stdout}");
    assert!(!root.join("raw_gone.txt").exists());
    assert_eq!(fs::read(root.join("keep.txt")).unwrap(), b"three\n");

    let output = edit_with(
        root,
        &["--json"],
        &[],
        r#"{"edits":[{"path":"json_gone.txt","delete":true}]}"#,
    );
    assert!(output.status.success(), "{output:?}");
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["written"], true);
    assert_eq!(parsed["files"][0]["path"], "json_gone.txt");
    assert_eq!(parsed["files"][0]["deleted"], true);
    assert_eq!(parsed["files"][0]["removed"], 2);
    assert!(!root.join("json_gone.txt").exists());
}

#[test]
fn delete_is_atomic_when_another_hunk_fails() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("victim.txt"), "keep me\n").unwrap();
    fs::write(root.join("keep.txt"), "one\n").unwrap();
    let output = edit(
        root,
        "*** Begin Patch\n*** Delete File: victim.txt\n*** Add File: nested/new.txt\n+new\n*** Update File: keep.txt\n-missing\n+two\n*** End Patch\n",
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("hunk matched 0 times"));
    assert_eq!(fs::read(root.join("victim.txt")).unwrap(), b"keep me\n");
    assert_eq!(fs::read(root.join("keep.txt")).unwrap(), b"one\n");
    assert!(!root.join("nested").exists());
}

#[test]
fn delete_check_preserves_file_and_reports_deletion() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("keep.txt"), "still here\n").unwrap();
    let output = edit_with(
        root,
        &["--check"],
        &[],
        "*** Begin Patch\n*** Delete File: keep.txt\n*** End Patch\n",
    );
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("would delete keep.txt"), "{stdout}");
    assert!(!stdout.contains("deleted keep.txt"), "{stdout}");
    assert!(stdout.contains("nothing written (--check)"), "{stdout}");
    assert_eq!(fs::read(root.join("keep.txt")).unwrap(), b"still here\n");
}

#[test]
fn delete_rejects_missing_directory_body_and_conflicts() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("keep.txt"), "one\n").unwrap();
    fs::create_dir(root.join("subdir")).unwrap();
    for (patch, expected) in [
        (
            "*** Begin Patch\n*** Update File: keep.txt\n-one\n+two\n*** Delete File: missing.txt\n*** End Patch\n",
            "file not found",
        ),
        (
            "*** Begin Patch\n*** Update File: keep.txt\n-one\n+two\n*** Delete File: subdir\n*** End Patch\n",
            "cannot delete a directory",
        ),
        (
            "*** delete keep.txt\n-one\n",
            "`*** delete` takes no content lines",
        ),
        (
            "*** Begin Patch\n*** Update File: keep.txt\n-one\n+two\n*** Delete File: keep.txt\n*** End Patch\n",
            "cannot both edit and delete the same file",
        ),
        (
            "*** Begin Patch\n*** Delete File: keep.txt\n*** Update File: keep.txt\n-one\n+two\n*** End Patch\n",
            "cannot both edit and delete the same file",
        ),
        (
            "*** Begin Patch\n*** Delete File: keep.txt\n*** Delete File: keep.txt\n*** End Patch\n",
            "duplicate delete for the same file",
        ),
        (
            r#"{"edits":[{"path":"keep.txt","delete":true,"old":"one","new":"two"}]}"#,
            "delete cannot include",
        ),
    ] {
        let output = edit(root, patch);
        assert_eq!(output.status.code(), Some(2), "{patch}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(expected), "{patch}: {stderr}");
        assert_eq!(fs::read(root.join("keep.txt")).unwrap(), b"one\n");
        assert!(root.join("subdir").is_dir());
    }
}

#[test]
fn delete_blocks_protected_paths_and_read_only_mode() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join(".git")).unwrap();
    fs::write(root.join(".env"), "SECRET=1\n").unwrap();
    fs::write(root.join("secret.txt"), "protected\n").unwrap();
    fs::write(root.join("normal.txt"), "ok\n").unwrap();
    fs::write(
        root.join(".bykit.toml"),
        "[policy]\nprotected_paths = [\"secret.txt\"]\n",
    )
    .unwrap();

    for path in [".env", "secret.txt"] {
        let output = edit(
            root,
            &format!("*** Begin Patch\n*** Delete File: {path}\n*** End Patch\n"),
        );
        assert_eq!(output.status.code(), Some(2), "{path}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("protected path"),
            "{path}: {output:?}"
        );
        assert!(root.join(path).is_file());
    }

    let output = edit_with(
        root,
        &[],
        &[("BYKIT_READ_ONLY", "1")],
        "*** Begin Patch\n*** Delete File: normal.txt\n*** End Patch\n",
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("read-only mode"),
        "{output:?}"
    );
    assert_eq!(fs::read(root.join("normal.txt")).unwrap(), b"ok\n");
}
