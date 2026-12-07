use serde_json::Value;
use std::{fs, process::Command};
use tempfile::{tempdir, TempDir};

struct Project(TempDir);

impl Project {
    fn new() -> Self {
        Self(tempdir().unwrap())
    }

    fn write(&self, file: &str, source: &str) {
        let path = self.0.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }

    fn refs(&self, args: &[&str]) -> std::process::Output {
        let home = tempdir().unwrap();
        Command::new(env!("CARGO_BIN_EXE_bykit"))
            .current_dir(self.0.path())
            .env("BYKIT_STATS", "off")
            .env("HOME", home.path())
            .env("USERPROFILE", home.path())
            .arg("refs")
            .args(args)
            .output()
            .unwrap()
    }

    fn stdout(&self, args: &[&str]) -> String {
        let result = self.refs(args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap()
    }
}

fn sample() -> Project {
    let project = Project::new();
    project.write(".gitignore", "ignored.ts\n");
    project.write(
        "src/parse.ts",
        "export function parseCommand(text: string) {\n  return text.trim();\n}\n\nexport const parser = parseCommand;\n",
    );
    project.write(
        "src/main.ts",
        "import { parseCommand } from './parse';\n\nconst a = parseCommand('x');\nconst b = parseCommandLine('y'); // not a reference\n",
    );
    project.write("src/main.test.ts", "parseCommand('z');\n");
    project.write("ignored.ts", "parseCommand('ignored');\n");
    project.write("lib.rs", "pub fn parse_command() {}\n");
    project
}

#[test]
fn declarations_then_references_grouped_by_file() {
    let project = sample();
    assert_eq!(
        project.stdout(&["parseCommand"]),
        "declarations (1)\n  src/parse.ts:1  export function parseCommand(text: string) {\nreferences (4 in 3 files)\nsrc/main.test.ts\n  1: parseCommand('z');\nsrc/main.ts\n  1: import { parseCommand } from './parse';\n  3: const a = parseCommand('x');\nsrc/parse.ts\n  5: export const parser = parseCommand;\n",
    );
}

#[test]
fn glob_and_path_narrow_the_search() {
    let project = sample();
    let out = project.stdout(&["parseCommand", "src", "--glob", "!*.test.*"]);
    assert!(out.contains("references (3 in 2 files)"), "{out}");
    assert!(!out.contains("main.test.ts"), "{out}");
    let out = project.stdout(&["parseCommand", "src/main.ts"]);
    assert!(
        out.starts_with("declarations (0)\nreferences (2 in 1 file)"),
        "{out}"
    );
}

#[test]
fn rust_members_and_json_output() {
    let project = Project::new();
    project.write(
        "src/engine.rs",
        "pub struct Engine;\n\nimpl Engine {\n    pub fn run(&self) {}\n}\n\nfn start(engine: &Engine) {\n    engine.run();\n}\n",
    );
    let out = project.stdout(&["Engine.run"]);
    assert!(
        out.starts_with("declarations (1)\n  src/engine.rs:4  pub fn run(&self) {}  (Engine.run)\nreferences (1 in 1 file)\nsrc/engine.rs\n  8: engine.run();"),
        "{out}"
    );
    let json: Value = serde_json::from_slice(&project.refs(&["Engine", "--json"]).stdout).unwrap();
    let output = json["output"].as_str().unwrap();
    assert!(
        output.contains("  src/engine.rs:1  pub struct Engine;"),
        "{output}"
    );
    assert!(
        output.contains("  7: fn start(engine: &Engine) {"),
        "{output}"
    );
}

#[test]
fn no_matches_exit_one() {
    let project = sample();
    let result = project.refs(&["nothingHere"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("declarations (0)"));
}
