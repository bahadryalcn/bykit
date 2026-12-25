use assert_cmd::{cargo::cargo_bin_cmd, Command};
use std::{fs, path::Path};
use tempfile::{tempdir, TempDir};

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

impl Sandbox {
    fn new(data: &str) -> Self {
        let sandbox = Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        };
        sandbox.write("data.json", data);
        sandbox
    }
    fn path(&self) -> &Path {
        self.root.path()
    }
    fn write(&self, name: &str, text: &str) {
        fs::write(self.path().join(name), text).unwrap();
    }
    fn read(&self) -> String {
        fs::read_to_string(self.path().join("data.json")).unwrap()
    }
    fn cmd(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env("BYKIT_STATS", "off")
            .arg("json");
        cmd
    }
    /// Exit code and stdout+stderr of `bykit json data.json ARGS…`.
    fn json(&self, args: &[&str]) -> (i32, String) {
        let output = self.cmd().arg("data.json").args(args).output().unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output.status.code().unwrap_or(-1), text)
    }
    fn ok(&self, args: &[&str]) -> String {
        let (code, text) = self.json(args);
        assert_eq!(code, 0, "{args:?}: {text}");
        text
    }
    fn fails(&self, args: &[&str]) -> String {
        let (code, text) = self.json(args);
        assert_eq!(code, 2, "{args:?}: {text}");
        text
    }
}

const PACKAGE: &str = r#"{
  "name": "demo",
  "scripts": {"build": "tsc", "test": "vitest", "lint": "eslint", "a": "1", "b": "2", "c": "3", "d": "4", "e": "5", "f": "6", "g": "7", "h": "8"},
  "items": [1, 2, 3],
  "dots": {"key.with.dots": {"x[0]": "deep"}, "say \"hi\"": 1, "it's": 2},
  "settings.title": "literal"
}
"#;

#[test]
fn leading_dot_and_dollar_select_like_plain_paths() {
    let s = Sandbox::new(PACKAGE);
    for path in [
        "scripts.build",
        ".scripts.build",
        "$.scripts.build",
        ".scripts[\"build\"]",
    ] {
        assert_eq!(s.ok(&[path]), "\"tsc\"\n", "{path}");
    }
    let root = s.ok(&[]);
    for path in [".", "$", ""] {
        assert_eq!(s.ok(&[path]), root, "{path}");
    }
    assert_eq!(s.ok(&[".items[0]"]), "1\n");
    assert_eq!(s.ok(&["$.items[2]"]), "3\n");
    assert_eq!(s.ok(&["items.[1]"]), "2\n");
    s.write("array.json", r#"[{"a": 1}, {"a": 2}]"#);
    let output = s.cmd().args(["array.json", ".[1].a"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n");
    let output = s.cmd().args(["array.json", "$[0].a"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout), "1\n");
}

#[test]
fn literal_root_key_still_wins_over_path_parsing() {
    let s = Sandbox::new(PACKAGE);
    assert_eq!(s.ok(&["settings.title"]), "\"literal\"\n");
    assert_eq!(s.ok(&["[\"settings.title\"]"]), "\"literal\"\n");
}

#[test]
fn bracket_keys_hold_dots_brackets_and_escaped_quotes() {
    let s = Sandbox::new(PACKAGE);
    assert_eq!(s.ok(&[r#"dots["key.with.dots"]["x[0]"]"#]), "\"deep\"\n");
    assert_eq!(s.ok(&["dots['key.with.dots']['x[0]']"]), "\"deep\"\n");
    assert_eq!(s.ok(&[r#"dots["say \"hi\""]"#]), "1\n");
    assert_eq!(s.ok(&[r"dots['it\'s']"]), "2\n");
    assert_eq!(s.ok(&[r#"dots["it's"]"#]), "2\n");
    assert_eq!(s.ok(&[r#"dots[ "it's" ]"#]), "2\n");
    let text = s.fails(&[r#"dots["open"#]);
    assert!(
        text.contains("invalid path") && text.contains("unclosed quote"),
        "{text}"
    );
}

#[test]
fn jq_quoted_fields_read_nested_keys_without_a_retry() {
    let s = Sandbox::new(
        r#"{
        "packages":{"node_modules/astro":{"version":"7.5.1"},"@scope/a.b":[{"x[0]":4}]},
        "say \"hi\"":true, "$":{"open file":42}, "":9
    }"#,
    );
    for query in [
        r#"packages."node_modules/astro".version"#,
        r#".packages."node_modules/astro".version"#,
        r#"."packages"."node_modules/astro"."version""#,
        r#"packages["node_modules/astro"].version"#,
        "packages.node_modules/astro.version",
    ] {
        assert_eq!(s.ok(&[query]), "\"7.5.1\"\n", "{query}");
    }
    assert_eq!(s.ok(&[r#".packages."@scope/a.b"[-1]."x[0]""#]), "4\n");
    assert_eq!(s.ok(&[r#"."say \"hi\"""#]), "true\n");
    assert_eq!(s.ok(&[r#"$."open file""#]), "42\n");
    assert_eq!(s.ok(&[r#"."""#]), "9\n");
    assert_eq!(
        s.ok(&[r#"packages."node_modules/astro""#, "--keys"]),
        "version\n"
    );
    assert!(s
        .ok(&["--has", r#"packages."node_modules/astro".version"#])
        .contains(": all 1"));
    for invalid in [
        r#"packages."node_modules/astro"#,
        r#"packages."node_modules/astro"x"#,
        r#"packages."@scope/a.b"[*]"#,
    ] {
        s.fails(&[invalid]);
    }
}

#[test]
fn quoted_field_alias_never_redirects_a_write_or_shadows_literal_keys() {
    let original = r#"{"k":{"name":1,"x=y":2,"\"price\"":3,"price":4},"k.\"title\"":5}"#;
    let s = Sandbox::new(original);
    assert_eq!(s.ok(&[r#"k."price""#]), "3\n");
    assert_eq!(s.ok(&[r#"k."title""#]), "5\n");
    assert_eq!(s.ok(&[r#"k."name""#]), "1\n");
    for args in [
        ["--set", r#"k."name"=9"#],
        ["--set", r#"k."x=y"=8"#],
        ["--delete", r#"k."name""#],
        ["--expect", r#"k."name"=1"#],
    ] {
        assert!(s.fails(&args).contains("bracket notation"));
        assert_eq!(s.read(), original);
    }
    for incomplete in [r#"k."x=y""#, r#"k["x=y"]"#] {
        assert!(s
            .fails(&["--set", incomplete])
            .contains("expects path=value"));
        assert_eq!(s.read(), original);
    }
    s.ok(&["--set", r#"k."price"=6"#, "--set", r#"k["name"]=8"#]);
    assert_eq!(s.ok(&[r#"k["\"price\""]"#]), "6\n");
    assert_eq!(s.ok(&["k.price"]), "4\n");
    assert_eq!(s.ok(&["k.name"]), "8\n");
    s.write(
        "data.json",
        r#"{"k":{"\"branch\"":{},"branch":{"leaf":12}}}"#,
    );
    s.fails(&[r#"k."branch".leaf"#]);
    s.ok(&["--set", r#"k."branch".leaf=9"#]);
    assert_eq!(s.ok(&[r#"k."branch".leaf"#]), "9\n");
    assert_eq!(s.ok(&["k.branch.leaf"]), "12\n");
}

#[test]
fn negative_indices_count_from_the_end() {
    let s = Sandbox::new(PACKAGE);
    assert_eq!(s.ok(&["items[-1]"]), "3\n");
    assert_eq!(s.ok(&["items[-3]"]), "1\n");
    let text = s.fails(&["items[-4]"]);
    assert!(
        text.contains("path not found: items has 3 elements, no [-4]"),
        "{text}"
    );
    s.ok(&["--set", "items[-1]=30"]);
    assert_eq!(
        s.ok(&["items"]).split_whitespace().collect::<String>(),
        "[1,2,30]"
    );
    s.ok(&["--delete", "items[-1]"]);
    assert_eq!(
        s.ok(&["items"]).split_whitespace().collect::<String>(),
        "[1,2]"
    );
    let before = s.read();
    let text = s.fails(&["--set", "items[-3]=0"]);
    assert!(
        text.contains("path not found: items has 2 elements, no [-3]"),
        "{text}"
    );
    assert!(
        text.contains("--set only replaces existing array elements"),
        "{text}"
    );
    assert_eq!(s.read(), before);
}

#[test]
fn wildcards_and_malformed_paths_are_invalid() {
    let s = Sandbox::new(PACKAGE);
    for path in [
        "items[]",
        "items[*]",
        "scripts..build",
        "..scripts",
        "items[ ]",
    ] {
        let text = s.fails(&[path]);
        assert!(
            text.contains(&format!(
                r#"invalid path {path:?}: use a.b[0].c or ['key.with.dots']; no wildcards (use --keys to list)"#
            )),
            "{path}: {text}"
        );
    }
    let text = s.fails(&["items[x]"]);
    assert!(text.contains("invalid path"), "{text}");
    assert!(
        text.contains("index must be an integer like [0] or [-1], or a quoted key like ['x']"),
        "{text}"
    );
    for (path, why) in [
        ("items[", "unclosed ["),
        ("scripts.", "ends with a dot"),
        ("items[0]x", "expected . or ["),
        ("a]", "unexpected ]"),
    ] {
        let text = s.fails(&[path]);
        assert!(
            text.contains("invalid path") && text.contains(why),
            "{path}: {text}"
        );
    }
    // `--keys` is the real option the wildcard message names.
    assert!(s.ok(&["scripts", "--keys"]).starts_with("build\ntest\n"));
}

#[test]
fn not_found_names_the_failing_segment_and_what_is_there() {
    let s = Sandbox::new(PACKAGE);
    let text = s.fails(&["scripts.biuld"]);
    assert!(
        text.contains(r#"path not found: no key "biuld" in scripts; keys: build, test, lint, a, b, c, d, e (+3 more)"#),
        "{text}"
    );
    let text = s.fails(&["nmae"]);
    assert!(
        text.contains(r#"path not found: no key "nmae" at root; keys: name, scripts, items, dots, settings.title"#),
        "{text}"
    );
    let text = s.fails(&["items[7]"]);
    assert!(
        text.contains("path not found: items has 3 elements, no [7]"),
        "{text}"
    );
    let text = s.fails(&["name.first"]);
    assert!(
        text.contains("path not found: name is a string, not an object"),
        "{text}"
    );
    let text = s.fails(&["scripts[0]"]);
    assert!(
        text.contains("path not found: scripts is an object, not an array"),
        "{text}"
    );
    let text = s.fails(&["items.0"]);
    assert!(
        text.contains("path not found: items is an array, not an object; use items[0]"),
        "{text}"
    );
    s.write("data.json", "[1]");
    let text = s.fails(&["a"]);
    assert!(
        text.contains("path not found: root is an array, not an object"),
        "{text}"
    );
    let text = s.fails(&["[1]"]);
    assert!(
        text.contains("path not found: root has 1 element, no [1]"),
        "{text}"
    );
}

#[test]
fn set_and_delete_use_the_same_paths_and_messages() {
    let s = Sandbox::new(r#"{"a": {"b": {}}, "list": [1, 2], "k.v": {"x": 1}}"#);
    s.ok(&["--set", ".a.b.c=1"]);
    s.ok(&["--set", r#"["k.v"]["y"]=2"#]);
    assert_eq!(s.ok(&[r#"["k.v"].y"#]), "2\n");
    s.ok(&["--set", "$.list[0]=9"]);
    assert_eq!(s.ok(&["list[0]"]), "9\n");
    s.ok(&["--delete", r#".["k.v"].x"#]);
    assert_eq!(
        s.ok(&["--has", r#"["k.v"].x"#, "--has", "a.b.c"])
            .lines()
            .nth(1),
        Some(r#""[\"k.v\"].x": missing in data.json"#)
    );

    let before = s.read();
    let text = s.fails(&["--set", "a.b.c.d.e=1"]);
    assert!(
        text.contains(r#"parent path not found: a.b.c is a number, not an object"#),
        "{text}"
    );
    let text = s.fails(&["--set", "a.x.y=1"]);
    assert!(
        text.contains(r#"parent path not found: no key "x" in a; keys: b; create it first with --set 'a.x={}'"#),
        "{text}"
    );
    let text = s.fails(&["--set", "a.x[0]=1"]);
    assert!(
        text.contains("create it first with --set 'a.x=[null]'"),
        "{text}"
    );
    let text = s.fails(&["--set", "missing.child=1"]);
    assert!(
        text.contains(r#"parent path not found: no key "missing" at root"#),
        "{text}"
    );
    let text = s.fails(&["--delete", "absent"]);
    assert!(
        text.contains(r#"path not found: no key "absent" at root"#),
        "{text}"
    );
    let text = s.fails(&["--delete", "list[5]"]);
    assert!(
        text.contains("path not found: list has 2 elements, no [5]"),
        "{text}"
    );
    let text = s.fails(&["--set", "list.x=1"]);
    assert!(
        text.contains("path not found: list is an array, not an object"),
        "{text}"
    );
    let text = s.fails(&["--delete", "."]);
    assert!(text.contains("nonempty path"), "{text}");
    let text = s.fails(&["--set", "list[]=1"]);
    assert!(text.contains("no wildcards"), "{text}");
    assert_eq!(s.read(), before);

    // The hint's own command works.
    s.ok(&["--set", "a.x={}"]);
    s.ok(&["--set", "a.x.y=1"]);
    assert_eq!(s.ok(&["a.x.y"]), "1\n");
}

#[test]
fn yaml_and_toml_take_the_same_paths() {
    let s = Sandbox::new("{}");
    s.write("data.yaml", "a:\n  b: [3, 4]\n");
    s.write("data.toml", "[a]\nb = [5, 6]\n");
    for (file, value) in [("data.yaml", "4\n"), ("data.toml", "6\n")] {
        let output = s.cmd().args([file, ".a.b[-1]"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), value);
        for (set, change) in [(".a.b[-1]=1", "a.b[-1]: "), ("$.a[\"b\"][0]=2", "a.b[0]: ")] {
            let output = s.cmd().args([file, "--set", set]).output().unwrap();
            let text = String::from_utf8_lossy(&output.stdout);
            assert!(
                text.starts_with(&format!("updated {file}: 1 replaced\n  {change}")),
                "{text}"
            );
        }
    }
    let text = |file: &str| fs::read_to_string(s.path().join(file)).unwrap();
    assert_eq!(text("data.yaml"), "a:\n  b: [2, 1]\n");
    assert_eq!(text("data.toml"), "[a]\nb = [2, 1]\n");
}

/// The arguments of a parent-missing hint, as a shell passes them on.
fn hint(text: &str) -> Vec<String> {
    let (_, mut rest) = text
        .trim_end()
        .split_once("; create it first with ")
        .expect("hint");
    let mut arguments = Vec::new();
    while let Some(quoted) = rest.trim_start().strip_prefix("--set ") {
        let quote = quoted.chars().next().unwrap();
        assert!(matches!(quote, '\'' | '"'), "{text}");
        let (argument, after) = quoted[1..].split_once(quote).unwrap();
        arguments.extend(["--set".to_owned(), argument.to_owned()]);
        rest = after;
    }
    assert!(rest.is_empty() && !arguments.is_empty(), "{text}");
    arguments
}

#[test]
fn every_parent_missing_hint_works_pasted_verbatim() {
    for (data, set, read, value) in [
        ("{}", "q[0].x=1", "q[0].x", "1\n"),
        ("{}", "q[-1].x=1", "q[0].x", "1\n"),
        ("{}", "q[0]=5", "q[0]", "5\n"),
        ("{}", "q[1][0]=2", "q[1][0]", "2\n"),
        ("{}", "q[0][0].k=3", "q[0][0].k", "3\n"),
        ("{}", "q[0].a[1].b.c=3", "q[0].a[1].b.c", "3\n"),
        ("{}", "a.b.c.d=1", "a.b.c.d", "1\n"),
        (r#"{"a":{}}"#, "a.b.d=1", "a.b.d", "1\n"),
        (r#"{"a":{}}"#, r#"a["x=y"].z=1"#, r#"a["x=y"].z"#, "1\n"),
        (r#"{"a":[{}]}"#, "a[0].list[2]=7", "a[0].list[2]", "7\n"),
        // A leading `-` is not read as an option.
        ("{}", ".-n.x=1", ".-n.x", "1\n"),
        ("{}", r#"["--set"]["-y"].x=1"#, ".--set.-y.x", "1\n"),
        ("{}", "['$'].x=1", "$.x", "1\n"),
    ] {
        let s = Sandbox::new(data);
        let text = s.fails(&["--set", set]);
        let fix = hint(&text);
        assert!(fix.iter().all(|argument| !argument.contains('"')), "{text}");
        s.ok(&fix.iter().map(String::as_str).collect::<Vec<_>>());
        s.ok(&["--set", set]);
        assert_eq!(s.ok(&[read]), value, "{set} after {fix:?}");
    }
    // The array skeleton for a final index holds nulls, and an object parent gets {}.
    let s = Sandbox::new(r#"{"a":{}}"#);
    for (set, shown) in [
        ("q[1]=5", "--set 'q=[null,null]'"),
        ("q[0].x=1", "--set 'q=[{}]'"),
        ("a.b.d=1", "--set 'a.b={}'"),
        // No step needs a `"`.
        ("a.b.c.d=1", "--set 'a.b={}' --set 'a.b.c={}'"),
        ("a.b c.d.e=1", "--set 'a.b c={}' --set 'a.b c.d={}'"),
        (
            r#"a["x.y"][1].z.w=1"#,
            r#"--set "a['x.y']=[null,{}]" --set "a['x.y'][1].z={}""#,
        ),
        (".-n.x=1", "--set '.-n={}'"),
        ("['$'].x=1", "--set '.$={}'"),
        ("./api/v1.get=1", "--set './api/v1={}'"),
    ] {
        let text = s.fails(&["--set", set]);
        assert!(
            text.trim_end()
                .ends_with(&format!("; create it first with {shown}")),
            "{set}: {text}"
        );
    }
    for args in [
        // A long array, keys that no quotes keep in every shell, and nothing to set.
        &["--set", "q[500]=1"][..],
        &["--set", r#"["say \"hi\""].x=1"#],
        &["--set", "it's $5.x=1"],
        &["--set", "it\u{2019}s.x=1"],
        &["--set", r"C:\dir.x=1"],
        &["--set", "http://x.y=1"],
        &["--delete", "b.c"],
        // `b.x={}` would be undone.
        &["--set", "b={}", "--set", "b.x.y=1"],
        // The call would still fail, or read `x.y` as the new key.
        &["--set", "n.x=1", "--set", "n=2", "--set", "n.x.y=1"],
        &["--set", "n.x=1", "--set", "a.b.c=1", "--set", "a[0]=1"],
        &["--set", "x={}", "--set", "['x.y'].z=1", "--set", "x.y=1"],
    ] {
        let text = s.fails(args);
        assert!(!text.contains("create it first"), "{args:?}: {text}");
    }
}

#[test]
fn a_hint_creates_every_missing_parent_once() {
    for (data, sets, shown, after) in [
        (
            "{}",
            &["a.x=1", "b.y=2"][..],
            "--set 'a={}' --set 'b={}'",
            r#"{"a":{"x":1},"b":{"y":2}}"#,
        ),
        // The second change needs less of `a`, the third more.
        (
            "{}",
            &["a.b.c=1", "a.d=2", "a.b.e.f=3", "q[1].x=4", "q[1].y=5"],
            "--set 'a={}' --set 'a.b={}' --set 'a.b.e={}' --set 'q=[null,{}]'",
            r#"{"a":{"b":{"e":{"f":3},"c":1},"d":2},"q":[null,{"x":4,"y":5}]}"#,
        ),
        // Changes that work are left alone, wherever they are.
        (
            r#"{"k":0}"#,
            &["k=1", "a.x=2", r#"{"m.n":3}"#, "['b.c'].y=4"],
            r#"--set 'a={}' --set "['b.c']={}""#,
            r#"{"k":1,"a":{"x":2},"b.c":{"y":4},"m.n":3}"#,
        ),
        // A `$` key that the first change needs is there for the second.
        (
            "{}",
            &["['$'].x=1", "$.y.z=2"],
            "--set '.$={}' --set '.$.y={}'",
            r#"{"$":{"y":{"z":2},"x":1}}"#,
        ),
    ] {
        let s = Sandbox::new(data);
        let sets: Vec<&str> = sets.iter().flat_map(|set| ["--set", set]).collect();
        let text = s.fails(&sets);
        assert!(
            text.trim_end()
                .ends_with(&format!("; create it first with {shown}")),
            "{text}"
        );
        assert_eq!(s.read(), data);
        s.ok(&hint(&text).iter().map(String::as_str).collect::<Vec<_>>());
        s.ok(&sets);
        assert_eq!(s.read(), after);
    }
}

/// Every hint does in a real shell what it does when its arguments are passed directly.
#[test]
fn hints_survive_bash_powershell_7_and_windows_powershell() {
    // The key, and whether there is a hint for it.
    let keys = [
        ("plain", true),
        ("two words", true),
        (" a ", true),
        ("", true),
        ("x.y", true),
        ("x.y z", true),
        ("e=q", true),
        ("a]", true),
        ("{", true),
        ("-n", true),
        ("--set", true),
        ("--%", true),
        ("it's", true),
        ("it's me", true),
        ("$", true),
        ("$HOME", true),
        ("$(x)", true),
        ("`t", true),
        ("!x", true),
        ("%PATH%", true),
        ("@a", true),
        ("&|<>;*?~#,", true),
        ("/api", true),
        ("/api/{id}", true),
        ("//", true),
        ("a/b", true),
        ("日本 é😀", true),
        ("http://x", false),
        ("d\"q", false),
        ("back\\slash", false),
        ("it\u{2019}s", false),
        ("\u{201c}q\u{201d}", false),
        ("it's $5", false),
        ("it's.x", false),
        ("a\tb", false),
    ];
    let s = Sandbox::new("{}");
    let (mut hints, mut expected) = (Vec::new(), Vec::new());
    for (key, has_hint) in keys {
        s.write("data.json", "{}");
        let set = format!("[{}].x.y=1", serde_json::json!(key));
        let text = s.fails(&["--set", &set]);
        let Some((_, shown)) = text.trim_end().split_once("; create it first with ") else {
            assert!(!has_hint, "{key:?}: {text}");
            continue;
        };
        assert!(has_hint, "{key:?}: {text}");
        let fix = hint(&text);
        s.ok(&fix.iter().map(String::as_str).collect::<Vec<_>>());
        hints.push(shown.to_owned());
        expected.push(s.read());
        s.ok(&["--set", &set]);
        let value: serde_json::Value = serde_json::from_str(&s.read()).unwrap();
        assert_eq!(value, serde_json::json!({key: {"x": {"y": 1}}}));
    }
    // All of them in one call, and so in one hint.
    s.write("data.json", "{}");
    let sets: Vec<String> = keys
        .iter()
        .filter(|(_, has_hint)| *has_hint)
        .flat_map(|(key, _)| {
            [
                "--set".into(),
                format!("[{}].x.y=1", serde_json::json!(key)),
            ]
        })
        .collect();
    let sets: Vec<&str> = sets.iter().map(String::as_str).collect();
    let text = s.fails(&sets);
    let fix = hint(&text);
    assert_eq!(fix.len(), 2 * sets.len(), "{text}");
    s.ok(&fix.iter().map(String::as_str).collect::<Vec<_>>());
    let (_, shown) = text
        .trim_end()
        .split_once("; create it first with ")
        .unwrap();
    hints.push(shown.to_owned());
    expected.push(s.read());
    s.ok(&sets);
    let git_bash = r"C:\Program Files\Git\bin\bash.exe";
    let shells: &[(&str, bool)] = if cfg!(windows) {
        &[("powershell", true), ("pwsh", false), (git_bash, false)]
    } else {
        &[("bash", false), ("pwsh", false)]
    };
    for (shell, required) in shells {
        let is_bash = shell.contains("bash");
        let exe = env!("CARGO_BIN_EXE_bykit").replace('\'', if is_bash { r"'\''" } else { "''" });
        let call = if is_bash { "" } else { "& " };
        let mut script = String::new();
        for (n, hint) in hints.iter().enumerate() {
            s.write(&format!("{n}.json"), "{}");
            script += &format!("{call}'{exe}' json {n}.json {hint}\n");
        }
        let mut command = std::process::Command::new(shell);
        if is_bash {
            command.args(["-c", &script]);
        } else {
            let units: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let script = data_encoding::BASE64.encode(&units);
            command.args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &script]);
        }
        let output = command
            .current_dir(s.path())
            .env("BYKIT_STATS", "off")
            .env("XDG_CONFIG_HOME", s.home.path())
            .env("XDG_STATE_HOME", s.home.path())
            .output();
        let Ok(output) = output else {
            assert!(!required, "{shell} is missing");
            println!("{shell} is not installed");
            continue;
        };
        for (n, (hint, expected)) in hints.iter().zip(&expected).enumerate() {
            let written = fs::read_to_string(s.path().join(format!("{n}.json"))).unwrap();
            assert_eq!(&written, expected, "{shell}: {hint}\n{output:?}");
        }
        println!("{shell}: {} hints", hints.len());
    }
}

#[test]
fn suggested_paths_have_no_double_quotes() {
    let s = Sandbox::new(r#"{"a": {"0": 1}, "k.v": [1], "1": 2, "-2": 3}"#);
    for (path, shown, value) in [
        ("a[0]", "a.0", "1\n"),
        (r#"["k.v"].0"#, "['k.v'][0]", "1\n"),
        ("[1]", "1", "2\n"),
        ("[-2]", ".-2", "3\n"),
    ] {
        let text = s.fails(&[path]);
        assert!(
            text.trim_end().ends_with(&format!("; use {shown}")),
            "{text}"
        );
        assert_eq!(s.ok(&[shown]), value);
    }
}

/// Without a key `$`, a leading `$` is the root. With one, it is that key, as it was before
/// `$` could mean the root, even where nothing is found.
#[test]
fn a_dollar_key_keeps_its_meaning_in_every_mode() {
    let data = r#"{"$":{"x":1,"l":[5]},"x":2,"l":[6],"y":3}"#;
    let s = Sandbox::new(data);
    assert_eq!(s.ok(&["$.x"]), "1\n");
    assert_eq!(s.ok(&["$.l[0]"]), "5\n");
    assert_eq!(s.ok(&["$[\"x\"]"]), "1\n");
    assert_eq!(s.ok(&["$", "--keys"]), "x\nl\n");
    assert!(s.fails(&["$.y"]).contains(r#"no key "y" in ["$"]"#));
    assert!(s.fails(&["$[0]"]).contains("is an object, not an array"));
    assert_eq!(
        s.ok(&["--has", "$.x", "--has", "$.y"]),
        "2 keys × 1 file: 1 complete, 1 missing somewhere\n\"$.x\": all 1\n\"$.y\": missing in data.json\n"
    );
    s.ok(&["--set", "$.x=10", "--set", "$.y=30"]);
    s.ok(&["--delete", "$.l"]);
    assert_eq!(s.read(), r#"{"$":{"x":10,"y":30},"x":2,"l":[6],"y":3}"#);
    assert_eq!(s.ok(&["$.y"]), "30\n");
    // Plain and leading-dot paths still start at the root.
    assert_eq!(s.ok(&[".x"]), "2\n");
    assert_eq!(s.ok(&[".$.x"]), "10\n");

    let s = Sandbox::new(r#"{"x":2}"#);
    assert_eq!(s.ok(&["$.x"]), "2\n");
    assert!(s.ok(&["--has", "$.x"]).ends_with("\"$.x\": all 1\n"));
    s.ok(&["--set", "$.x=3", "--set", "$.y=4"]);
    s.ok(&["--delete", "$.x"]);
    assert_eq!(s.read(), r#"{"y":4}"#);
    assert!(s.fails(&["--set", "$=1"]).contains("nonempty path"));
    // A key `$` that a change adds counts only for the changes after it.
    s.ok(&["--set", "['$']={}", "--set", "$.z=1"]);
    assert_eq!(s.read(), r#"{"y":4,"$":{"z":1}}"#);
    for (file, data) in [
        ("a.yaml", "$:\n  x: 1\nx: 2\n"),
        ("a.toml", "x = 2\n[\"$\"]\nx = 1\n"),
    ] {
        s.write(file, data);
        let run = |args: &[&str]| {
            let output = s.cmd().arg(file).args(args).output().unwrap();
            String::from_utf8_lossy(&output.stdout).into_owned()
        };
        run(&["--set", "$.x=5"]);
        assert_eq!(run(&["$.x"]) + &run(&["x"]), "5\n2\n", "{file}");
    }
}

/// How a path is read does not depend on its own change, and one call does what separate
/// calls in the same order do.
#[test]
fn a_change_does_not_change_how_its_own_path_is_read() {
    for path in ["$.$", r#"$["$"]"#, "$['$']", ".$", "['$']"] {
        for (file, data) in [("a.json", "{}"), ("a.yaml", "x: 1\n"), ("a.toml", "")] {
            let s = Sandbox::new("{}");
            s.write(file, data);
            let run = |args: &[&str]| {
                let output = s.cmd().arg(file).args(args).output().unwrap();
                assert!(output.status.success(), "{path} {file}: {output:?}");
                String::from_utf8_lossy(&output.stdout).into_owned()
            };
            run(&["--set", &format!("{path}=1")]);
            // The key `$` is there now, so a leading `$` is that key in every mode.
            assert_eq!(run(&["$"]) + &run(&[".$"]), "1\n1\n", "{path} {file}");
            assert!(run(&["--has", "$"]).contains("all 1"), "{path} {file}");
            assert!(run(&["--has", "$.$"]).contains("missing"), "{path} {file}");
            run(&["--set", "$=2"]);
            assert_eq!(run(&["$"]), "2\n", "{path} {file}");
            if file == "a.json" {
                run(&["--delete", "$"]);
                assert_eq!(s.cmd().args([file, "."]).output().unwrap().stdout, b"{}\n");
            }
        }
    }
    for (sets, after) in [
        (&["$.x=1", "$.$={}", "$.x=3"][..], r#"{"x":1,"$":{"x":3}}"#),
        (&["$.x=1", r#"{"$":{}}"#], r#"{"x":1,"$":{}}"#),
        (&["$.$=1", "$=2", ".$=3"], r#"{"x":2,"$":3}"#),
        (&["$.$={}", "$.$=1"], r#"{"x":2,"$":{"$":1}}"#),
    ] {
        let s = Sandbox::new(r#"{"x":2}"#);
        s.ok(&sets
            .iter()
            .flat_map(|set| ["--set", set])
            .collect::<Vec<_>>());
        assert_eq!(s.read(), after, "{sets:?}");
        let s = Sandbox::new(r#"{"x":2}"#);
        for set in sets {
            s.ok(&["--set", set]);
        }
        assert_eq!(s.read(), after, "{sets:?}");
    }
    // The second `$.$` is below the new key.
    let s = Sandbox::new("{}");
    let text = s.fails(&["--set", "$.$=1", "--set", "$.$=2"]);
    assert!(text.contains(r#"["$"] is a number"#), "{text}");
    assert_eq!(s.read(), "{}");
}

/// A leading `.` was never valid outside a literal root key, so it starts at the root in
/// every mode; a literal key such as `.hidden` still comes first.
#[test]
fn a_leading_dot_is_the_same_path_in_every_mode() {
    let s = Sandbox::new(r#"{"hidden":1}"#);
    assert!(s
        .ok(&["--has", ".hidden"])
        .ends_with("\".hidden\": all 1\n"));
    assert_eq!(s.ok(&[".hidden"]), "1\n");
    s.ok(&["--set", ".hidden=2"]);
    assert_eq!(s.read(), r#"{"hidden":2}"#);
    s.ok(&["--set", r#"{".hidden":3}"#]);
    s.ok(&["--set", ".hidden=4"]);
    assert_eq!(s.read(), r#"{"hidden":2,".hidden":4}"#);
    assert_eq!(s.ok(&[".hidden"]), "4\n");
    s.ok(&["--delete", ".hidden"]);
    assert_eq!(s.read(), r#"{"hidden":2}"#);
    assert!(s
        .ok(&["--has", ".other"])
        .ends_with("missing in data.json\n"));
}

#[test]
fn set_splits_at_the_first_equals_outside_brackets() {
    let s = Sandbox::new(r#"{"a":{}}"#);
    s.ok(&["--set", r#"a["x=y"]=1"#]);
    s.ok(&["--set", r#"a['p=q']=2"#]);
    s.ok(&["--set", r#"a["say \"=\" ok"]=3"#]);
    s.ok(&["--set", r#"["r=s"]=v=w"#]);
    let value: serde_json::Value = serde_json::from_str(&s.read()).unwrap();
    assert_eq!(value["a"]["x=y"], 1);
    assert_eq!(value["a"]["p=q"], 2);
    assert_eq!(value["a"]["say \"=\" ok"], 3);
    assert_eq!(value["r=s"], "v=w");
    // Outside brackets the first `=` still splits: path `b`, value `c=1`.
    s.ok(&["--set", "b=c=1"]);
    assert_eq!(s.ok(&["b"]), "\"c=1\"\n");
}

#[test]
fn literal_root_keys_still_set_with_dots_and_brackets() {
    let s = Sandbox::new(r#"{"settings.title":"x","odd[":"y","a=b":"z"}"#);
    s.ok(&["--set", "settings.title=New"]);
    // An unbalanced `[` falls back to the first `=`, as before.
    s.ok(&["--set", "odd[=Y"]);
    // A root key holding `=` is set through the JSON object form, as before.
    s.ok(&["--set", r#"{"a=b":"Z"}"#]);
    let value: serde_json::Value = serde_json::from_str(&s.read()).unwrap();
    assert_eq!(value["settings.title"], "New");
    assert_eq!(value["odd["], "Y");
    assert_eq!(value["a=b"], "Z");
}

#[test]
fn a_pattern_reads_one_key_of_every_file() {
    let s = Sandbox::new(r#"{"name":"top"}"#);
    fs::create_dir(s.path().join("config")).unwrap();
    s.write("config/a.json", r#"{"name":"a","list":[1,2]}"#);
    s.write("config/b.json", r#"{"name":"b"}"#);
    let run = |args: &[&str]| {
        let output = s.cmd().args(args).output().unwrap();
        (
            output.status.code().unwrap(),
            String::from_utf8([output.stdout, output.stderr].concat()).unwrap(),
        )
    };
    assert_eq!(
        run(&["config/*.json", "name"]),
        (0, "config/a.json: \"a\"\nconfig/b.json: \"b\"\n".to_owned())
    );
    let (code, text) = run(&["config/*.json", "list"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("config/a.json"), "{text}");
    assert!(text.contains("config/b.json: error"), "{text}");
    // Each file's error, not only the first.
    let (code, text) = run(&["config/*.json", "absent"]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("config/a.json: error"), "{text}");
    assert!(text.contains("config/b.json: error"), "{text}");
    let (code, text) = run(&["none/*.json", "name"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("no file matches none/*.json"), "{text}");
}

const NUMBERS: &str = "{\n  \"a\": 1,\n  \"id\": 9007199254740993123456,\n  \"pi\": 3.141592653589793238,\n  \"low\": -9223372036854775809, \"huge\": 1E400,\n  \"list\": [1.50, -0, \"\\u0041\"]\n}\n";

#[test]
fn a_write_leaves_every_other_byte_and_reads_print_numbers_as_written() {
    let s = Sandbox::new(NUMBERS);
    for (key, number) in [
        ("id", "9007199254740993123456"),
        ("pi", "3.141592653589793238"),
        ("low", "-9223372036854775809"),
        ("huge", "1E400"),
        ("list[0]", "1.50"),
        ("list[1]", "-0"),
    ] {
        assert_eq!(s.ok(&[key]), format!("{number}\n"));
    }
    assert!(s.ok(&[]).contains("\"pi\": 3.141592653589793238,"));
    s.ok(&["--set", "a=2"]);
    assert_eq!(s.read(), NUMBERS.replace("\"a\": 1,", "\"a\": 2,"));
    // New values keep their spelling too, and a number is not compared as a float.
    s.ok(&["--set", "a=12345678901234567890.5"]);
    assert!(s.read().contains("\"a\": 12345678901234567890.5,"));
    s.ok(&["--expect", "huge=1e400", "--expect", "list[0]=1.5"]);
    let (code, text) = s.json(&["--expect", "id=9007199254740993000000"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("found 9007199254740993123456"), "{text}");
    let text = s.fails(&["id.x"]);
    assert!(text.contains("id is a number"), "{text}");
}

#[test]
fn jsonc_keeps_the_text_of_numbers_through_a_write() {
    let s = Sandbox::new("{}");
    s.write(
        "c.jsonc",
        "// c\n{\"big\":12345678901234567890123,\"a\":1,}",
    );
    let json = |args: &[&str]| {
        let output = s.cmd().arg("c.jsonc").args(args).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    assert_eq!(json(&["big"]), "12345678901234567890123\n");
    json(&["--set", "a=1.50"]);
    assert_eq!(
        fs::read_to_string(s.path().join("c.jsonc")).unwrap(),
        "{\"big\":12345678901234567890123,\"a\":1.50}"
    );
}

#[test]
fn members_are_added_and_deleted_in_the_files_own_layout() {
    let s = Sandbox::new("{\r\n  \"list\": [1, 2, 3],\r\n  \"o\": { \"x\": 1.0 }\r\n}\r\n");
    s.ok(&["--set", "o.y=2", "--set", "n={\"k\":[]}"]);
    s.ok(&["--delete", "list[1]"]);
    assert_eq!(
        s.read(),
        "{\r\n  \"list\": [1, 3],\r\n  \"o\": { \"x\": 1.0, \"y\": 2 },\r\n  \"n\": {\r\n    \"k\": []\r\n  }\r\n}\r\n"
    );
    s.ok(&["--delete", "n", "--delete", "o.x", "--delete", "list[1]"]);
    assert_eq!(
        s.read(),
        "{\r\n  \"list\": [1],\r\n  \"o\": { \"y\": 2 }\r\n}\r\n"
    );
    s.ok(&["--delete", "o.y", "--delete", "list"]);
    s.ok(&["--set", "o.z=1"]);
    assert_eq!(s.read(), "{\r\n  \"o\": {\r\n    \"z\": 1\r\n  }\r\n}\r\n");
    // Of a key that is there twice, the last counts, and deleting takes both.
    let s = Sandbox::new(r#"{"d":1,"e":0,"d":2}"#);
    s.ok(&["--set", "d=3"]);
    assert_eq!(s.read(), r#"{"d":1,"e":0,"d":3}"#);
    s.ok(&["--delete", "d"]);
    assert_eq!(s.read(), r#"{"e":0}"#);
}

#[test]
fn a_text_cannot_pass_for_a_number() {
    // What an earlier build marked its numbers with.
    let text = "{\"a\":1,\"s\":\"\\u0000bykit-number:5\",\"k\":{\"\\u0000bykit-number:z\":1}}";
    let s = Sandbox::new(text);
    assert_eq!(s.ok(&["s"]), "\"\\u0000bykit-number:5\"\n");
    let (code, _) = s.json(&["--expect", "s=5"]);
    assert_eq!(code, 1);
    s.ok(&["--set", "a=2"]);
    assert_eq!(s.read(), text.replace("\"a\":1", "\"a\":2"));
    s.ok(&["--set", r#"a="\u0000bykit-number:7""#]);
    assert!(s.read().starts_with(r#"{"a":"\u0000bykit-number:7","#));
    // Exponents that no counter holds are not 0.
    let s = Sandbox::new(r#"{"a":1.0}"#);
    let huge = format!("a=1e{}", "9".repeat(40));
    let (code, text) = s.json(&["--expect", &huge]);
    assert_eq!(code, 1, "{text}");
}

#[test]
fn many_changes_give_what_one_after_the_other_gives() {
    let start = "{\n  \"a\": {\"x\": 1, \"y\": [1, 2, {\"z\": 3}]},\n  \"b\": 2,\n  \"c\": {},\n  \"d\": [\n    4\n  ]\n}\n";
    let changes: [(&str, &str); 15] = [
        ("--set", "b=3"),
        ("--set", "a.y[2].z=30"),
        ("--set", "a.y[2].w=31"),
        ("--set", "a.y[2].v=32"),
        ("--set", "a.y[2].w=33"),
        ("--set", "a.y[0]={\"n\":1}"),
        ("--set", "a.y[0].n=2"),
        ("--set", "c.one=1"),
        ("--set", "c.two=2"),
        ("--set", "e=5"),
        ("--set", "f={\"g\":[]}"),
        ("--set", "f.h=6"),
        ("--set", "d=7"),
        ("--set", "a=8"),
        ("--set", "g=9"),
    ];
    for count in 1..=changes.len() {
        let once = Sandbox::new(start);
        let args: Vec<&str> = changes[..count].iter().flat_map(|&(a, b)| [a, b]).collect();
        once.ok(&args);
        let each = Sandbox::new(start);
        for &(flag, change) in &changes[..count] {
            each.ok(&[flag, change]);
        }
        assert_eq!(once.read(), each.read(), "{count} changes");
    }
    let s = Sandbox::new("{\"a\": 1, \"b\": 2, \"c\": 3, \"d\": 4}");
    s.ok(&["--delete", "d", "--delete", "b"]);
    assert_eq!(s.read(), "{\"a\": 1, \"c\": 3}");
}
