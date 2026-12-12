use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use std::{fs, path::PathBuf, process::Output};
use tempfile::{tempdir, TempDir};

struct Sandbox {
    dir: TempDir,
    home: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            dir: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }

    fn write(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    fn run(&self, args: &[&str]) -> Output {
        cargo_bin_cmd!("bykit")
            .current_dir(self.dir.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("BYKIT_STATS", "off")
            .arg("diagnose")
            .args(args)
            .output()
            .unwrap()
    }

    fn report(&self, args: &[&str]) -> String {
        let result = self.run(args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr),
        );
        String::from_utf8(result.stdout).unwrap()
    }
}

#[test]
fn cargo_diagnostics_and_panics_link_to_rust_source() {
    let sandbox = Sandbox::new();
    sandbox.write(
        "src/lib.rs",
        "one\nbefore\nfailing expression\nafter\npanic call\nlast",
    );
    sandbox.write(
        "build.log",
        concat!(
            "warning: unused result\n --> src/lib.rs:2:1\n\n",
            "\x1b[31merror[E0308]: mismatched types\x1b[0m\r\n",
            "  --> src\\lib.rs:3:12\r\n",
            "error[E0308]: mismatched types\n  --> ./src/lib.rs:3:12\n\n",
            "thread 'tests::fails' (42) panicked at src\\lib.rs:5:5:\n",
            "assertion failed: actual == expected\n",
            "error: could not compile library",
        ),
    );
    let out = sandbox.report(&["build.log", "--all"]);
    assert_eq!(out.matches("src/lib.rs:3:12").count(), 1, "{out}");
    assert!(
        out.contains("src/lib.rs:3:12 · error[E0308]: mismatched types"),
        "{out}"
    );
    assert!(out.contains("> L3 | failing expression"), "{out}");
    assert!(
        out.contains("src/lib.rs:5:5 · assertion failed: actual == expected"),
        "{out}"
    );
    assert!(out.contains("> L5 | panic call"), "{out}");
    assert!(
        out.contains("No source location · error: could not compile library"),
        "{out}"
    );
    assert!(
        !out.contains("unused result") && !out.contains('\x1b'),
        "{out}"
    );
}

#[test]
fn python_traceback_and_pytest_trailer_include_logged_failure() {
    let sandbox = Sandbox::new();
    sandbox.write(
        "workspace/tests/test app.py",
        "def main():\r\n    run()\r\n",
    );
    sandbox.write("workspace/src/app.py", "before\nactual failure\n");
    sandbox.write(
        "pytest.log",
        concat!(
            "Traceback (most recent call last):\n",
            "  File \"tests\\test app.py\", line 2, in main\n",
            "    run()\n",
            "  File \"src/app.py\", line 2, in run\n",
            "    raise RuntimeError('broken')\n",
            "RuntimeError: broken\n",
            "E       assert 3 == 4\n",
            "tests/test app.py:1: AssertionError\n",
            "E       ValueError: invalid argument\n",
            "src/app.py:1: ValueError\n",
        ),
    );
    let out = sandbox.report(&["pytest.log", "--root", "workspace", "--all"]);
    assert!(
        out.contains("tests/test app.py:2 · RuntimeError: broken"),
        "{out}"
    );
    assert!(out.contains("src/app.py:2 · RuntimeError: broken"), "{out}");
    assert!(out.contains("> L2 | actual failure"), "{out}");
    assert!(out.contains("tests/test app.py:1 · assert 3 == 4"), "{out}");
    assert!(
        out.contains("src/app.py:1 · ValueError: invalid argument"),
        "{out}"
    );
}

#[test]
fn typescript_and_node_resolve_relative_and_native_absolute_paths() {
    let sandbox = Sandbox::new();
    sandbox.write(
        "workspace (dev)/tests/with spaces.ts",
        "let total = 2;\ntotal.toFixed();\n",
    );
    let source = sandbox.write("workspace (dev)/src/input.ts", "line one\ncall();\n");
    let absolute = fs::canonicalize(source).unwrap();
    let absolute = absolute.to_str().unwrap();
    let absolute = absolute.strip_prefix(r"\\?\").unwrap_or(absolute);
    sandbox.write(
        "javascript.log",
        format!(
            "tests\\with spaces.ts(1,5): error TS2322: wrong type\n\
             tests/with spaces.ts:1:5 - error TS2322: wrong type\n\
             FAIL tests/example.test.ts > handles inputs\n\
             TypeError: unexpected argument\n\
             at run ({absolute}:2:3)\n\
             at node:internal/main/run_main_module:8:1\n\
             ✘ [ERROR] Cannot resolve import\n\
             src/input.ts:1:2:\n\
             Error: missing local source\n\
             at src/gone.ts:999:4\n"
        ),
    );
    let out = sandbox.report(&["javascript.log", "--root", "workspace (dev)", "--all"]);
    assert_eq!(out.matches("tests/with spaces.ts:1:5").count(), 1, "{out}");
    assert!(out.contains("error TS2322: wrong type"), "{out}");
    assert!(
        out.contains("src/input.ts:2:3 · TypeError: unexpected argument"),
        "{out}"
    );
    assert!(out.contains("> L2 | call();"), "{out}");
    assert!(
        out.contains("src/input.ts:1:2 · ✘ [ERROR] Cannot resolve import"),
        "{out}"
    );
    assert!(
        out.contains("src/gone.ts:999:4 · Error: missing local source"),
        "{out}"
    );
    assert!(out.contains("Source unavailable"), "{out}");
}

#[test]
fn unsafe_paths_keep_hints_without_disclosing_source() {
    let sandbox = Sandbox::new();
    let outside = sandbox.write("outside/leak.rs", "OUTSIDE_CONTENT");
    sandbox.write("checkout/src/local.rs", "LOCAL_CONTENT");
    sandbox.write("checkout/.git/config.rs", "GIT_CONTENT");
    sandbox.write("checkout/src/credentials.ts", "CREDENTIAL_CONTENT");
    sandbox.write("checkout/src/directory.rs/.keep", "");
    sandbox.write("checkout/src/blob.rs", b"\0BINARY_CONTENT");
    fs::hard_link(&outside, sandbox.dir.path().join("checkout/src/hard.rs")).unwrap();
    let outside = fs::canonicalize(outside).unwrap();
    sandbox.write(
        "bad.log",
        format!(
            "src/local.rs:1:1: error: ordinary source\n\
             ../outside/leak.rs:1:1: error: parent traversal\n\
             {}:1:1: error: absolute outside source root\n\
             C:\\other\\leak.rs:1:1: error: another drive\n\
             src/../src/local.rs:1:1: error: traversal within root\n\
             src/credentials.ts:1:1: error: secret name\n\
             .git/config.rs:1:1: error: repository metadata\n\
             src/directory.rs:1:1: error: directory input\n\
             src/blob.rs:1:1: error: binary input\n\
             src/hard.rs:1:1: error: hard link\n\
             src/local.rs:99:2: error: missing line",
            outside.display(),
        ),
    );
    let out = sandbox.report(&["bad.log", "--root", "checkout", "--all"]);
    assert_eq!(out.matches("Source unavailable").count(), 10, "{out}");
    assert_eq!(out.matches("LOCAL_CONTENT").count(), 1, "{out}");
    for hidden in [
        "OUTSIDE_CONTENT",
        "GIT_CONTENT",
        "CREDENTIAL_CONTENT",
        "BINARY_CONTENT",
    ] {
        assert!(!out.contains(hidden), "{out}");
    }
}

#[cfg(any(unix, windows))]
#[test]
fn file_and_directory_links_do_not_supply_excerpts() {
    let sandbox = Sandbox::new();
    let outside = sandbox.write("outside/leak.rs", "OUTSIDE_CONTENT");
    let inside = sandbox.write("checkout/inside.rs", "INSIDE_CONTENT");
    let checkout = inside.parent().unwrap();
    #[cfg(unix)]
    let (file_link, dir_link) = (std::os::unix::fs::symlink, std::os::unix::fs::symlink);
    #[cfg(windows)]
    let (file_link, dir_link) = (
        std::os::windows::fs::symlink_file,
        std::os::windows::fs::symlink_dir,
    );
    let links = [
        file_link(outside.as_path(), checkout.join("file.rs").as_path()),
        file_link(inside.as_path(), checkout.join("alias.rs").as_path()),
        dir_link(outside.parent().unwrap(), checkout.join("linked").as_path()),
    ];
    for link in links {
        #[cfg(windows)]
        if link.as_ref().is_err_and(|error| {
            error.kind() == std::io::ErrorKind::PermissionDenied
                || error.raw_os_error() == Some(1314)
        }) {
            continue;
        }
        link.unwrap();
    }
    sandbox.write(
        "symlinks.log",
        "file.rs:1:1: error: file link\nalias.rs:1:1: error: inside link\nlinked/leak.rs:1:1: error: directory link",
    );
    let out = sandbox.report(&["symlinks.log", "--root", "checkout", "--all"]);
    assert_eq!(out.matches("Source unavailable").count(), 3, "{out}");
    assert!(
        !out.contains("OUTSIDE_CONTENT") && !out.contains("INSIDE_CONTENT"),
        "{out}"
    );
}

#[test]
fn fallback_and_invalid_inputs_have_explicit_status() {
    let sandbox = Sandbox::new();
    sandbox.write("empty.log", "");
    sandbox.write(
        "failure.log",
        "error: linker exited with status 1\nerror: linker exited with status 1\n",
    );
    sandbox.write("binary.log", b"header\0error: could not build");
    let out = sandbox.report(&["empty.log"]);
    assert!(
        out.contains("No recognized failure diagnostics or source locations"),
        "{out}"
    );
    let out = sandbox.report(&["failure.log", "--all"]);
    assert_eq!(
        out.matches("No source location · error: linker exited with status 1")
            .count(),
        1,
        "{out}"
    );
    for (args, reason) in [
        (&["missing.log"][..], "cannot open log"),
        (&["."][..], "expected a regular file"),
        (
            &["empty.log", "--root", "empty.log"][..],
            "cannot open source root",
        ),
        (&["binary.log"][..], "needs a text log"),
    ] {
        let output = sandbox.run(args);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(reason),
            "{output:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn fifo_inputs_and_source_targets_are_rejected() {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};

    let sandbox = Sandbox::new();
    let fifo = sandbox.dir.path().join("pipe.rs");
    let name = CString::new(fifo.as_os_str().as_bytes()).unwrap();
    // SAFETY: name contains the NUL-terminated path in the test's temporary directory.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);

    assert_eq!(sandbox.run(&["pipe.rs"]).status.code(), Some(2));
    sandbox.write("fifo.log", "pipe.rs:1:1: error: invalid source");
    let out = sandbox.report(&["fifo.log"]);
    assert!(out.contains("pipe.rs:1:1"), "{out}");
    assert!(out.contains("Source unavailable"), "{out}");
}

#[test]
fn source_reads_keep_complete_lines_within_the_byte_limit() {
    let sandbox = Sandbox::new();
    let source = format!(
        "readable first line\n{}\nBEYOND_LIMIT",
        "x".repeat(512 * 1024)
    );
    sandbox.write("large.ts", source);
    sandbox.write(
        "source-limit.log",
        "large.ts:1:1: error: first line\nlarge.ts:3:1: error: far line\n",
    );
    let out = sandbox.report(&["source-limit.log", "--all"]);
    assert!(out.contains("> L1 | readable first line"), "{out}");
    assert!(out.contains("Source unavailable at reported line"), "{out}");
    assert!(
        !out.contains("BEYOND_LIMIT") && !out.contains("xxx"),
        "{out}"
    );
}

#[test]
fn reports_page_and_remain_bounded_even_with_all() {
    let sandbox = Sandbox::new();
    sandbox.write("src/sample.ts", "local source\n".repeat(40));
    let mut log = format!("error: {}\n", "oversized line ".repeat(2000));
    for line in 1..=40 {
        log.push_str(&format!(
            "src/sample.ts:{line}:1: error: broken line {line}\n"
        ));
    }
    let padding = format!("{}\n", "x".repeat(8191));
    log.push_str(&padding.repeat(1024));
    sandbox.write("huge.log", log);
    let page: Value = serde_json::from_str(
        &sandbox.report(&["huge.log", "--budget", "700", "--json", "--page", "2"]),
    )
    .unwrap();
    assert_eq!(page["page"], 2);
    assert!(page["pages"].as_u64().unwrap() > 2, "{page}");
    assert_eq!(page["total"], 24);
    assert_eq!(page["partial"], true);
    assert!(
        page["output"].as_str().unwrap().contains("src/sample.ts:"),
        "{page}"
    );
    let all = sandbox.report(&["huge.log", "--all"]);
    assert!(all.contains("log scan stopped at 8 MiB"), "{all}");
    assert!(all.contains("diagnostic limit reached"), "{all}");
    assert!(all.contains("src/sample.ts:24:1"), "{all}");
    assert!(
        !all.contains("src/sample.ts:25:1") && !all.contains("oversized line "),
        "{all}"
    );
}
