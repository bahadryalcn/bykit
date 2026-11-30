use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::json;
use std::{fs, path::Path, time::Duration};
use tempfile::tempdir;

fn command(root: &Path) -> Command {
    let mut cli = cargo_bin_cmd!("bykit");
    cli.current_dir(root)
        .env("APPDATA", root)
        .env("LOCALAPPDATA", root)
        .env("XDG_CONFIG_HOME", root)
        .env("XDG_STATE_HOME", root)
        .env("HOME", root)
        .timeout(Duration::from_secs(30));
    cli
}

fn tag(root: &Path, range: &str) -> String {
    let output = command(root)
        .args(["read", "a.txt", "--lines", range, "--tag"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let output = String::from_utf8(output.stdout).unwrap();
    let tag = output
        .lines()
        .next()
        .unwrap()
        .strip_prefix("tag: ")
        .unwrap();
    assert_eq!(tag.len(), 16);
    assert!(tag.bytes().all(|byte| byte.is_ascii_hexdigit()));
    tag.to_owned()
}

#[test]
fn tagged_edits_never_change_other_lines_than_the_tagged_ones() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let path = root.join("a.txt");
    // Each case: the file, the edits (range, new text) that all have a tag of the file as it
    // was, and the result, or the range that earlier edits of the call changed or moved.
    type Case = (
        &'static str,
        [(&'static str, &'static str); 2],
        Result<&'static str, &'static str>,
    );
    let cases: [Case; 5] = [
        // Line 2 is `A` by now.
        ("A\nB\nC\n", [("1:1", "X\nA"), ("2:2", "new")], Err("2:2")),
        // Line 2 is another line with the same text by now.
        (
            "A\nsame\nsame\n",
            [("1:1", "X\nsame"), ("2:2", "new")],
            Err("2:2"),
        ),
        ("one\ntwo", [("1:1", "first"), ("1:1", "last")], Err("1:1")),
        // The last lines first, and edits that move nothing.
        (
            "A\nB\nC\n",
            [("2:2", "X\nY"), ("1:1", "new")],
            Ok("new\nX\nY\nC\n"),
        ),
        (
            "A\nB\nC\n",
            [("1:1", "X"), ("3:3", "new\n")],
            Ok("X\nB\nnew\n"),
        ),
    ];
    for (text, edits, expected) in cases {
        fs::write(&path, text).unwrap();
        let changes =
            edits.map(|(range, new)| json!({"lines": range, "new": new, "tag": tag(root, range)}));
        let plan = json!({"edits": [{"path": "a.txt", "changes": changes}]});
        let output = command(root)
            .arg("edit")
            .write_stdin(plan.to_string())
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        let written = fs::read_to_string(&path).unwrap();
        match expected {
            Ok(result) => {
                assert!(output.status.success(), "{edits:?}: {errors}");
                assert_eq!(written, result, "{edits:?}");
            }
            Err(range) => {
                assert_eq!(output.status.code(), Some(2), "{edits:?}: {errors}");
                let message =
                    format!("a.txt: earlier edits of this call changed or moved lines {range}, so");
                assert!(errors.contains(&message), "{edits:?}: {errors}");
                assert_eq!(written, text, "{edits:?}");
            }
        }
    }
}

#[test]
fn tags_cover_original_utf16_bytes_and_line_endings() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let path = root.join("a.txt");
    let utf16 = |text: &str| {
        [0xff, 0xfe]
            .into_iter()
            .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
            .collect::<Vec<_>>()
    };
    fs::write(&path, utf16("one\r\ntwo")).unwrap();
    let first = tag(root, "1:1");
    let last = tag(root, "2:2");
    let changed = utf16("one\ntwo\n");
    fs::write(&path, &changed).unwrap();
    assert_ne!(tag(root, "1:1"), first);
    assert_ne!(tag(root, "2:2"), last);
    let plan = json!({
            "edits": [
                {"path":"new.txt","create":"new"},
                {"path":"a.txt","lines":"2:2","new":"replacement","tag":last}
            ]
    });
    let output = command(root)
        .arg("edit")
        .write_stdin(plan.to_string())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("a.txt: file changed (line tag mismatch for 2:2)"));
    assert_eq!(fs::read(path).unwrap(), changed);
    assert!(!root.join("new.txt").exists());
}

#[test]
fn tag_requires_lines() {
    let dir = tempdir().unwrap();
    let output = command(dir.path())
        .args(["read", "a.txt", "--tag"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("--lines"));
}
