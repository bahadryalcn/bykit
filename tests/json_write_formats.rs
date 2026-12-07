//! `bykit json` writes to YAML and TOML: only the edited bytes change, or nothing is
//! written and the error says why.
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::{json, Value};
use std::{
    fs,
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
    time::{Duration, SystemTime},
};
use tempfile::{tempdir, TempDir};

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

#[test]
fn check_validates_mixed_formats_without_printing_or_rewriting_values() {
    let sandbox = Sandbox::new();
    for (file, text) in [
        ("a.json", "{\"key\": \"value\"}\r\n"),
        ("b.jsonc", "{\"key\": true, /* comment */ }"),
        ("c.yaml", "key: value\n"),
        ("d.toml", "key = \"value\"\n"),
    ] {
        sandbox.write(file, text);
    }
    assert_eq!(
        sandbox.ok(&["a.json", "b.jsonc", "--check", "c.yaml", "d.toml"]),
        "checked 4 files\n"
    );
    assert_eq!(sandbox.text("a.json"), "{\"key\": \"value\"}\r\n");
    let (code, text) = sandbox.json(&["a.json", "key"]);
    assert_eq!((code, text.as_str()), (0, "\"value\"\n"));
}

#[test]
fn check_reports_each_invalid_file_and_refuses_other_modes() {
    let sandbox = Sandbox::new();
    sandbox.write("good.json", "{}");
    sandbox.write("bad.json", "{");
    sandbox.write("bad.toml", "unclosed = [");
    let (code, text) = sandbox.json(&[
        "--check",
        "good.json",
        "bad.json",
        "bad.toml",
        "missing.yaml",
    ]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("checked 4 files: 3 invalid or unreadable"),
        "{text}"
    );
    for file in ["bad.json:", "bad.toml:", "missing.yaml:"] {
        assert!(text.contains(file), "{text}");
    }
    assert!(sandbox
        .fails(&["good.json", "--check", "--set", "x=1"])
        .contains("--check"));
    assert!(sandbox
        .fails(&["good.json", "bad.json", "bad.toml"])
        .contains("--check"));
    assert_eq!(sandbox.text("good.json"), "{}");
}

#[test]
fn check_reports_locations_without_showing_malformed_source() {
    let sandbox = Sandbox::new();
    let value = "fixture_value_not_for_output";
    sandbox.write(
        "bad.toml",
        &format!("# line one\nkey = \"{value}\" trailing\n"),
    );
    sandbox.write("bad.jsonc", &format!("{{\"key\": \"{value}\" trailing}}\n"));
    let (code, text) = sandbox.json(&["--check", "bad.toml", "bad.jsonc"]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("bad.toml: invalid TOML at line 2, column "),
        "{text}"
    );
    assert!(
        text.contains("bad.jsonc: invalid JSONC at line 1, column "),
        "{text}"
    );
    assert!(!text.contains(value), "{text}");
    // A normal read still gives the established detailed syntax diagnostic.
    assert!(sandbox.fails(&["bad.toml"]).contains(value));
}

impl Sandbox {
    fn new() -> Self {
        Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }
    fn path(&self) -> &Path {
        self.root.path()
    }
    fn write(&self, name: &str, bytes: impl AsRef<[u8]>) {
        fs::write(self.path().join(name), bytes).unwrap();
    }
    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.path().join(name)).unwrap()
    }
    fn text(&self, name: &str) -> String {
        String::from_utf8(self.read(name)).unwrap()
    }
    /// Exit code and stdout+stderr of `bykit json ARGS…`.
    fn json(&self, args: &[&str]) -> (i32, String) {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(self.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env("BYKIT_STATS", "off")
            .arg("json")
            .args(args)
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!text.contains("panicked"), "{args:?}: {text}");
        let text = text.strip_prefix("error: ").unwrap_or(&text).to_owned();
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
    /// Runs a write that must fail and leave `names` alone, bytes and modification time.
    fn refuses(&self, names: &[&str], args: &[&str]) -> String {
        let old = SystemTime::now() - Duration::from_secs(3600);
        let state = || {
            let state = names.iter().map(|name| {
                let modified = fs::metadata(self.path().join(name)).unwrap().modified();
                (self.read(name), modified.unwrap())
            });
            state.collect::<Vec<_>>()
        };
        for name in names {
            let file = fs::File::options()
                .write(true)
                .open(self.path().join(name))
                .unwrap();
            file.set_modified(old).unwrap();
        }
        let before = state();
        let text = self.fails(args);
        assert!(state() == before, "{args:?} changed a file: {text}");
        let files = fs::read_dir(self.path()).unwrap().count();
        assert!(files >= names.len(), "a file is missing");
        text
    }
}

const ENCODINGS: [&str; 6] = ["lf", "crlf", "bom", "bom crlf", "utf16le crlf", "utf16be"];

fn encode(text: &str, encoding: &str) -> Vec<u8> {
    let text = if encoding.contains("crlf") {
        text.replace('\n', "\r\n")
    } else {
        text.to_owned()
    };
    if encoding.starts_with("utf16le") {
        let units = text.encode_utf16().flat_map(u16::to_le_bytes);
        [0xff, 0xfe].into_iter().chain(units).collect()
    } else if encoding.starts_with("utf16be") {
        let units = text.encode_utf16().flat_map(u16::to_be_bytes);
        [0xfe, 0xff].into_iter().chain(units).collect()
    } else if encoding.starts_with("bom") {
        [&[0xef, 0xbb, 0xbf], text.as_bytes()].concat()
    } else {
        text.into_bytes()
    }
}

/// Runs `work` on every item on a few threads. Every item runs; a failed assertion in any
/// of them fails the test.
fn in_parallel<T: Send>(items: Vec<T>, work: impl Fn(T) + Sync) {
    let items = Mutex::new(items.into_iter());
    let failed = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| loop {
                let next = items.lock().unwrap().next();
                let Some(item) = next else { break };
                if catch_unwind(AssertUnwindSafe(|| work(item))).is_err() {
                    failed.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    let failed = failed.into_inner();
    assert_eq!(failed, 0, "{failed} cases failed");
}

type Case = (&'static str, &'static [&'static str], &'static str);

/// Every case is `(before, arguments, after)`, checked byte for byte in every encoding.
/// Multi-byte text above the edit shows that char positions become byte positions.
fn check_exact(file: &str, cases: &[Case]) {
    let all = cases
        .iter()
        .flat_map(|case| ENCODINGS.map(|encoding| (case, encoding)));
    in_parallel(all.collect(), |((before, args, after), encoding)| {
        let s = Sandbox::new();
        let top = "# üst yorum 😀 日本\n";
        let bytes = |text: &str| encode(&format!("{top}{text}"), encoding);
        s.write(file, bytes(before));
        let output = s.ok(&[&[file], *args].concat());
        assert!(output.starts_with(&format!("updated {file}: ")), "{output}");
        let written = s.read(file);
        assert!(
            written == bytes(after),
            "{encoding} {args:?}\n--- before\n{before}\n--- expected\n{after}\n--- written\n{}",
            String::from_utf8_lossy(&written)
        );
    });
}

#[test]
fn yaml_edits_change_exactly_the_expected_bytes() {
    check_exact(
        "a.yaml",
        &[
            // Scalars keep their quotes and the comments around them.
            (
                "# above\nadı: değer # beside 😀\n# below\nb: 1\n",
                &["--set", "adı=yeni"],
                "# above\nadı: yeni # beside 😀\n# below\nb: 1\n",
            ),
            (
                "a: 'it''s' # c\nb: \"x\" # d\n",
                &["--set", "a=that's", "--set", "b=say \"ğ\""],
                "a: 'that''s' # c\nb: \"say \\\"ğ\\\"\" # d\n",
            ),
            (
                "a: 'x'   # c\n",
                &["--set", r#"a="two\nlines""#],
                "a: \"two\\nlines\"   # c\n",
            ),
            ("a: 'x' # c\n", &["--set", "a=5"], "a: 5 # c\n"),
            ("a: \"x\"\n", &["--set", "a=true"], "a: true\n"),
            ("a: x\n", &["--set", "a=null"], "a: null\n"),
            ("a: x\n", &["--set", "a=\"5\""], "a: \"5\"\n"),
            ("a: x\n", &["--set", "a=1e100"], "a: 1.0e+100\n"),
            ("a: x\n", &["--set", "a=1.5e-7"], "a: 1.5e-7\n"),
            ("a: x\n", &["--set", "a={}", "--set", "b=[]"], "a: {}\nb: []\n"),
            ("a: {} # c\n", &["--set", "a=x"], "a: x # c\n"),
            ("a: .inf\nb: .nan\n", &["--set", "a=null"], "a: null\nb: .nan\n"),
            // Scalars on several lines.
            (
                "a: one\n  two\n\n  three # c\nb: 1\n",
                &["--set", "a=x"],
                "a: x # c\nb: 1\n",
            ),
            (
                "a: \"one\n  two\" # c\nb:\n  # why\n  deep\n",
                &["--set", "a=x", "--set", "b=w"],
                "a: \"x\" # c\nb:\n  # why\n  w\n",
            ),
            // Empty values.
            ("a:\nb: 1\n", &["--set", "a=x"], "a: x\nb: 1\n"),
            ("a: \nb: 1\n", &["--set", "a=x"], "a: x\nb: 1\n"),
            ("a:   # c\nb:", &["--set", "a=x", "--set", "b=2"], "a: x   # c\nb: 2"),
            ("a: # c\n  # d\nb: 1\n", &["--set", "a=x"], "a: x # c\n  # d\nb: 1\n"),
            (
                "- a\n-\n- # c\n- \n",
                &["--set", "[1]=x", "--set", "[2]=w", "--set", "[-1]=z"],
                "- a\n- x\n- w # c\n- z\n",
            ),
            ("f: {a: , b: }\n", &["--set", "f.a=1"], "f: {a: 1 , b: }\n"),
            // Flow collections.
            (
                "f: {a: 1, 'b': \"ş\" , c: [x, 'y' ]} # son\n",
                &[
                    "--set", "f.a=2", "--set", "f.b=ğ, z", "--set", "f.c[0]=p, q", "--set",
                    "f.c[-1]=w",
                ],
                "f: {a: 2, 'b': \"ğ, z\" , c: [\"p, q\", 'w' ]} # son\n",
            ),
            (
                "f: [\n  \"a\", # bir\n  b # iki\n  ]\n",
                &["--set", "f[1]=http://x", "--set", "f[0]=c"],
                "f: [\n  \"c\", # bir\n  \"http://x\" # iki\n  ]\n",
            ),
            ("f: [a: 1, {\"k\":2}]\n", &["--set", "f[0].a=3", "--set", "f[1].k=4"], "f: [a: 3, {\"k\":4}]\n"),
            // New keys go right after the last value, before any comment below it.
            (
                "a:\n  x: 1 # c\n  # in a\n\n# about b\nb: 2\n",
                &["--set", "a.w=z"],
                "a:\n  x: 1 # c\n  w: z\n  # in a\n\n# about b\nb: 2\n",
            ),
            (
                "a:\n- x\n- y # c\n# end\n",
                &["--set", "b=1", "--set", r#"["c d"]=2"#, "--set", r#"["5"]=3"#],
                "a:\n- x\n- y # c\nb: 1\nc d: 2\n\"5\": 3\n# end\n",
            ),
            ("a: 1", &["--set", "b=2"], "a: 1\nb: 2"),
            ("---\na: 1\n...\n", &["--set", "b=2"], "---\na: 1\nb: 2\n...\n"),
            (
                "-   k: v # c\n    w:\n- - k: 1\n",
                &["--set", "[0].z=1", "--set", "[1][0].z=2"],
                "-   k: v # c\n    w:\n    z: 1\n- - k: 1\n    z: 2\n",
            ),
            (
                "s:\n  run: |\n    ğ\n\n    # content\n\n  # comment\n\n# about t\nt: 1\n",
                &["--set", "s.shell=bash"],
                "s:\n  run: |\n    ğ\n\n    # content\n  shell: bash\n\n  # comment\n\n# about t\nt: 1\n",
            ),
            (
                "s:\n  run: >-\n    one\n      two\n    three\n # outside\nt: 1\n",
                &["--set", "s.x=1"],
                "s:\n  run: >-\n    one\n      two\n    three\n  x: 1\n # outside\nt: 1\n",
            ),
            ("a:\n  f: {x: 1} # c\n", &["--set", "a.y=2"], "a:\n  f: {x: 1} # c\n  \"y\": 2\n"),
            ("a: &x 1\nb: *x # c\n", &["--set", "c=2"], "a: &x 1\nb: *x # c\nc: 2\n"),
            // Deleting takes the lines from the key (or `-`) to the end of the value.
            (
                "# above\na: 1 # own\n# below\nb: 2\n",
                &["--delete", "a"],
                "# above\n# below\nb: 2\n",
            ),
            (
                "a: 1\n\n# about b\nb: # own\n  # inside\n  c:\n  - 1\n  - d: |\n      ş\n\n      x\n\n  # kept\n\n# about e\ne: 2\n",
                &["--delete", "b"],
                "a: 1\n\n# about b\n\n  # kept\n\n# about e\ne: 2\n",
            ),
            (
                "a:\n- x # own\n# between\n- y: 1\n  z: 2\n- w\nb: 1\n",
                &["--delete", "a[1]"],
                "a:\n- x # own\n# between\n- w\nb: 1\n",
            ),
            ("a:\n- x\n-\n- w\n", &["--delete", "a[-2]"], "a:\n- x\n- w\n"),
            (
                "# above\n-   # own\n\n  # inside\n  a: 1\n  b:\n# kept\n- b\n",
                &["--delete", "[0]"],
                "# above\n# kept\n- b\n",
            ),
            (
                "m:\n  - {os: ş} # own\n  # kept\n  - [x,\n    y] # own\n  - z\n",
                &["--delete", "m[1]"],
                "m:\n  - {os: ş} # own\n  # kept\n  - z\n",
            ),
            (
                "m:\n  - {os: ş} # own\n  # kept\n  - z\n",
                &["--delete", "m[0]"],
                "m:\n  # kept\n  - z\n",
            ),
            ("a: 1\nb:\n  - x", &["--delete", "b"], "a: 1"),
            ("a: 1\nb: 2\n...\n", &["--delete", "b"], "a: 1\n...\n"),
            ("a: 1\nb:\nc: 3\n", &["--delete", "b"], "a: 1\nc: 3\n"),
            ("a: [1,\n  2 # in\n  ] # own\nb: 1\n", &["--delete", "a"], "b: 1\n"),
            ("? x\n: 1\nc: 3\n", &["--delete", "c"], "? x\n: 1\n"),
            // An empty {} becomes a block, indented like the mappings next to it, like the
            // rest of the file, or like its sequences.
            (
                "nodeSelector: {}\nb: 1\n",
                &["--set", "nodeSelector.disk=ssd"],
                "nodeSelector:\n  disk: ssd\nb: 1\n",
            ),
            (
                "# above\nş: {  }   # beside 😀\n  # below\n\n# about b\nb: 1\n",
                &["--set", "ş.a=1", "--set", "ş.b=2"],
                "# above\nş:   # beside 😀\n  a: 1\n  b: 2\n  # below\n\n# about b\nb: 1\n",
            ),
            (
                "x:\n    y: 1\nz:\n  w:\n      v: 1\n  a: {}",
                &["--set", "z.a.b=1"],
                "x:\n    y: 1\nz:\n  w:\n      v: 1\n  a:\n      b: 1",
            ),
            (
                "x:\n   y: 1\nl:\n- a: {} # c\n  b: 1\n",
                &["--set", "l[0].a.k=v"],
                "x:\n   y: 1\nl:\n- a: # c\n     k: v\n  b: 1\n",
            ),
            (
                "l:\n    - 1\na: {}\n...\n",
                &["--set", "a.b={}", "--set", "a.b.c=[]"],
                "l:\n    - 1\na:\n    b:\n        c: []\n...\n",
            ),
            (
                "- {}\n- {} # c\n- - {}  \n",
                &["--set", "[0].a=1", "--set", "[1].a=1", "--set", "[2][0].a=1", "--set", "[0].b=2"],
                "- a: 1\n  b: 2\n- # c\n  a: 1\n- - a: 1  \n",
            ),
            (
                "{}\n# end\n",
                &["--set", "a={}", "--set", "a.b=no", "--set", "c=1"],
                "a:\n  b: \"no\"\nc: 1\n# end\n",
            ),
            // Values next to `<<`, and under such a value.
            (
                "x: &x {image: a, env: {A: 1}}\nw:\n  <<: *x # base\n  image: b # own\n  env:\n    A: 2\n  l:\n  - 1\n",
                &["--set", "w.image=c", "--set", "w.env.A=3", "--set", "w.l[0]=2"],
                "x: &x {image: a, env: {A: 1}}\nw:\n  <<: *x # base\n  image: c # own\n  env:\n    A: 3\n  l:\n  - 2\n",
            ),
            (
                "x: &x {a: 1}\nw: {a: 2, <<: [*x], b: 'y'}\n",
                &["--set", "w.a=3", "--set", "w.b=z"],
                "x: &x {a: 1}\nw: {a: 3, <<: [*x], b: 'z'}\n",
            ),
            // The next key moves up to the `- ` when the first key of an item is deleted.
            (
                "c:\n  # about a\n  - name: a\n    image: b # img\n    # in a\n    tty: true\n  - name: d\n",
                &["--delete", "c[0].name"],
                "c:\n  # about a\n  - image: b # img\n    # in a\n    tty: true\n  - name: d\n",
            ),
            (
                "- - env:\n      A: 1 \n      # in env\n      B: |\n        ş\n    \"run\" : |\n      x\n\n       y\n    z:\n",
                &["--delete", "[0][0].env"],
                "- - \"run\" : |\n      x\n\n       y\n    z:\n",
            ),
            (
                "-   a:\n    b: \"one #\n      two\"\n    c: {x: [1,\n      2]} # c",
                &["--delete", "[0].a"],
                "-   b: \"one #\n      two\"\n    c: {x: [1,\n      2]} # c",
            ),
            (
                "- a: 'x # y'\n  b: 1",
                &["--delete", "[0].a"],
                "- b: 1",
            ),
            // Equal text gets quotes when other readers take it for another type.
            (
                "country: no # c\nv: 1.2.3\nw: 'no'\nf: {a: 08:00, b: [2024-01-31]}\n",
                &[
                    "--set", "country=\"no\"", "--set", "v=\"1.2.3\"", "--set", "w=\"no\"", "--set",
                    "f={\"b\":[\"2024-01-31\"],\"a\":\"08:00\"}",
                ],
                "country: \"no\" # c\nv: 1.2.3\nw: 'no'\nf: {a: \"08:00\", b: [\"2024-01-31\"]}\n",
            ),
            (
                "on:\n  - y\n  - a\nl:\n- .inf\n- 1\n",
                &["--set", r#"on=["y","a"]"#, "--set", "l=[null,1]"],
                "on:\n  - \"y\"\n  - a\nl:\n- null\n- 1\n",
            ),
            // Several edits in order, with positions found again after each one.
            (
                "a:\n  b:\n    c: 1\nl: [x, y]\n",
                &[
                    "--set", "a.d=1", "--set", "a.b.e=2", "--set", "a.f=3", "--set", "a.b.c=4", "--set",
                    "l[-1]=z", "--set", "l[1]=w", "--set", "g=5", "--set", "a.f=6", "--set", "h=7",
                ],
                "a:\n  b:\n    c: 4\n    e: 2\n  d: 1\n  f: 6\nl: [x, w]\ng: 5\nh: 7\n",
            ),
            (
                "a:\n",
                &["--set", "b=1", "--set", "a=x", "--set", "c="],
                "a: x\nb: 1\nc: \"\"\n",
            ),
            (
                "l:\n  - a\n  - b # two\nk: 1\n",
                &[
                    "--set", "l[-1]=çok uzun bir değer", "--set", "k=2", "--set", "m=3", "--set",
                    "l[0]=ş", "--set", "m=son",
                ],
                "l:\n  - ş\n  - çok uzun bir değer # two\nk: 2\nm: son\n",
            ),
        ],
    );
}

#[test]
fn toml_edits_change_exactly_the_expected_bytes() {
    check_exact(
        "a.toml",
        &[
            // Values keep their quotes and the comments around them.
            (
                "# above\n\"adı\"  =  \"değer\"   # beside 😀\n# below\nb = 1\n",
                &["--set", "adı=ye\"ni"],
                "# above\n\"adı\"  =  \"ye\\\"ni\"   # beside 😀\n# below\nb = 1\n",
            ),
            (
                "a = 'x' # c\nb = 'x'\n",
                &["--set", r"a=C:\dir", "--set", "b=it's"],
                "a = 'C:\\dir' # c\nb = \"it's\"\n",
            ),
            (
                "a = \"\"\"\nold\n\"\"\" # c\nb = '''old''' # d\n",
                &["--set", r#"a="one\n\"two\" \\""#, "--set", r#"b="x\ny""#],
                "a = \"\"\"\none\n\"two\" \\\\\"\"\" # c\nb = '''x\ny''' # d\n",
            ),
            (
                "a = \"\"\"x\"\"\"\nb = '''x'''\n",
                &["--set", r#"a="\"\"\"q\"""#, "--set", r#"b="it's '''""#],
                "a = \"\"\"\\\"\\\"\\\"q\\\"\"\"\"\nb = \"it's '''\"\n",
            ),
            (
                "a = 'x'\n",
                &["--set", r#"a="t\tn\nb\u0001""#],
                "a = \"t\\tn\\nb\\u0001\"\n",
            ),
            ("a = 0xFF # hex\n", &["--set", "a=1.0"], "a = 1.0 # hex\n"),
            ("a = 1\n", &["--set", "a=true", "--set", "b=1e100"], "a = true\nb = 1e+100\n"),
            ("a = \"1\"\n", &["--set", "a=2", "--set", "b=2024-01-31"], "a = 2\nb = \"2024-01-31\"\n"),
            // Dates only change to other dates.
            (
                "d = 1979-05-27 # day\nt = 1979-05-27 07:32:00Z\n",
                &["--set", "d=2024-01-31", "--set", "t=2024-01-31 10:00:00+03:00"],
                "d = 2024-01-31 # day\nt = 2024-01-31T10:00:00+03:00\n",
            ),
            (
                "d = [1979-05-27, 1979-05-28]\n",
                &["--set", "d[-1]=07:32:00", "--set", r#"e={"$__toml_private_datetime":"1979-05-27"}"#],
                "d = [1979-05-27, 07:32:00]\ne = 1979-05-27\n",
            ),
            // Objects are inline tables on one line, keys in the given order.
            (
                "a = 1\n",
                &["--set", r#"b={"z":[1,{"y w":"ş"}],"a":{}}"#],
                "a = 1\nb = { z = [1, { \"y w\" = \"ş\" }], a = {} }\n",
            ),
            (
                "a = [ 1, 2 ] # c\nb = { x = 1 }\n",
                &["--set", "a=[]", "--set", "b=3"],
                "a = [] # c\nb = 3\n",
            ),
            // Inline tables.
            (
                "a = { x = 1, y.z = 'q' } # c\nb = {}\nc = { }\n",
                &[
                    "--set", "a.x=2", "--set", "a.y.w=3", "--set", "a.v=4", "--set", "b.k=1",
                    "--set", "c.k=1",
                ],
                "a = { x = 2, y.z = 'q', y.w = 3, v = 4 } # c\nb = { k = 1 }\nc = { k = 1 }\n",
            ),
            ("a = { x = 1, y = 2, z = 3 }\n", &["--delete", "a.x"], "a = { y = 2, z = 3 }\n"),
            ("a = { x = 1, y = 2, z = 3 }\n", &["--delete", "a.y"], "a = { x = 1, z = 3 }\n"),
            ("a = { x = 1, y = 2 , z = 3 }\n", &["--delete", "a.z"], "a = { x = 1, y = 2 }\n"),
            ("a = { x = 1 }\n", &["--delete", "a.x"], "a = {}\n"),
            // Dotted keys.
            (
                "a.b.x = 1 # x\nm = 1\n  a . b . y = 2 # y\n# end\n",
                &["--set", "a.b.x=3", "--set", "a.b.z=4", "--set", "a.c=5"],
                "a.b.x = 3 # x\nm = 1\n  a . b . y = 2 # y\n  a.b.z = 4\n  a.c = 5\n# end\n",
            ),
            (
                "a.b.x = 1\nm = 1\na.b.y = [ # y\n  2 ]\na.c = 1\n",
                &["--delete", "a.b"],
                "m = 1\na.c = 1\n",
            ),
            // New keys go right after the last value, before any comment below it.
            (
                "# about t\n[t] # own\n  x = 1 # c\n# below\n\n# about u\n[u]\n# inside u\n[u.v]\ny = 1",
                &["--set", "t.z=2", "--set", "u.w=3", "--set", "u.v.s=4"],
                "# about t\n[t] # own\n  x = 1 # c\n  z = 2\n# below\n\n# about u\n[u]\nw = 3\n# inside u\n[u.v]\ny = 1\ns = 4",
            ),
            (
                "\n# about t\n# more\n[t]\nx = 1\n",
                &["--set", "a=1", "--set", "b=2"],
                "\na = 1\nb = 2\n\n# about t\n# more\n[t]\nx = 1\n",
            ),
            ("", &["--set", "a=1", "--set", "b=2"], "a = 1\nb = 2\n"),
            (
                "[[p]]\nn = 1\n[[p.q]]\nz = 1\n[[p]] # two\n",
                &["--set", "p[0].m=2", "--set", "p[-1].n=3", "--set", "p[0].q[0].z=4"],
                "[[p]]\nn = 1\nm = 2\n[[p.q]]\nz = 4\n[[p]] # two\nn = 3\n",
            ),
            (
                "[fruit]\napple.color = 1\n[fruit.apple.taste]\nsweet = true\n",
                &["--set", "fruit.apple.size=2", "--set", "fruit.apple.taste.sour=false"],
                "[fruit]\napple.color = 1\napple.size = 2\n[fruit.apple.taste]\nsweet = true\nsour = false\n",
            ),
            // A table without a header of its own gets its new key in a section at the end.
            (
                "[tool.ruff]\nx = 1\n# y = 2\n",
                &["--set", r#"tool.black={"line-length":88,"t":{"k.x":["ş"]}}"#],
                "[tool.ruff]\nx = 1\n# y = 2\n\n[tool.black]\nline-length = 88\nt = { \"k.x\" = [\"ş\"] }\n",
            ),
            (
                "[profile.release]\nlto = true\n\n",
                &["--set", "profile.dev={}", "--set", "profile.dev.debug=0", "--set", "profile.x y={}"],
                "[profile.release]\nlto = true\n\n[profile.dev]\ndebug = 0\n\n[profile.\"x y\"]\n",
            ),
            (
                "[a.b.c]\nx = 1 # c",
                &["--set", "a.k=1", "--set", "a.l=2", "--set", "a.b.d=[]", "--set", "a.m={}"],
                "[a.b.c]\nx = 1 # c\n\n[a]\nk = 1\nl = 2\nm = {}\n\n[a.b]\nd = []",
            ),
            (
                "[[a.b]]\nx = 1\n[[a.b]]\n[a.b.c]\n",
                &["--set", r#"a.d={"$__toml_private_datetime":"1979-05-27"}"#],
                "[[a.b]]\nx = 1\n[[a.b]]\n[a.b.c]\n\n[a]\nd = 1979-05-27\n",
            ),
            // Deleting a key takes its lines and the comment on them.
            (
                "# above\na = 1 # own\n# below\nb = [ # own\n  1, # inside\n] # own\nc = 2",
                &["--delete", "b"],
                "# above\na = 1 # own\n# below\nc = 2",
            ),
            ("a = 1\n[t]\nx = 1", &["--delete", "t.x"], "a = 1\n[t]"),
            // Deleting a table takes its sections, each up to its last value.
            (
                "[a]\nx = 1\n\n# about t\n[t] # own\n# inside\ny = 1 # own\n\n# about sub\n[t.sub]\nz = 1\n\n# about b\n[b]\nw = 1\n[t.other]\n",
                &["--delete", "t"],
                "[a]\nx = 1\n\n# about t\n\n# about sub\n\n# about b\n[b]\nw = 1\n",
            ),
            (
                "[[p]]\nn = 1\n[p.q]\nz = 1\n\n# two\n[[p]]\nn = 2\n[p.q]\nz = 2\n",
                &["--delete", "p[0]"],
                "\n# two\n[[p]]\nn = 2\n[p.q]\nz = 2\n",
            ),
            ("a = 1\n[[p]]\nn = 1\n[[p]]\nn = 2", &["--delete", "p"], "a = 1"),
            // Array elements.
            (
                "a = [ # open\n  # about one\n  \"#1\", # own\n  # about two\n  2 , # two\n  3 # last\n]\n",
                &["--delete", "a[0]"],
                "a = [ # open\n  # about one\n  # about two\n  2 , # two\n  3 # last\n]\n",
            ),
            (
                "a = [\n  1, # one\n  { x = 1 } # last\n  # end\n]\n",
                &["--delete", "a[-1]"],
                "a = [\n  1, # one\n  # end\n]\n",
            ),
            ("a = [1, 2, 3]\n", &["--delete", "a[0]"], "a = [2, 3]\n"),
            ("a = [ 1, [2, 3], 4, ] # c\n", &["--delete", "a[1][1]"], "a = [ 1, [2], 4, ] # c\n"),
            ("a = [ 1, 2, ] # c\n", &["--delete", "a[-1]"], "a = [ 1, ] # c\n"),
            ("a = [ 1, ] # c\n", &["--delete", "a[0]"], "a = [] # c\n"),
            ("a = [1,\n  2,\n  3]\n", &["--delete", "a[0]"], "a = [\n  2,\n  3]\n"),
            ("a = [1,\n  2,\n  3]\n", &["--delete", "a[2]"], "a = [1,\n  2]\n"),
            (
                "a = [\n  \"ş\", # ğ\n  'y' # iki\n]\n",
                &["--set", "a[0]=uzun değer", "--set", "a[1]=z"],
                "a = [\n  \"uzun değer\", # ğ\n  'z' # iki\n]\n",
            ),
        ],
    );
}

/// `(file, text, arguments, reason)` of writes that must be refused.
const REFUSED: &[(&str, &str, &[&str], &str)] = &[
    ("a.yaml", "a: 1\n---\nb: 2\n", &["--set", "a=2"], "it holds several YAML documents"),
    ("a.yaml", "a: 1\n---\n", &["--delete", "a"], "it holds several YAML documents"),
    ("a.yaml", "a: &x 1\nb: *x\n", &["--set", "a=2"], "a has an anchor"),
    ("a.yaml", "a: &x 1\nb: *x\n", &["--set", "b=2"], "b is an alias"),
    ("a.yaml", "a: &x\n  k: 1\n  l: 2\nb: 1\n", &["--set", "a.k=2"], "a has an anchor"),
    ("a.yaml", "a: !!str 1\n", &["--set", "a=2"], "a has a tag"),
    ("a.yaml", "a: !!map\n  k: 1\n", &["--set", "a.j=2"], "a has a tag"),
    // Only values that are written next to `<<` can change there.
    ("a.yaml", "a: &x {k: {m: 1}}\nb:\n  <<: *x\n  k: {}\n", &["--set", "b.k.j=3"], "b holds a merge key (<<)"),
    ("a.yaml", "a: &x {k: 1}\nb:\n  <<: *x\n  k: 2\n", &["--delete", "b.k"], "b holds a merge key (<<)"),
    ("a.yaml", "a: &x {k: 1}\nb:\n  <<: *x\n  c: 2\n", &["--set", "b.k=3"], "b holds a merge key (<<)"),
    ("a.yaml", "a: &x {k: 1}\nb:\n  <<: *x\n  c: 2\n", &["--set", "b.<<={}"], "b holds a merge key (<<)"),
    ("a.yaml", "a: &x {k: 1}\nb:\n  <<: *x\n  c: 2\n", &["--set", "b.<<.k=3"], "b holds a merge key (<<)"),
    ("a.yaml", "b:\n  <<: {k: 1}\n  c: 2\n", &["--set", "b.<<.k=3"], "b holds a merge key (<<)"),
    ("a.yaml", "a: &x {k: 1}\nb: &y\n  <<: *x\n  k: 2\n", &["--set", "b.k=3"], "b has an anchor"),
    ("a.yaml", "a: &x {k: 1}\nb:\n  <<: *x\n  k: &y 2\n", &["--set", "b.k=3"], "b.k has an anchor"),
    ("a.yaml", "a: &x {k: 1}\nb:\n  <<: *x\n  k: *x\n", &["--set", "b.k=3"], "b.k is an alias"),
    ("a.yaml", "a: &x {k: 1}\nb:\n  <<: *x\n  k: !!str 2\n", &["--set", "b.k=3"], "b.k has a tag"),
    (
        "a.yaml",
        "a: &x {k: 1}\nb:\n  - <<: *x\n    k: 2\n    l: 3\n",
        &["--delete", "b[0].k"],
        "b[0] holds a merge key (<<)",
    ),
    // Equal text that needs quotes, where nothing can be changed.
    (
        "a.yaml",
        "a: &x no\nb: *x\n",
        &["--set", "a=\"no\""],
        "a is text without quotes, which some YAML readers take for another type, and quotes cannot be added safely: a has an anchor",
    ),
    (
        "a.yaml",
        "a: &x no\nb: *x\n",
        &["--set", "b=\"no\""],
        "b is text without quotes, which some YAML readers take for another type, and quotes cannot be added safely: b is an alias",
    ),
    (
        "a.yaml",
        "a: &x {k: [no]}\nb: *x\n",
        &["--set", "b.k[0]=\"no\""],
        "b.k[0] is text without quotes, which some YAML readers take for another type, and quotes cannot be added safely: b is an alias",
    ),
    (
        "a.yaml",
        "a: &x {k: [no]}\nb: *x\n",
        &["--set", r#"b={"k":["no"]}"#],
        "b.k[0] is text without quotes, which some YAML readers take for another type, and quotes cannot be added safely: b is an alias",
    ),
    (
        "a.yaml",
        "b:\n  <<: {k: no}\n  c: 2\n",
        &["--set", "b.<<.k=\"no\""],
        "b.<<.k is text without quotes, which some YAML readers take for another type, and quotes cannot be added safely: b holds a merge key (<<)",
    ),
    (
        "a.yaml",
        "a: &x .inf\n",
        &["--set", "a=null"],
        "a is .inf or .nan, which some YAML readers take for a number, and it cannot be changed to null safely: a has an anchor",
    ),
    (
        "a.yaml",
        "a: no\r\nb: 2\n",
        &["--set", "a=\"no\""],
        "it mixes CRLF and LF line endings, so other lines would change",
    ),
    ("a.yaml", "a: &x {k: 1}\nb:\n  <<: *x\n", &["--set", "b.j=3"], "b holds a merge key (<<)"),
    (
        "a.yaml",
        "a:\n  k: &x 1\nb: *x\n",
        &["--delete", "a"],
        "a holds an anchor that an alias elsewhere uses",
    ),
    (
        "a.yaml",
        "a:\n  k: &x 1\n  l: *x\nb: 1\n",
        &["--delete", "a"],
        "a is or holds an anchor, alias, tag or merge key (<<)",
    ),
    (
        "a.yaml",
        "a: &x 1\nb:\n  - !!int \"1\"\n",
        &["--delete", "b"],
        "b is or holds an anchor, alias, tag or merge key (<<)",
    ),
    ("a.yaml", "a: |\n  x\nb: 1\n", &["--set", "a=2"], "a is a block scalar (| or >)"),
    ("a.yaml", "a: >-\n  x\n", &["--set", "a=2"], "a is a block scalar (| or >)"),
    ("a.yaml", "a: |2\n   x\nb: 1\n", &["--delete", "a"], "the end of the block scalar at line 1 is unclear"),
    (
        "a.yaml",
        "a:\n  b: |+\n    x\n\nc: 1\n",
        &["--set", "a.d=2"],
        "a ends with a block scalar that keeps its final line breaks (+)",
    ),
    (
        "a.yaml",
        "a: 1\n",
        &["--set", "a=[1]"],
        "the new value for a is not empty; only text, numbers, true, false, null, {} and [] can be written",
    ),
    (
        "a.yaml",
        "a: 1\n",
        &["--set", "b={\"c\":1}"],
        "the new value for b is not empty; only text, numbers, true, false, null, {} and [] can be written",
    ),
    ("a.yaml", "a:\n  b: 1\n", &["--set", "a=2"], "a is a mapping that is not empty"),
    ("a.yaml", "a: [1]\n", &["--set", "a=[]"], "a is a sequence that is not empty"),
    ("a.yaml", "a: [ # c\n  ]\n", &["--set", "a=1"], "a holds a comment"),
    (
        "a.yaml",
        "a: {b: 1}\n",
        &["--set", "a.c=2"],
        "a is a flow collection ({} or []), which can only have values replaced",
    ),
    // A {} that cannot become a block where it is.
    (
        "a.yaml",
        "f: [{}]\n",
        &["--set", "f[0].a=1"],
        "f[0] is a flow collection ({} or []), which can only have values replaced",
    ),
    (
        "a.yaml",
        "f: {a: {}}\n",
        &["--set", "f.a.b=1"],
        "f.a is a flow collection ({} or []), which can only have values replaced",
    ),
    (
        "a.yaml",
        "f: [a: {}]\n",
        &["--set", "f[0].a.b=1"],
        "f[0].a is a flow collection ({} or []), which can only have values replaced",
    ),
    ("a.yaml", "a: &x {}\n", &["--set", "a.c=2"], "a has an anchor"),
    ("a.yaml", "a: !!map {}\n", &["--set", "a.c=2"], "a has a tag"),
    ("a.yaml", "a: &x {}\nb: *x\n", &["--set", "b.c=2"], "b is an alias"),
    ("a.yaml", "a: { # c\n  }\n", &["--set", "a.c=2"], "a is not written as {} on one line"),
    ("a.yaml", "a: {\n  }\n", &["--set", "a.c=2"], "a is not written as {} on one line"),
    ("a.yaml", "a:\n  # c\n  {}\n", &["--set", "a.c=2"], "the layout at line 3 is unclear"),
    ("a.yaml", "a:\n  {} # c\n", &["--set", "a.c=2"], "the layout at line 2 is unclear"),
    ("a.yaml", "-\n  {}\n", &["--set", "[0].c=2"], "the layout at line 2 is unclear"),
    ("a.yaml", "{} # c\n", &["--set", "c=2"], "the layout at line 1 is unclear"),
    ("a.yaml", "--- {}\n", &["--set", "c=2"], "the layout at line 1 is unclear"),
    (
        "a.yaml",
        "? a\n: {}\n",
        &["--set", "a.c=2"],
        "the layout at line 1 is unclear",
    ),
    (
        "a.yaml",
        "a: {}\n",
        &["--set", "a.c=[1]"],
        "the new value for a.c is not empty; only text, numbers, true, false, null, {} and [] can be written",
    ),
    (
        "a.yaml",
        "a: [1, 2]\n",
        &["--delete", "a[0]"],
        "a is a flow collection ({} or []), which can only have values replaced",
    ),
    (
        "a.yaml",
        "a: [b: 1, c]\n",
        &["--set", "a[0].d=2"],
        "a[0] is a flow collection ({} or []), which can only have values replaced",
    ),
    ("a.yaml", "a: 1\nb: 2\na: 3\n", &["--set", "b=4"], "duplicate key \"a\" at line 3"),
    ("a.yaml", "b: 1\nc:\n  1: x\n  '1': y\n", &["--set", "b=4"], "duplicate key \"1\" at line 4"),
    ("a.yaml", "a: 1\n  \t# c\nb: 1\n", &["--set", "b=2"], "line 2 is indented with a tab"),
    ("a.yaml", "80: a\nb: 1\n", &["--set", "80=c"], "the key \"80\" in the root is not a string"),
    ("a.yaml", "a:\n  80: b\n", &["--set", "a.80=c"], "the key \"80\" in a is not a string"),
    (
        "a.yaml",
        "&k a: 1\nb: 2\n",
        &["--set", "b=3"],
        "the root has a key that is not plain or quoted text",
    ),
    (
        "a.yaml",
        "? |\n  a\n: 1\nb: 2\n",
        &["--set", "b=3"],
        "the root has a key that is not plain or quoted text",
    ),
    ("a.yaml", "a:\n  b: 1\nc: 1\n", &["--delete", "a.b"], "a would be left empty, which YAML reads as null"),
    ("a.yaml", "- 1\n", &["--delete", "[0]"], "the root would be left empty, which YAML reads as null"),
    (
        "a.yaml",
        "- - a\n  - b\n",
        &["--delete", "[0][0]"],
        "[0][0] does not start its line, so whole lines cannot be deleted",
    ),
    // The first key of an item, where something could be about the whole item.
    (
        "a.yaml",
        "- a: 1 # c\n  b: 2\n",
        &["--delete", "[0].a"],
        "a comment next to [0].a could belong to the whole item",
    ),
    (
        "a.yaml",
        "- a: # c\n    x: 1\n  b: 2\n",
        &["--delete", "[0].a"],
        "a comment next to [0].a could belong to the whole item",
    ),
    (
        "a.yaml",
        "- a: | # c\n    x\n  b: 2\n",
        &["--delete", "[0].a"],
        "a comment next to [0].a could belong to the whole item",
    ),
    (
        "a.yaml",
        "- a: [1,\n    2] # c\n  b: 2\n",
        &["--delete", "[0].a"],
        "a comment next to [0].a could belong to the whole item",
    ),
    (
        "a.yaml",
        "- a: 1\n  # c\n  b: 2\n",
        &["--delete", "[0].a"],
        "the key after [0].a is not in the same column on the next line",
    ),
    (
        "a.yaml",
        "- a:\n    x: 1\n    # c\n  b: 2\n",
        &["--delete", "[0].a"],
        "the key after [0].a is not in the same column on the next line",
    ),
    (
        "a.yaml",
        "- a: 1\n\n  b: 2\n",
        &["--delete", "[0].a"],
        "the key after [0].a is not in the same column on the next line",
    ),
    (
        "a.yaml",
        "- a: |\n    x\n\n  b: 2\n",
        &["--delete", "[0].a"],
        "the key after [0].a is not in the same column on the next line",
    ),
    (
        "a.yaml",
        "- a: 1\n  ? b\n  : 2\n",
        &["--delete", "[0].a"],
        "the key after [0].a is not in the same column on the next line",
    ),
    (
        "a.yaml",
        "- a: 1\n  &k b: 2\n",
        &["--delete", "[0].a"],
        "[0] has a key that is not plain or quoted text",
    ),
    ("a.yaml", "- a: 1\n", &["--delete", "[0].a"], "[0] would be left empty, which YAML reads as null"),
    (
        "a.yaml",
        "f: {\"a\":}\n",
        &["--set", "f.a=1"],
        "f.a is empty, with no blank where its value would go",
    ),
    (
        "a.yaml",
        "f: {a, b: 1}\n",
        &["--set", "f.a=1"],
        "the key at line 1 is not followed by a : on its line",
    ),
    // A comment left behind must not become text of the block scalar above it.
    (
        "a.yaml",
        "a: |\n  x\nb: 1\n  # c\nd: 1\n",
        &["--delete", "b"],
        "the result would not read back as the new value",
    ),
    ("a.yaml", "a: |\n  x", &["--set", "b=1"], "the result would not read back as the new value"),
    (
        "a.yaml",
        "a: 1\r\nb: 2\nc: 3\r\n",
        &["--set", "a=2"],
        "it mixes CRLF and LF line endings, so other lines would change",
    ),
    (
        "a.yaml",
        "a: 1\rb: 2\r",
        &["--set", "a=2"],
        "it has a bare CR, which not every reader takes as a line break",
    ),
    (
        "a.yaml",
        "a: 1\r\n# c\r\r\nb: 2\r\n",
        &["--set", "a=2"],
        "it has a bare CR, which not every reader takes as a line break",
    ),
    ("a.toml", "a = 1\n", &["--set", "a=null"], "a: TOML has no null"),
    ("a.toml", "a = 1\n", &["--set", "b=[1,{\"c\":null}]"], "b: TOML has no null"),
    (
        "a.toml",
        "a = 1\n",
        &["--set", "a=9223372036854775808"],
        "a: 9223372036854775808 is too large for a TOML integer",
    ),
    (
        "a.toml",
        "d = 1979-05-27\n",
        &["--set", "d=soon"],
        "d is a date or time; only another one can replace it, such as 2024-01-31 or 2024-01-31T10:00:00Z",
    ),
    (
        "a.toml",
        "d = 1979-05-27\n",
        &["--set", "d=5"],
        "d is a date or time; only another one can replace it, such as 2024-01-31 or 2024-01-31T10:00:00Z",
    ),
    ("a.toml", "d = 1979-05-27\n", &["--set", "d.x=5"], "d is a date or time"),
    (
        "a.toml",
        "d = [1979-05-27]\n",
        &["--set", "d=[\"1979-05-27\"]"],
        "d holds a date or time; replace its values one at a time",
    ),
    (
        "a.toml",
        "a = 1\n",
        &["--set", r#"b={"$__toml_private_datetime":"x","y":1}"#],
        "b: $__toml_private_datetime can only be the one key of a date or time",
    ),
    ("a.toml", "[t]\nx = 1\n", &["--set", "t=1"], "t is a table; set or delete its keys one at a time"),
    ("a.toml", "t.x = 1\n", &["--set", "t={}"], "t is a table; set or delete its keys one at a time"),
    ("a.toml", "p = { t.x = 1 }\n", &["--set", "p.t=1"], "p.t is a table; set or delete its keys one at a time"),
    ("a.toml", "[[t]]\nx = 1\n", &["--set", "t[0]=1"], "t[0] is a table; set or delete its keys one at a time"),
    ("a.toml", "[[t]]\nx = 1\n", &["--set", "t=[]"], "t is a table; set or delete its keys one at a time"),
    ("a.toml", "a = [1, # one\n  2]\n", &["--set", "a=[]"], "a holds a comment"),
    ("a.toml", "a = { b = [[\n# c\n]] }\n", &["--set", "a=1"], "a holds a comment"),
    (
        "a.toml",
        "a = [1, # one\n  2]\n",
        &["--delete", "a[0]"],
        "a comment next to a[0] could belong to another value",
    ),
    (
        "a.toml",
        "a = [1, # one\n  2]\n",
        &["--delete", "a[1]"],
        "a comment next to a[1] could belong to another value",
    ),
    (
        "a.toml",
        "[[p]]\n[p.q.r]\nx = 1\n[[p]]\n",
        &["--set", "p[0].q.s=1"],
        "p[0].q has no [header] of its own, and is inside [[tables]] or dotted keys",
    ),
    (
        "a.toml",
        "[[p]]\n[p.q.r]\nx = 1\n",
        &["--set", "p[-1].q.s={}"],
        "p[-1].q has no [header] of its own, and is inside [[tables]] or dotted keys",
    ),
    (
        "a.toml",
        "[f]\na.x = 1\n[f.a.t.u]\ny = 1\n",
        &["--set", "f.a.t.v=1"],
        "f.a.t has no [header] of its own, and is inside [[tables]] or dotted keys",
    ),
    ("a.toml", "[a.b]\nx = 1\n", &["--set", "a.c=null"], "a.c: TOML has no null"),
    (
        "a.toml",
        "[a.b]\r\nx = 1\n",
        &["--set", "a.c=1"],
        "it mixes CRLF and LF line endings, so other lines would change",
    ),
    ("a.toml", "[a.b]\nx = 1\n", &["--delete", "a.b"], "a would disappear with its last key"),
    ("a.toml", "a.b = 1\nc = 1\n", &["--delete", "a.b"], "a would disappear with its last key"),
    ("a.toml", "[[a]]\nx = 1\n", &["--delete", "a[0]"], "a would disappear with its last [[table]]"),
    (
        "a.toml",
        "a = { b.c = 1, d = 2 }\n",
        &["--delete", "a.d"],
        "a is part of an inline table with dotted keys",
    ),
    (
        "a.toml",
        "[a]\nx = 1\n# y = 2\n\n[b]\n",
        &["--delete", "a"],
        "the comment right below a could belong to it or to what follows",
    ),
    (
        "a.toml",
        "a = 1\r\nb = 2\n",
        &["--set", "a=2"],
        "it mixes CRLF and LF line endings, so other lines would change",
    ),
];

#[test]
fn refused_edits_name_the_reason_and_leave_the_file_alone() {
    in_parallel(REFUSED.to_vec(), |(file, text, args, reason)| {
        let s = Sandbox::new();
        s.write(file, text);
        let error = s.refuses(&[file], &[&[file], args].concat());
        assert_eq!(
            error.trim_end(),
            format!("cannot edit {file} safely: {reason}; nothing written"),
            "{text:?} {args:?}"
        );
    });
}

#[test]
fn files_the_event_parser_rejects_are_refused() {
    // serde_yaml reads these; saphyr-parser does not.
    for text in ["c: [\n  'x'\n]\na: 2\n", "c: \"x\n\ty\"\na: 2\n"] {
        let s = Sandbox::new();
        s.write("a.yaml", text);
        assert_eq!(s.ok(&["a.yaml", "a"]), "2\n");
        let error = s.refuses(&["a.yaml"], &["a.yaml", "--set", "a=1"]);
        let start = "cannot edit a.yaml safely: the YAML event parser rejects it: ";
        assert!(
            error.starts_with(start) && error.trim_end().ends_with("; nothing written"),
            "{error}"
        );
    }
}

#[test]
fn path_errors_are_the_same_as_for_json() {
    let s = Sandbox::new();
    let value = r#"{"a":{"b":1},"l":[1,2],"s.t":"x"}"#;
    s.write("a.json", value);
    s.write("a.yaml", "a:\n  b: 1\nl:\n  - 1\n  - 2\ns.t: x\n");
    s.write("a.toml", "\"s.t\" = \"x\"\nl = [1, 2]\n[a]\nb = 1\n");
    for args in [
        ["--set", "a.b.c=1"],
        ["--set", "l[2]=1"],
        ["--set", "l[-3]=1"],
        ["--set", "l.x=1"],
        ["--set", "l[]=1"],
        ["--delete", "a.x"],
        ["--delete", "l[7]"],
        ["--delete", "."],
    ] {
        let expected = s.refuses(&["a.json"], &[&["a.json"], &args[..]].concat());
        for file in ["a.yaml", "a.toml"] {
            let error = s.refuses(&[file], &[&[file], &args[..]].concat());
            // The TOML reader sorts keys, so only the sentence is compared.
            let sentence = |text: &str| text.split("; keys: ").next().unwrap().to_owned();
            assert_eq!(sentence(&error), sentence(&expected), "{file} {args:?}");
        }
    }
    // A literal root key wins over the path, and the output text is the same.
    for file in ["a.json", "a.yaml", "a.toml"] {
        let output = s.ok(&[file, "--set", "s.t=y", "--set", r#"{"n o":1}"#]);
        assert_eq!(
            output,
            format!("updated {file}: 1 added, 1 replaced\n  [\"s.t\"]: \"x\" -> \"y\"\n  n o: 1 (new)\n")
        );
        assert_eq!(s.ok(&[file, "s.t"]), "\"y\"\n");
        assert_eq!(s.ok(&[file, "n o"]), "1\n");
        let output = s.ok(&[file, "--delete", "s.t"]);
        assert_eq!(
            output,
            format!("updated {file}: 1 deleted\n  [\"s.t\"]: \"y\" (deleted)\n")
        );
    }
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
fn hints_work_or_are_not_shown() {
    // Several missing parents in one call.
    for (file, data) in [("a.toml", "x = 1\n"), ("a.yaml", "x: 1\n")] {
        let s = Sandbox::new();
        s.write(file, data);
        let sets = ["--set", "a.b.c=1", "--set", "d.e=2", "--set", "a.f=3"];
        let error = s.refuses(&[file], &[&[file], &sets[..]].concat());
        let fix = hint(&error);
        assert_eq!(fix.len(), 6, "{error}");
        let fix: Vec<&str> = fix.iter().map(String::as_str).collect();
        s.ok(&[&[file], &fix[..]].concat());
        s.ok(&[&[file], &sets[..]].concat());
        for (path, value) in [("a.b.c", "1\n"), ("d.e", "2\n"), ("a.f", "3\n")] {
            assert_eq!(s.ok(&[file, path]), value, "{file}");
        }
    }
    for (file, data, set, read) in [
        ("a.toml", "", "a.b=1", Some("a.b")),
        ("a.toml", "", "a.b.c=1", Some("a.b.c")),
        ("a.toml", "", "q[0].x=1", Some("q[0].x")),
        ("a.toml", "[t]\nx = 1\n", "t.y.z=1", Some("t.y.z")),
        ("a.toml", "t.x = 1\n", "t.y.z=1", Some("t.y.z")),
        ("a.toml", "[t.u]\nx = 1\n", "t.y.z=1", Some("t.y.z")),
        ("a.toml", "[t.u]\nx = 1\n", "t.y.z.w=1", Some("t.y.z.w")),
        // It would need null, or a [header] that is refused.
        ("a.toml", "", "q[0]=1", None),
        ("a.toml", "[[t]]\n[t.u.v]\n", "t[0].u.y.z=1", None),
        ("a.yaml", "x: 1\n", "a.b=1", Some("a.b")),
        ("a.yaml", "x: 1\n", "a.b c.-d.e=1", Some("a.b c.-d.e")),
        // It would need an array that is not empty, or a change that is refused.
        ("a.yaml", "x: 1\n", "a[0]=1", None),
        ("a.yaml", "x: &x {}\n", "x.a.b=1", None),
        ("a.yaml", "x: {y: 1}\n", "x.a.b=1", None),
        ("a.yaml", "x: 1\r\ny: 2\n", "a.b=1", None),
    ] {
        let s = Sandbox::new();
        s.write(file, data);
        let error = s.refuses(&[file], &[file, "--set", set]);
        assert!(error.contains("parent path not found"), "{error}");
        let shown = error.contains("; create it first with ");
        assert_eq!(shown, read.is_some(), "{data:?} {set}: {error}");
        if let Some(read) = read {
            let fix = hint(&error);
            let fix: Vec<&str> = fix.iter().map(String::as_str).collect();
            s.ok(&[&[file], &fix[..]].concat());
            s.ok(&[file, "--set", set]);
            assert_eq!(s.ok(&[file, read]), "1\n", "{data:?} {set}");
        }
    }
}

#[test]
fn setting_the_same_value_leaves_the_file_byte_identical() {
    for (file, text, args) in [
        (
            "a.yaml",
            "a: 'x'\nb: 0x10 # c\n",
            &["--set", "a=x", "--set", "b=16"][..],
        ),
        (
            "a.yaml",
            "a: &x {k: [1]}\nb: *x\n",
            &["--set", r#"b={"k":[1]}"#],
        ),
        (
            "a.yaml",
            "a: ~\nb: |\n  x\n",
            &["--set", "a=null", "--set", r#"b="x\n""#],
        ),
        ("a.yaml", "a: 1\r\nb: 2\n", &["--set", "a=1"]),
        // Text that is safe as it is, also next to what cannot be edited.
        (
            "a.yaml",
            "a: 'no'\r\nb: 1.2.3\nc: !!str no\nd: &x \"on\"\ne: *x\nf: |-\n  no\n",
            &[
                "--set", "a=\"no\"", "--set", "b=1.2.3", "--set", "c=\"no\"", "--set", "d=\"on\"",
                "--set", "e=\"on\"", "--set", "f=\"no\"",
            ],
        ),
        (
            "a.yaml",
            "on:\n  push: [main]\n",
            &["--set", r#"on={"push":["main"]}"#],
        ),
        (
            "a.toml",
            "a = 0xFF\r\nd = 1979-05-27 07:32:00Z\n",
            &["--set", "a=255", "--set", "d=1979-05-27T07:32:00Z"],
        ),
        (
            "a.toml",
            "t = { b = 1, a = [1979-05-27] } # c\n",
            &[
                "--set",
                r#"t={"a":[{"$__toml_private_datetime":"1979-05-27"}],"b":1}"#,
            ],
        ),
        ("a.toml", "[t]\nx = 1\n", &["--set", r#"t={"x":1}"#]),
    ] {
        let s = Sandbox::new();
        s.write(file, text);
        let path = s.path().join(file);
        let modified = || fs::metadata(&path).unwrap().modified().unwrap();
        let before = modified();
        std::thread::sleep(Duration::from_millis(20));
        let output = s.ok(&[&[file], args].concat());
        assert!(output.contains(" replaced"), "{output}");
        assert_eq!(s.text(file), text, "{args:?}");
        assert_eq!(modified(), before, "{args:?}");
    }
    // Number types count: 1 is not 1.0.
    let s = Sandbox::new();
    s.write("a.yaml", "a: 1 # c\n");
    s.write("a.toml", "a = 1 # c\n");
    s.ok(&["a.yaml", "--set", "a=1.0"]);
    s.ok(&["a.toml", "--set", "a=1.0"]);
    assert_eq!(s.text("a.yaml"), "a: 1.0 # c\n");
    assert_eq!(s.text("a.toml"), "a = 1.0 # c\n");
}

#[test]
fn set_each_mixes_formats_and_writes_all_or_nothing() {
    let s = Sandbox::new();
    let files = ["a.json", "b.yaml", "c.toml", "d.jsonc", "e.yml"];
    let texts = [
        "{\n  \"k.x\": \"old\"\n}\n",
        "# c\r\nk.x: old # d\r\n",
        "\"k.x\" = 'old' # c\n[t]\n",
        "{\n\t\"k.x\": \"old\"\n}",
        "same: 1 # untouched\n",
    ];
    for (file, text) in files.iter().zip(texts) {
        s.write(file, text);
    }
    let plan = json!({
        "a.json": {"k.x": "yeni", "m": 1},
        "b.yaml": {"k.x": "yeni", "m": 1},
        "c.toml": {"k.x": "yeni", "m": 1},
        "d.jsonc": {"k.x": "yeni"},
        "e.yml": {"same": 1},
    });
    // One refused file stops them all: files come before and after it in the plan.
    for (refused, entry, why) in [
        (
            "b.yaml",
            json!({"k.x": ["no"]}),
            "the new value for [\"k.x\"] is not empty",
        ),
        ("c.toml", json!({"m": null}), "m: TOML has no null"),
        (
            "e.yml",
            json!({"same": {"a": 1}}),
            "the new value for same is not empty",
        ),
    ] {
        let mut bad = plan.clone();
        bad[refused] = entry;
        let error = s.refuses(&files, &[".", "--set-each", &bad.to_string()]);
        assert!(
            error.starts_with(&format!("cannot edit {refused} safely: {why}")),
            "{error}"
        );
        assert!(error.trim_end().ends_with("; nothing written"), "{error}");
    }
    let output = s.ok(&[".", "--set-each", &plan.to_string()]);
    assert_eq!(output, "updated 5 files: 3 added, 5 replaced\n");
    let expected = [
        "{\n  \"k.x\": \"yeni\",\n  \"m\": 1\n}\n",
        "# c\r\nk.x: yeni # d\r\nm: 1\r\n",
        "\"k.x\" = 'yeni' # c\nm = 1\n[t]\n",
        "{\n\t\"k.x\": \"yeni\"\n}",
        "same: 1 # untouched\n",
    ];
    for (file, text) in files.iter().zip(expected) {
        assert_eq!(s.text(file), text, "{file}");
    }
}

/// Each of these would keep the changes of only one entry.
#[test]
fn set_each_refuses_a_file_that_is_named_twice() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join("sub")).unwrap();
    s.write("sub/a.json", "{\n  \"k\": 1\n}\n");
    s.write("b.yaml", "k: 1\n");
    s.write("other.toml", "k = 1\n");
    fs::hard_link(s.path().join("b.yaml"), s.path().join("hard.yml")).unwrap();
    let mut pairs = vec![
        ("sub//a.json", "sub/a.json"),
        ("b.yaml", "b.yaml"),
        ("hard.yml", "b.yaml"),
    ];
    let link = |target: &str, name: &str| {
        let (target, name) = (s.path().join(target), s.path().join(name));
        #[cfg(unix)]
        return std::os::unix::fs::symlink(target, name).is_ok();
        // Needs a privilege or developer mode.
        #[cfg(windows)]
        return std::os::windows::fs::symlink_file(target, name).is_ok();
    };
    if link("b.yaml", "soft.yaml") {
        pairs.extend([("soft.yaml", "b.yaml"), ("hard.yml", "soft.yaml")]);
    } else {
        println!("no symbolic links here");
    }
    #[cfg(windows)]
    {
        pairs.extend([("sub\\a.json", "sub/a.json"), ("b.yaml.", "b.yaml")]);
        let made = std::process::Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J", "junction", "sub"])
            .current_dir(s.path())
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        pairs.push(("junction/a.json", "sub/a.json"));
    }
    if s.path().join("B.YAML").exists() {
        pairs.extend([("B.yaml", "b.yaml"), ("Sub/A.json", "sub/a.json")]);
    }
    let files = ["sub/a.json", "b.yaml", "hard.yml", "other.toml"];
    for (first, second) in pairs {
        let (first, second) = (json!(first), json!(second));
        // Also when the second entry changes nothing, or has a file between.
        for entries in [
            format!(r#"{first}:{{"x":1}},{second}:{{"y":2}}"#),
            format!(r#"{first}:{{"x":1}},"other.toml":{{"z":3}},{second}:{{"k":1}}"#),
        ] {
            let error = s.refuses(&files, &[".", "--set-each", &format!("{{{entries}}}")]);
            assert_eq!(
                error,
                format!("--set-each names one file twice: {first} and {second}; nothing written\n")
            );
        }
    }
    #[cfg(windows)]
    fs::remove_dir(s.path().join("junction")).unwrap();
}

/// Names that differ only in case are two files where the file system says so.
#[test]
fn set_each_writes_two_files_that_differ_only_in_case() {
    let s = Sandbox::new();
    s.write("A.json", "{\"k\":1}");
    s.write("a.json", "{\"k\":1}");
    if fs::read_dir(s.path()).unwrap().count() == 1 {
        println!("the file system ignores case");
        return;
    }
    let plan = r#"{"A.json":{"k":2},"a.json":{"k":3}}"#;
    assert_eq!(
        s.ok(&[".", "--set-each", plan]),
        "updated 2 files: 2 replaced\n"
    );
    assert_eq!(s.text("A.json") + &s.text("a.json"), "{\"k\":2}{\"k\":3}");
}

/// A read-only file cannot be replaced on Windows, so a later write in the plan fails
/// after an earlier one succeeded.
#[cfg(windows)]
#[test]
fn set_each_restores_yaml_and_toml_when_a_later_write_fails() {
    let s = Sandbox::new();
    s.write("a.yaml", "k: 1 # c\r\n");
    s.write("b.toml", "k = 1 # c\n");
    s.write("c.json", "{\"k\":1}");
    let locked = s.path().join("c.json");
    let mut permissions = fs::metadata(&locked).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&locked, permissions.clone()).unwrap();
    let plan = r#"{"a.yaml":{"k":2},"b.toml":{"k":2},"c.json":{"k":2}}"#;
    let (code, text) = s.json(&[".", "--set-each", plan]);
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&locked, permissions).unwrap();
    assert_eq!(code, 1, "{text}");
    assert_eq!(s.text("a.yaml"), "k: 1 # c\r\n");
    assert_eq!(s.text("b.toml"), "k = 1 # c\n");
    assert_eq!(s.text("c.json"), "{\"k\":1}");
}

#[test]
fn yaml_text_is_quoted_for_yaml_1_1_and_1_2_readers() {
    let quoted = [
        // Other types.
        "",
        "~",
        "null",
        "Null",
        "NULL",
        "true",
        "False",
        "yes",
        "Yes",
        "NO",
        "on",
        "Off",
        "y",
        "N",
        "<<",
        "=",
        "0",
        "12",
        "-12",
        "+12",
        "007",
        "0o17",
        "0x1F",
        "0b101",
        "1_000",
        "1,000",
        "0x_1",
        "1.5",
        ".5",
        "5.",
        "1.2.3",
        "1e3",
        "1E-3",
        "12e03",
        "1234e56",
        "6.8523015e+5",
        "1_000.5",
        ".inf",
        "-.INF",
        "+.inf",
        ".NaN",
        "12:34",
        "12:34:56",
        "-190:20:30",
        "190:20:30.15",
        "2001-12-14",
        "2001-1-1",
        "2001-12-14t21:59:43.10-05:00",
        "2001-12-14 21:59:43",
        "2002-12-14x",
        ".",
        "_1:2",
        // Text that YAML syntax would split or end.
        "a: b",
        "a:",
        "a #b",
        "a # b",
        ": a",
        ":a",
        "- a",
        "-a",
        "-",
        "---",
        "--- a",
        "...",
        "? a",
        "?a",
        ", a",
        "[a]",
        "{a}",
        "]",
        "}",
        "#a",
        "&a",
        "*a",
        "!a",
        "|",
        ">",
        "'a'",
        "\"a\"",
        "%a",
        "@a",
        "`a`",
        " a",
        "a ",
        "\ta",
        "a\t",
        "a\tb",
        "a\t#b",
        // Line breaks and characters that need an escape.
        "a\nb",
        "\n",
        "a\n",
        "a\r\nb",
        "\r",
        "\0",
        "\u{1b}[0m",
        "\u{7f}",
        "\u{85}",
        "\u{a0}x",
        "a\u{2028}b",
        "\u{2029}",
        "\u{feff}a",
        "a\u{fffe}",
        "\u{ffff}",
    ];
    let plain = [
        "a",
        "hello world",
        "Merhaba dünya 😀",
        "日本語",
        "a:b",
        "http://x.y/z?q=1#f",
        "a#b",
        "a-b",
        "it's",
        "say \"hi\"",
        "a, b",
        "a[0]",
        "{{a}}x".strip_prefix("{{").unwrap(),
        "C:\\dir",
        "/usr/bin",
        "./x",
        ".env",
        "~/x",
        "22.x",
        "16-alpine",
        "10m",
        "v1.2",
        "1.2.3-rc1",
        "yesterday",
        "nullable",
        "on time",
        "e5",
        "0xyz",
        "key=value",
        "a?",
        "100%",
        "a\\nb",
    ];
    let all: Vec<&str> = quoted.iter().chain(&plain).copied().collect();
    // As values (over a plain, a single and a double quoted one, and new) and as keys.
    let s = Sandbox::new();
    let mut text = String::from("# ğ\n");
    for n in 0..all.len() {
        text += &format!("p{n}: x # p\ns{n}: 'x' # s\nd{n}: \"x\" # d\n");
    }
    text += "flow: [";
    text += &vec!["x"; all.len()].join(", ");
    text += "]\nkeys:\n  first: 1\n";
    s.write("a.yaml", &text);
    let mut sets = serde_json::Map::new();
    for (n, text) in all.iter().enumerate() {
        for style in ["p", "s", "d", "n"] {
            sets.insert(format!("{style}{n}"), json!(text));
        }
    }
    s.ok(&["a.yaml", "--set", &Value::Object(sets).to_string()]);
    let mut args = vec!["a.yaml".to_owned()];
    for (n, text) in all.iter().enumerate() {
        let quoted = json!(text).to_string();
        for set in [format!("flow[{n}]={quoted}"), format!("keys[{quoted}]={n}")] {
            args.extend(["--set".to_owned(), set]);
        }
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    s.ok(&args);
    let written = s.text("a.yaml");
    let value: Value = serde_json::from_str(
        &s.ok(&["--all", "a.yaml"])
            .split_once("\n{")
            .map_or(String::new(), |(_, rest)| format!("{{{rest}")),
    )
    .unwrap();
    for (n, text) in all.iter().enumerate() {
        for style in ["p", "s", "d", "n"] {
            assert_eq!(value[format!("{style}{n}")], *text, "{style}{n}");
        }
        assert_eq!(value["flow"][n], *text);
        assert_eq!(value["keys"][*text], n);
        let line = |start: &str| {
            let found = written.lines().find_map(|line| line.strip_prefix(start));
            found.unwrap_or_else(|| panic!("{start} {text:?}"))
        };
        let expect_plain = n >= quoted.len();
        assert_eq!(
            line(&format!("p{n}: ")).starts_with('"'),
            !expect_plain,
            "{text:?}"
        );
        assert!(line(&format!("p{n}: ")).ends_with(" # p"), "{text:?}");
        let single = line(&format!("s{n}: "));
        let escaped = text.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}'
                )
        });
        assert_eq!(single.starts_with('\''), !escaped, "{text:?}: {single}");
        assert!(line(&format!("d{n}: ")).starts_with('"'), "{text:?}");
        if expect_plain {
            assert_eq!(line(&format!("n{n}: ")), *text);
            assert_eq!(line(&format!("  {text}: ")), n.to_string());
        } else {
            assert!(line(&format!("n{n}: ")).starts_with('"'), "{text:?}");
        }
    }
    // Nothing that readers treat as a line break or cannot read is left unescaped.
    assert!(!written.chars().any(|c| (c.is_control() && c != '\n')
        || matches!(
            c,
            '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}'
        )));
}

/// `text` read by the same crates as `bykit json`.
fn read_value(name: &str, text: &str) -> Value {
    if name.ends_with(".toml") {
        serde_json::to_value(toml::from_str::<toml::Value>(text).unwrap()).unwrap()
    } else {
        serde_yaml::from_str(text).unwrap()
    }
}

/// Every path under `value`, as keys and indices.
fn paths(value: &Value, here: &mut Vec<Value>, all: &mut Vec<Vec<Value>>) {
    let children: Vec<(Value, &Value)> = match value {
        Value::Object(map) => map.iter().map(|(k, v)| (json!(k), v)).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(n, v)| (json!(n), v))
            .collect(),
        _ => Vec::new(),
    };
    for (part, child) in children {
        here.push(part);
        all.push(here.clone());
        paths(child, here, all);
        here.pop();
    }
}

/// What `bykit json` promises: the value after the write.
fn expected(value: &Value, path: &[Value], new: Option<&Value>) -> Value {
    let mut result = value.clone();
    let (last, parents) = path.split_last().unwrap();
    let parent = parents.iter().fold(&mut result, |value, part| match part {
        Value::String(key) => &mut value[key],
        part => &mut value[part.as_u64().unwrap() as usize],
    });
    match (last, parent, new) {
        (Value::String(key), Value::Object(map), Some(new)) => {
            map.insert(key.clone(), new.clone());
        }
        (Value::String(key), Value::Object(map), None) => {
            map.shift_remove(key).unwrap();
        }
        (part, Value::Array(items), new) => {
            let n = part.as_u64().unwrap() as usize;
            match new {
                Some(new) => items[n] = new.clone(),
                None => drop(items.remove(n)),
            }
        }
        _ => panic!("{path:?}"),
    }
    result
}

/// The lines of both texts without the ones they share at the start and at the end.
fn changed_lines<'a>(old: &'a str, new: &'a str) -> (Vec<&'a str>, Vec<&'a str>) {
    let (mut old, mut new): (Vec<&str>, Vec<&str>) =
        (old.split('\n').collect(), new.split('\n').collect());
    while !old.is_empty() && !new.is_empty() && old.last() == new.last() {
        old.pop();
        new.pop();
    }
    let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    (old.split_off(same), new.split_off(same))
}

fn is_subsequence(part: &[&str], whole: &[&str]) -> bool {
    let mut whole = whole.iter();
    part.iter().all(|line| whole.any(|other| other == line))
}

#[test]
fn every_path_of_the_fixtures_is_edited_exactly_or_refused() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/data");
    let mut work = Vec::new();
    let mut files: Vec<_> = fs::read_dir(&fixtures)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    for file in files {
        let name = file.file_name().unwrap().to_str().unwrap().to_owned();
        let text = fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
        let value = read_value(&name, &text);
        let mut all = Vec::new();
        paths(&value, &mut Vec::new(), &mut all);
        for path in all {
            for action in ["text", "empty", "add", "same", "delete"] {
                work.push((
                    name.clone(),
                    text.clone(),
                    value.clone(),
                    path.clone(),
                    action,
                ));
            }
        }
    }
    assert!(work.len() > 1000, "{}", work.len());
    let done = Mutex::new(std::collections::BTreeMap::<(String, &str), [usize; 2]>::new());
    in_parallel(work, |(name, text, value, mut path, action)| {
        let at = |path: &[Value]| {
            path.iter()
                .fold(&value, |value, part| match part {
                    Value::String(key) => &value[key],
                    part => &value[part.as_u64().unwrap() as usize],
                })
                .clone()
        };
        let old = at(&path);
        let new = match action {
            "text" => Some(json!("yeni: değer")),
            "empty" => Some(json!({})),
            "add" if !old.is_object() => return,
            "add" => {
                path.push(json!("new key"));
                Some(json!("x"))
            }
            "same" => Some(old.clone()),
            _ => None,
        };
        let shown: String = path.iter().map(|part| format!("[{part}]")).collect();
        let set = new.as_ref().map(|new| format!("{shown}={new}"));
        let args = match &set {
            Some(set) => [name.as_str(), "--set", set],
            None => [name.as_str(), "--delete", &shown],
        };
        let s = Sandbox::new();
        s.write(&name, encode(&text, "crlf"));
        let (code, output) = s.json(&args);
        let bytes = s.read(&name);
        let written = String::from_utf8(bytes.clone())
            .unwrap()
            .replace("\r\n", "\n");
        assert!(bytes == encode(&written, "crlf"), "line endings: {args:?}");
        let index = usize::from(code != 0);
        done.lock()
            .unwrap()
            .entry((name.clone(), action))
            .or_default()[index] += 1;
        if code != 0 {
            assert_eq!(code, 2, "{args:?}: {output}");
            assert!(
                output.starts_with(&format!("cannot edit {name} safely: "))
                    && output.trim_end().ends_with("; nothing written"),
                "{args:?}: {output}"
            );
            assert!(written == text, "{args:?} changed the file: {output}");
            // TOML shows `inf` as null and a date as an object; neither can be set back.
            assert!(
                action != "same"
                    || output.contains("TOML has no null")
                    || output.contains("is a date or time"),
                "{args:?}: {output}"
            );
            return;
        }
        if new.as_ref() == Some(&old) && action != "add" {
            assert!(written == text, "{args:?}");
            return;
        }
        let after = read_value(&name, &written);
        assert_eq!(after, expected(&value, &path, new.as_ref()), "{args:?}");
        assert_eq!(text.ends_with('\n'), written.ends_with('\n'), "{args:?}");
        let (removed, added) = changed_lines(&text, &written);
        let context = || format!("{args:?}\n- {removed:#?}\n+ {added:#?}");
        match action {
            "delete" => {
                // Whole lines went, or one line lost a part.
                let whole = is_subsequence(&added, &removed);
                assert!(whole || added.len() == 1, "{}", context());
                // Only a collection, or a string on several lines, takes `#` lines along.
                let comments = |lines: &[&str]| {
                    let starts = |line: &&&str| line.trim_start().starts_with('#');
                    lines.iter().filter(starts).count()
                };
                if !old.is_array() && !old.is_object() && !old.to_string().contains("\\n") {
                    assert_eq!(comments(&added), comments(&removed), "{}", context());
                }
            }
            "add" => {
                let one_more = added.len() == 1 && removed.is_empty();
                let same_line = added.len() == 1 && removed.len() == 1;
                // `key: {}` became a block, or a new section is at the end.
                let block = match (&removed[..], &added[..]) {
                    ([old], [new, _]) => old.replacen(" {}", "", 1) == *new,
                    _ => false,
                };
                let section = name.ends_with(".toml")
                    && removed.is_empty()
                    && added.len() == 3
                    && added[0].is_empty()
                    && added[1].starts_with('[')
                    && written.starts_with(&text);
                assert!(one_more || same_line || block || section, "{}", context());
            }
            _ => {
                assert_eq!(added.len(), 1, "{}", context());
                let rest = removed.len() - 1;
                let multi_line = old.to_string().len() > 2 * rest;
                assert!(rest == 0 || multi_line, "{}", context());
                // The comment after the value is still there.
                if let Some((_, comment)) = removed.last().unwrap().rsplit_once(" # ") {
                    assert!(
                        added[0].ends_with(&format!(" # {comment}")),
                        "{}",
                        context()
                    );
                }
            }
        }
    });
    let done = done.into_inner().unwrap();
    for ((name, action), [written, refused]) in &done {
        println!("{name} {action}: {written} written, {refused} refused");
    }
    // Every fixture has edits that work, so the loop does not only see refusals.
    for name in [
        "compose.yaml",
        "locale.yaml",
        "misc.toml",
        "package.toml",
        "workflow.yml",
    ] {
        for action in ["text", "delete"] {
            assert!(done[&(name.to_owned(), action)][0] > 0, "{name} {action}");
        }
    }
}

#[test]
fn odd_input_never_panics() {
    let yaml = [
        "",
        "\n",
        "# only\n",
        "just text\n",
        "- \n",
        "? \n",
        "a:\n  - b\n - c\n",
        "{",
        "[",
        "a: {",
        "a: \"x",
        "a: 'x",
        "a: |",
        "a: |\n",
        "a: >9\n",
        "&a",
        "*a",
        "!",
        "!!",
        "a: !",
        "%",
        "%YAML",
        "%YAML 1.2\n---\na: 1\n",
        "---",
        "...",
        "--- a\n",
        "--- |\n  x\n",
        "a: 1 #",
        "a: 1#",
        ": a\n",
        "? a\n? b\n",
        "a: [,]\n",
        "{a, b: }\n",
        "{a: {b: {c: }}}\n",
        "a: b: c\n",
        "\t- a\n",
        "a:\tb\nc:\t\n",
        "a: 'x'# c\nb: 1\n",
        "日本: &ğ 😀\nb: 1\n",
        "a: ğ\u{feff}\n",
        "- - - - a\n",
        "-\n  -\n    -\n",
        "a: [x, 'y'\n  ]\n",
        "a:\n\n\n\n",
        "a: |+\n\n\n",
        "\"a\" :1\n",
        "\"a\\\n  b\": 1\nc: 2\n",
        "a: |1-\n  x\nb: 1\n",
        "[a, b]: 1\n",
        "1: 2\n3: 4\n",
    ];
    let toml = [
        "",
        "\n",
        "# only",
        "a",
        "a =",
        "a = [",
        "a = {",
        "a = \"",
        "[a",
        "[[a]]",
        "[]",
        "a = 1\na = 2\n",
        "a = {}\na.b = 1\n",
        "[a]\n[a]\n",
        "\"\" = 1\n",
        "'' = {}\n",
        "a = []\n",
        "a = [[]]\n",
        "a = [[[1],],]\n",
        "a.\"b.c\".d = 1\n",
        "ğ = 1\n",
        "\"ğ\" = { \"😀\" = [ # c\n ] }\n",
        "a = \"\"\"\\\n  x\"\"\"\n",
        "[a]\r\nb = 1",
        "  [ a . b ]  # c\n  x=1",
        "a=[1\n,2\n,]\n",
        "[[a]]\n[[a.b]]\n[[a]]\n",
        "a = 1\n\n\n[b]\n\n\n",
        "a = { b = { c = [] } }\n",
    ];
    let inputs = yaml.iter().map(|text| ("a.yaml", *text));
    let inputs: Vec<_> = inputs
        .chain(toml.iter().map(|text| ("a.toml", *text)))
        .collect();
    let actions: [&[&str]; 8] = [
        &["--set", "a=ş"],
        &["--set", "new=1"],
        &["--set", "a.b=1"],
        &["--set", "[0]=x"],
        &["--set", "a[-1]=x"],
        &["--delete", "a"],
        &["--delete", "[0]"],
        &["--delete", "a[0]"],
    ];
    let work = inputs
        .iter()
        .flat_map(|input| actions.map(|action| (*input, action)));
    in_parallel(work.collect(), |((file, text), action)| {
        let s = Sandbox::new();
        s.write(file, text);
        // `json` fails the test on a panic.
        let (code, output) = s.json(&[&[file], action].concat());
        if code == 0 {
            s.ok(&[file]);
        } else {
            assert_eq!(code, 2, "{text:?} {action:?}: {output}");
            assert_eq!(s.text(file), *text, "{action:?}");
        }
    });
    // Deep nesting is an error, not a stack overflow. (The depth limit of TOML is
    // tested in `edit_find_json_gaps.rs`.)
    let s = Sandbox::new();
    for (file, text) in [
        ("a.yaml", format!("a: {}", "[".repeat(20_000))),
        (
            "a.yaml",
            format!("a: {}{}", "[".repeat(120), "]".repeat(120)),
        ),
        (
            "a.toml",
            format!("a = {}{}", "[".repeat(40), "]".repeat(40)),
        ),
    ] {
        s.write(file, &text);
        let (code, output) = s.json(&[file, "--set", "b=1"]);
        assert!(matches!(code, 0 | 2), "{code}: {output:.300}");
    }
}
