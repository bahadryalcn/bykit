use assert_cmd::Command;
use std::{
    fs,
    time::{Duration, SystemTime},
};

fn bykit(home: &std::path::Path) -> Command {
    let mut command = Command::cargo_bin("bykit").unwrap();
    command
        .current_dir(home)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("LOCALAPPDATA", home.join("state"))
        .env("XDG_STATE_HOME", home.join("state"));
    command
}

fn text(command: &mut Command) -> String {
    let output = command.output().unwrap();
    String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned()
}

#[test]
fn check_compares_versions_and_read_only_refuses_the_update() {
    let home = tempfile::tempdir().unwrap();
    let ask = |version: &str| {
        text(
            bykit(home.path())
                .env("BYKIT_VERSION", version)
                .args(["update", "--check"]),
        )
    };
    assert!(ask("v99.0.0").contains("99.0.0 is available: bykit update"));
    assert!(ask("0.0.1").contains("is up to date"));
    assert!(ask("newest").contains("not a version"));
    let denied = text(bykit(home.path()).env("BYKIT_READ_ONLY", "1").arg("update"));
    assert!(denied.contains("read-only"), "{denied}");
}

#[test]
fn a_current_binary_refreshes_only_guides_that_exist() {
    let home = tempfile::tempdir().unwrap();
    let claude = home.path().join(".claude/CLAUDE.md");
    let codex = home.path().join(".codex/AGENTS.md");
    for file in [&claude, &codex] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
    }
    fs::write(
        &claude,
        "mine\n<!-- bykit:start -->\nold\n<!-- bykit:end -->\n",
    )
    .unwrap();
    fs::write(&codex, "no block\n").unwrap();
    let report = text(
        bykit(home.path())
            .env("BYKIT_VERSION", "0.0.1")
            .arg("update"),
    );
    let guide = fs::read_to_string(&claude).unwrap();
    assert!(
        guide.starts_with("mine\n") && guide.contains("Use bykit, not cat"),
        "{report}{guide}"
    );
    assert_eq!(fs::read_to_string(&codex).unwrap(), "no block\n");
    assert!(!home.path().join(".claude/settings.json").exists());
    assert!(!home.path().join(".claude.json").exists());
}

#[test]
fn the_daily_check_starts_only_when_it_is_on_and_due() {
    let home = tempfile::tempdir().unwrap();
    let state = home.path().join("state/bykit/update");
    let (auto, log) = (state.join("auto"), state.join("auto.log"));
    let call = || {
        text(
            bykit(home.path())
                .env("BYKIT_VERSION", "0.0.1")
                .arg("capabilities"),
        );
    };
    call();
    assert!(!state.exists());
    // Off leaves nothing behind in a home without a state folder either.
    let empty = home.path().join("empty");
    fs::create_dir(&empty).unwrap();
    text(
        bykit(&empty)
            .env_remove("XDG_STATE_HOME")
            .arg("capabilities"),
    );
    assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
    let on = text(
        bykit(home.path())
            .env("BYKIT_VERSION", "0.0.1")
            .args(["update", "--auto", "on"]),
    );
    assert!(on.contains("automatic updates: on"), "{on}");
    call();
    assert!(!log.exists());
    fs::File::options()
        .write(true)
        .open(&auto)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(25 * 3600))
        .unwrap();
    call();
    let started = SystemTime::now();
    while !fs::read_to_string(&log).is_ok_and(|text| text.contains("up to date")) {
        assert!(
            started.elapsed().unwrap() < Duration::from_secs(30),
            "no update ran"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    text(bykit(home.path()).args(["update", "--auto", "off"]));
    assert!(!auto.exists());
}
