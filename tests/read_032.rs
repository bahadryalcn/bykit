use assert_cmd::cargo::cargo_bin_cmd;
use std::{fs, path::Path};
use tempfile::tempdir;

fn read(dir: &Path, args: &[&str]) -> String {
    let output = cargo_bin_cmd!("bykit")
        .current_dir(dir)
        .env("LOCALAPPDATA", dir.join("state"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn rust_multiline_containers_keep_members_and_skip_macro_calls() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("sample.rs"),
        r#"impl<T> a::B<T>
where
    T: Copy,
{
    foo::bar! {
        fn hidden() {}
    }
    fn run(&self) {}
}
mod outer
{
    foo::bar! {}
    trait Inner
    where
        Self: Sized,
    {
        fn done(&self);
    }
}
"#,
    )
    .unwrap();
    let outline = read(dir.path(), &["read", "sample.rs", "--outline"]);
    for name in ["  8: fn run(&self) {}", "    17: fn done(&self);"] {
        assert!(outline.contains(name), "{outline}");
    }
    for name in ["foo", "hidden", "Copy", "Sized"] {
        assert!(!outline.contains(name), "{outline}");
    }
    let run = read(dir.path(), &["read", "sample.rs", "--symbol", "B.run"]);
    assert!(run.contains("fn run(&self) {}"), "{run}");
    let done = read(
        dir.path(),
        &["read", "sample.rs", "--symbol", "outer.Inner.done"],
    );
    assert!(done.contains("fn done(&self);"), "{done}");
}

#[test]
fn python_dedent_still_ends_a_class() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("sample.py"),
        "class Outer:\n    def member(self):\n        pass\nx = 1\nif x:\n    def other():\n        pass\n",
    )
    .unwrap();
    let outline = read(dir.path(), &["read", "sample.py", "--outline"]);
    assert!(outline.contains("  2: def member(self):"), "{outline}");
    assert!(!outline.contains("other"), "{outline}");
}
