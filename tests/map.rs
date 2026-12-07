//! `bykit map`. Tree folding, file types and manifest parsing are unit tests in `src/map.rs`.
use std::{fs, path::Path, process::Command};
use tempfile::{tempdir, TempDir};

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.root.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    /// Exit code and stdout + stderr of `bykit ARGS` in the sandbox.
    fn run(&self, args: &[&str]) -> (i32, String) {
        self.run_in(self.root.path(), args)
    }
    fn run_in(&self, cwd: &Path, args: &[&str]) -> (i32, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_bykit"))
            .current_dir(cwd)
            .env("BYKIT_STATS", "off")
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .args(args)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        (output.status.code().unwrap(), text.replace("\r\n", "\n"))
    }

    fn project(&self) {
        self.write(
            "Cargo.toml",
            "[package]\nname = \"demo\"\nversion = \"0.2.0\"\n[workspace]\nmembers = [\"crates/core\"]\n",
        );
        self.write("src/main.rs", "fn main() {}\n");
        self.write("crates/core/Cargo.toml", "[package]\nname = \"core\"\n");
        self.write("crates/core/src/lib.rs", "");
        self.write(
            "web/package.json",
            r#"{"name": "web", "scripts": {"dev": "vite", "test": "vitest"}}"#,
        );
        self.write("web/src/index.ts", "");
        self.write(
            "Makefile",
            "build:\n\tcargo build\ntest: build\n\tcargo test\n",
        );
        self.write("go.mod", "module example.com/demo\n\ngo 1.22\n");
        self.write(
            "pyproject.toml",
            "[project]\nname = \"tool\"\n[project.scripts]\ntool = \"tool:main\"\n",
        );
        for i in 0..40 {
            self.write(&format!("data/gen/item{i:02}.json"), "{}");
        }
        self.write(".gitignore", "target/\n*.log\n");
        self.write("target/debug/out.rs", "");
        self.write("debug.log", "");
        self.write(".git/HEAD", "ref: refs/heads/main\n");
    }
}

#[test]
fn summarizes_types_manifests_entrypoints_and_tree() {
    let s = Sandbox::new();
    s.project();
    let (code, text) = s.run(&["map"]);
    assert_eq!(code, 0, "{text}");
    for part in [
        "map: . · 50 files,",
        "types: .json 41 · .toml 3 · no ext 2 · .rs 2",
        "languages: Rust 2 · TypeScript 1",
        "  Cargo.toml: demo 0.2.0 · bin: demo · workspace: crates/core\n",
        "  crates/core/Cargo.toml: core · lib\n",
        "  go.mod: example.com/demo · go 1.22\n",
        "  Makefile: targets: build, test\n",
        "  pyproject.toml: tool · scripts: tool\n",
        "  web/package.json: web · scripts: dev, test\n",
        "entrypoints: crates/core/src/lib.rs, src/main.rs, web/src/index.ts\n",
        "tree (depth 3):\n./ 50 files: .gitignore, Cargo.toml, Makefile, go.mod, pyproject.toml\n",
        "    gen/ 40 files: .json 40\n",
    ] {
        assert!(text.contains(part), "{part:?} missing in:\n{text}");
    }
    // Ignored files and the Git directory are left out; dense directories are not listed.
    for absent in ["target/", "out.rs", "debug.log", ".git/", "HEAD", "item00"] {
        assert!(!text.contains(absent), "{absent:?} in:\n{text}");
    }
}

#[test]
fn map_sizes_lists_visible_bytes_and_folds_deeper_files() {
    let sandbox = Sandbox::new();
    sandbox.write("root.txt", "abc\n");
    sandbox.write("src/visible.txt", "de");
    sandbox.write("src/nested/deep.txt", "deep");
    sandbox.write(".gitignore", "*.log\n");
    sandbox.write("ignored.log", "ignored");
    let (code, text) = sandbox.run(&["map", "--sizes", "--depth", "1"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("root.txt\t4 B\n"), "{text}");
    assert!(text.contains("src/visible.txt\t2 B\n"), "{text}");
    assert!(text.contains("src/nested/\t1 file\n"), "{text}");
    assert!(!text.contains("deep.txt"), "{text}");
    assert!(text.contains("map: . · 4 files (bytes)"), "{text}");
    assert!(!text.contains("ignored.log\t"), "{text}");
}

#[test]
fn depth_folds_deeper_directories() {
    let s = Sandbox::new();
    s.project();
    let (code, text) = s.run(&["map", "--depth", "1"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("tree (depth 1):\n"), "{text}");
    assert!(text.contains("  crates/ 2 files, 2 dirs\n"), "{text}");
    assert!(text.contains("  data/ 40 files, 1 dir\n"), "{text}");
    // Manifests deeper than the depth are left out.
    assert!(!text.contains("crates/core/Cargo.toml"), "{text}");
    assert!(text.contains("  Cargo.toml: demo"), "{text}");
}

#[test]
fn a_subdirectory_is_mapped_relative_to_itself() {
    let s = Sandbox::new();
    s.project();
    let (code, text) = s.run(&["map", "web"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("map: web · 2 files, 1 dir\n"), "{text}");
    assert!(
        text.contains("  package.json: web · scripts: dev, test\n"),
        "{text}"
    );
    assert!(text.contains("entrypoints: src/index.ts\n"), "{text}");
    // A subdirectory below the current one by another spelling works the same way.
    let web = s.root.path().join("web");
    let (code, from_inside) = s.run_in(&web, &["map", "."]);
    assert_eq!(code, 0, "{from_inside}");
    assert!(from_inside.contains("  package.json: web"), "{from_inside}");
}

#[test]
fn missing_paths_and_files_exit_2() {
    let s = Sandbox::new();
    s.project();
    let (code, text) = s.run(&["map", "nope"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("nope: path does not exist"), "{text}");
    let (code, text) = s.run(&["map", "Cargo.toml"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("Cargo.toml: not a directory"), "{text}");
    let (code, _) = s.run(&["map", "--depth", "x"]);
    assert_eq!(code, 2);
}

#[test]
fn an_empty_directory_has_a_one_line_map() {
    let s = Sandbox::new();
    let (code, text) = s.run(&["map"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text.trim_end(), "map: . · 0 files, 0 dirs");
}

#[test]
fn json_budget_page_and_all() {
    let s = Sandbox::new();
    s.project();
    let (code, text) = s.run(&["map", "--json"]);
    assert_eq!(code, 0, "{text}");
    let value: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    assert!(value["output"]
        .as_str()
        .unwrap()
        .starts_with("map: . · 50 files"));

    let (code, first) = s.run(&["map", "--budget", "300"]);
    assert_eq!(code, 0, "{first}");
    assert!(first.contains("next: --page 2"), "{first}");
    assert!(first.contains("50 files"), "{first}");
    let (code, second) = s.run(&["map", "--budget", "300", "--page", "2"]);
    assert_eq!(code, 0, "{second}");
    assert_ne!(first, second);
    let (code, _) = s.run(&["map", "--budget", "300", "--page", "99"]);
    assert_eq!(code, 2);

    let (code, all) = s.run(&["map", "--budget", "300", "--all"]);
    assert_eq!(code, 0, "{all}");
    assert!(!all.contains("next: --page"), "{all}");
    assert!(all.contains("    gen/ 40 files"), "{all}");
}
