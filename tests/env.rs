use assert_cmd::cargo::cargo_bin_cmd;
use std::{fs, path::Path, time::Duration};
use tempfile::tempdir;

/// Value fragments that must never reach stdout or stderr.
const SECRETS: &[&str] = &[
    "sk_live_9fQ2xZ",
    "hunter2pass",
    "postgres://admin:pw@db",
    "multiLineSecretPart",
    "pastedTokenWithoutKey",
    "quotedTail_Secret",
    "spacedSecretWord",
    "exampleplaceholderXYZ",
];

const ENV: &str = "\
# app settings
API_KEY=sk_live_9fQ2xZ
export PASSWORD='hunter2pass'
DATABASE_URL=\"postgres://admin:pw@db\"
EMPTY_ONE=
CERT=\"-----BEGIN-----
multiLineSecretPart
-----END-----\"
pastedTokenWithoutKey
NAME=spacedSecretWord second
QUOTED=\"x\" quotedTail_Secret
API_KEY=hunter2pass
LOCAL_ONLY=1
";

const EXAMPLE: &str = "\
API_KEY=exampleplaceholderXYZ
PASSWORD=
DATABASE_URL=exampleplaceholderXYZ
EMPTY_ONE=
CERT=
REDIS_URL=exampleplaceholderXYZ
SENTRY_DSN=
";

fn bykit(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let output = cargo_bin_cmd!("bykit")
        .current_dir(dir)
        // Keep test calls out of the real stats log.
        .env("BYKIT_STATS", "off")
        .timeout(Duration::from_secs(20))
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn assert_no_secret(stdout: &str, stderr: &str) {
    for secret in SECRETS {
        assert!(!stdout.contains(secret), "stdout leaks {secret}: {stdout}");
        assert!(!stderr.contains(secret), "stderr leaks {secret}: {stderr}");
    }
}

fn sandbox() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join(".env"), ENV).unwrap();
    fs::write(dir.path().join(".env.example"), EXAMPLE).unwrap();
    dir
}

#[test]
fn env_lists_keys_status_and_warnings_without_values() {
    let dir = sandbox();
    let (code, out, err) = bykit(dir.path(), &["env"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_no_secret(&out, &err);
    assert_eq!(
        out,
        "\
.env: 8 keys, 7 set, 1 empty, 4 warnings
.env:9: missing `=`
.env:10: NAME: unquoted value contains spaces
.env:11: QUOTED: text after the closing quote
.env:12: API_KEY: duplicate key, first on line 2; the last value counts
API_KEY  SET (11 chars)
PASSWORD  SET (11 chars)
DATABASE_URL  SET (22 chars)
EMPTY_ONE  EMPTY
CERT  SET (49 chars)
NAME  SET (23 chars)
QUOTED  SET (1 char)
LOCAL_ONLY  SET (1 char)
"
    );
}

#[test]
fn env_compare_reports_missing_empty_extra_and_matched() {
    let dir = sandbox();
    let (code, out, err) = bykit(dir.path(), &["env", ".env", "--compare", ".env.example"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_no_secret(&out, &err);
    let rows: Vec<&str> = out.lines().filter(|l| !l.starts_with(".env")).collect();
    assert_eq!(
        rows,
        [
            "REDIS_URL  MISSING",
            "SENTRY_DSN  MISSING",
            "EMPTY_ONE  EMPTY",
            "NAME  EXTRA",
            "QUOTED  EXTRA",
            "LOCAL_ONLY  EXTRA",
            "API_KEY  SET (11 chars)",
            "PASSWORD  SET (11 chars)",
            "DATABASE_URL  SET (22 chars)",
            "CERT  SET (49 chars)",
        ]
    );
    assert!(
        out.starts_with(
            ".env vs .env.example: 4 matched, 1 empty, 2 missing, 3 extra, 4 warnings\n"
        ),
        "{out}"
    );
}

#[test]
fn env_json_all_budget_and_pages_never_show_values() {
    let dir = sandbox();
    let mut collected = String::new();
    for args in [
        &["env", "--json"][..],
        &["env", "--json", "--compare", ".env.example"],
        &["env", "--all"],
        &["env", "--all", "--json", "--compare", ".env.example"],
        &["env", "--budget", "80"],
        &["env", "--budget", "80", "--page", "2"],
        &["env", "--budget", "80", "--page", "3", "--json"],
    ] {
        let (code, out, err) = bykit(dir.path(), args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert_no_secret(&out, &err);
        collected.push_str(&out);
    }
    let (_, json, _) = bykit(dir.path(), &["env", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["total"], 8);
    assert!(value["output"]
        .as_str()
        .unwrap()
        .contains("EMPTY_ONE  EMPTY"));
    assert!(collected.contains("next: --page"), "{collected}");
}

#[test]
fn env_missing_files_and_directories_exit_2() {
    let dir = sandbox();
    let (code, out, err) = bykit(dir.path(), &["env", "absent.env"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        format!("{out}{err}").contains("absent.env: path does not exist"),
        "{out}{err}"
    );
    let (code, out, err) = bykit(dir.path(), &["env", "--compare", "absent.example"]);
    assert_eq!(code, 2, "{out}{err}");
    assert_no_secret(&out, &err);
    let (code, _, _) = bykit(dir.path(), &["env", "."]);
    assert_eq!(code, 2);
    let (code, _, _) = bykit(dir.path(), &["env", "--compare"]);
    assert_eq!(code, 2);
    let empty = tempdir().unwrap();
    let (code, out, err) = bykit(empty.path(), &["env"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        format!("{out}{err}").contains(".env: path does not exist"),
        "{out}{err}"
    );
}

#[test]
fn env_unparsable_lines_are_reported_by_number_only() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("weird.env"),
        "pastedTokenWithoutKey\n=hunter2pass\nbad key=sk_live_9fQ2xZ\nOPEN=\"multiLineSecretPart\nNEXT = spacedSecretWord\n",
    )
    .unwrap();
    let (code, out, err) = bykit(dir.path(), &["env", "weird.env"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_no_secret(&out, &err);
    assert_eq!(
        out,
        "\
weird.env: 2 keys, 2 set, 0 empty, 5 warnings
weird.env:1: missing `=`
weird.env:2: no key before `=`
weird.env:3: invalid key name
weird.env:4: OPEN: unclosed \" quote
weird.env:5: NEXT: spaces around `=`
OPEN  SET (19 chars)
NEXT  SET (16 chars)
"
    );
}

#[test]
fn env_empty_file_has_zero_keys() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join(".env"), "# nothing\n\n").unwrap();
    let (code, out, err) = bykit(dir.path(), &["env"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out, ".env: 0 keys, 0 set, 0 empty, 0 warnings\n");
}
