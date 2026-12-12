use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::Value;
use std::{fs, path::Path};

fn read(root: &Path) -> Command {
    let mut command = cargo_bin_cmd!("bykit");
    command.current_dir(root).args(["read", "sample.py"]);
    command
}

#[test]
fn no_line_numbers_preserves_source_and_numbered_defaults() {
    let root = tempfile::tempdir().unwrap();
    let source = "def run():\n    return \"\"\"first\n1: real source prefix\n\nlast\"\"\"";
    fs::write(
        root.path().join("sample.py"),
        format!("# preface\n\n{source}\n"),
    )
    .unwrap();

    let numbered = read(root.path())
        .args(["--symbol", "run"])
        .assert()
        .success();
    let expected = source
        .split('\n')
        .enumerate()
        .map(|(index, line)| format!("{}: {line}\n", index + 3))
        .collect::<String>();
    numbered.stdout(expected);

    read(root.path())
        .args(["--symbol", "run", "--no-line-numbers"])
        .assert()
        .success()
        .stdout(format!("{source}\n"));

    let result = read(root.path())
        .args(["--symbol", "run", "--no-line-numbers", "--all", "--json"])
        .assert()
        .success();
    let json: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert_eq!(json["output"], source);
    assert_eq!(json["page"], "all");
    assert_eq!(json["pages"], 1);
    assert_eq!(json["truncatedChars"], 0);
}

#[test]
fn no_line_numbers_pages_report_original_file_offsets() {
    let root = tempfile::tempdir().unwrap();
    let mut source = vec!["def run():".into(), "    return \"\"\"".into()];
    for index in 0..24 {
        source.push(format!(
            "{index}: textbook example with non-ASCII text, café"
        ));
        source.push(String::new());
    }
    source.push("last\"\"\"".into());
    let text = format!("# preface\n\n{}\n", source.join("\n"));
    fs::write(root.path().join("sample.py"), text).unwrap();

    let mut next_line = 3;
    for page in 1.. {
        let result = read(root.path())
            .args([
                "--symbol",
                "run",
                "--no-line-numbers",
                "--json",
                "--budget",
                "300",
                "--page",
            ])
            .arg(page.to_string())
            .assert()
            .success();
        let stdout = String::from_utf8_lossy(&result.get_output().stdout);
        assert!(stdout.chars().count() <= 300);
        let json: Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(json["page"], page);
        let pages = json["pages"].as_u64().unwrap();
        assert!(pages > 1);
        let (body, footer) = json["output"].as_str().unwrap().rsplit_once('\n').unwrap();
        let lines: Vec<&str> = body.split('\n').collect();
        let last = next_line + lines.len() - 1;
        assert_eq!(lines, source[next_line - 3..last - 2]);
        assert!(footer.contains(&format!("lines {next_line}-{last} of {}", source.len() + 2)));
        next_line = last + 1;
        if page == pages {
            assert_eq!(next_line, source.len() + 3);
            break;
        }
        assert!(footer.ends_with(&format!("next: --page {}", page + 1)));
    }
}

#[test]
fn no_line_numbers_requires_a_single_symbol_read() {
    let root = tempfile::tempdir().unwrap();
    for args in [
        vec!["--no-line-numbers"],
        vec!["--lines", "1:2", "--no-line-numbers"],
        vec!["--symbol", "run", "--outline", "--no-line-numbers"],
        vec!["second.py", "--symbol", "run", "--no-line-numbers"],
    ] {
        read(root.path()).args(args).assert().code(2);
    }
    cargo_bin_cmd!("bykit")
        .current_dir(root.path())
        .args([
            "read",
            "sample.py:1-2",
            "--symbol",
            "run",
            "--no-line-numbers",
        ])
        .assert()
        .code(2);
}
