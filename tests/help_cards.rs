use assert_cmd::cargo::cargo_bin_cmd;

#[test]
fn short_help_is_smaller_and_full_help_keeps_the_reference() {
    for topic in [
        "find", "read", "edit", "replace", "run", "json", "page", "shot", "diff", "wait",
    ] {
        let short = cargo_bin_cmd!("bykit")
            .args([topic, "-h"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let full = cargo_bin_cmd!("bykit")
            .args([topic, "--help"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let short = String::from_utf8(short).unwrap();
        let full = String::from_utf8(full).unwrap();
        assert!(short.contains(&format!("Full options and examples: bykit {topic} --help")));
        assert!(full.contains("Usage:"), "{topic}: {full}");
        assert!(full.contains("Options:"), "{topic}: {full}");
        assert!(
            short.len() <= full.len() / 2,
            "{topic}: short {} bytes, full {} bytes",
            short.len(),
            full.len()
        );
    }
}

#[test]
fn root_help_keeps_the_full_listing_available() {
    let run = |args: &[&str]| {
        let output = cargo_bin_cmd!("bykit")
            .args(args)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        String::from_utf8(output).unwrap()
    };
    assert!(run(&["-h"]).contains("bykit COMMAND -h"));
    assert!(run(&["--help"]).contains("Commands:"));
    assert!(run(&["stats", "-h"]).contains("Usage: "));
}

#[test]
fn known_usage_error_keeps_its_exit_code_and_json_envelope() {
    let output = cargo_bin_cmd!("bykit")
        .args(["page", "--url", "http://localhost:3000", "--json"])
        .env("BYKIT_STATS", "off")
        .assert()
        .code(2)
        .get_output()
        .clone();
    let result: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    let error = result["output"].as_str().unwrap();
    assert!(error.contains("unexpected argument '--url'"), "{error}");
    assert!(error.contains("Hint: Give the URL directly"), "{error}");
    assert!(output.stdout.is_empty());
}
