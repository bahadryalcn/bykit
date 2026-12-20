//! End-to-end `bykit run --` integration tests for Ruff, mypy, Pyright/basedpyright,
//! `dotnet build`/`test`, Gradle, Maven and `dart analyze`/`flutter test` digests.
//! Uses portable fixture scripts (no external toolchains required).

use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use std::path::PathBuf;
use tempfile::tempdir;

/// Runs `bykit run -- <script>` where `<script>` prints `text` and exits with `code`.
/// Returns `(combined_output, exit_code, recorded_summary_kind)`.
fn run_fixture(text: &str, code: i32) -> (String, i32, String) {
    let home = tempdir().unwrap();
    let cwd = if cfg!(windows) {
        home.path().to_path_buf()
    } else {
        home.path().canonicalize().unwrap()
    };
    let text = text.replace("{CWD}", &cwd.display().to_string());
    std::fs::write(home.path().join("log.txt"), text).unwrap();
    let (script, args): (PathBuf, Vec<String>) = if cfg!(windows) {
        let script = home.path().join("print.cmd");
        std::fs::write(
            &script,
            format!("@echo off\r\ntype \"%~dp0log.txt\"\r\nexit /b {code}\r\n"),
        )
        .unwrap();
        (script, Vec::new())
    } else {
        let script = home.path().join("print.sh");
        std::fs::write(
            &script,
            format!("cat \"$(dirname \"$0\")/log.txt\"\nexit {code}\n"),
        )
        .unwrap();
        (PathBuf::from("sh"), vec![script.display().to_string()])
    };
    let output = cargo_bin_cmd!("bykit")
        .current_dir(home.path())
        .env_remove("BYKIT_STATS")
        .env("APPDATA", home.path())
        .env("LOCALAPPDATA", home.path())
        .env("XDG_STATE_HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("HOME", home.path())
        .args(["run", "--"])
        .arg(&script)
        .args(args)
        .output()
        .unwrap();
    let combined = format!(
        "{}{}",
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap()
    );
    let stats_line = std::fs::read_to_string(home.path().join("bykit/stats.jsonl")).unwrap();
    let row: Value = serde_json::from_str(stats_line.trim()).unwrap();
    let kind = row["summaryKind"].as_str().unwrap().to_owned();
    (combined, output.status.code().unwrap(), kind)
}

#[test]
fn ruff_default_concise_and_mismatch_end_to_end() {
    let full = "\
F401 [*] `os` imported but unused
 --> src/app.py:1:8
  |
1 | import os
  |        ^^ F401
  |
  = help: Remove unused import: `os`

E501 Line too long (95 > 88)
 --> src/app.py:12:89
  |
12 | x = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"
   |                                                                                         ^^^^^^^ E501
   |

Found 2 errors.
[*] 1 fixable with the `--fix` option.
";
    let (out, code, kind) = run_fixture(full, 1);
    assert_eq!(code, 1, "{out}");
    assert_eq!(kind, "ruff", "{out}");
    assert!(
        out.contains("src/app.py\n  1:8 F401 `os` imported but unused\n  12:89 E501 Line too long (95 > 88)\n"),
        "{out}"
    );
    assert!(out.contains("Found 2 errors.\n"), "{out}");
    assert!(out.contains("exit: 1"), "{out}");

    // Mismatched count falls back to non-runner output ("generic" or "plain" when short).
    let (_, code, kind) = run_fixture(&full.replace("Found 2 errors.", "Found 5 errors."), 1);
    assert_eq!(code, 1);
    assert!(
        matches!(kind.as_str(), "generic" | "plain"),
        "expected fallback summary kind, got {kind}"
    );
}

#[test]
fn mypy_failing_and_mismatch_end_to_end() {
    let log = "\
src/auth.py:14: error: Incompatible return value type (got \"None\", expected \"str\")  [return-value]
    return None
           ^~~~
src/auth.py:29: error: Argument 1 to \"load\" has incompatible type \"int\"; expected \"str\"  [arg-type]
    load(42)
         ^~
src/auth.py:29: note: \"load\" is defined here
src/db.py:8:12: error: Item \"None\" of \"Optional[Conn]\" has no attribute \"execute\"  [union-attr]
    conn.execute(sql)
         ^~~~~~~
Found 3 errors in 2 files (checked 15 source files)
";
    let (out, code, kind) = run_fixture(log, 1);
    assert_eq!(code, 1, "{out}");
    assert_eq!(kind, "mypy", "{out}");
    assert!(
        out.contains("src/auth.py\n  14 Incompatible return value type (got \"None\", expected \"str\") [return-value]\n"),
        "{out}"
    );
    assert!(
        out.contains("src/db.py:8:12 Item \"None\" of \"Optional[Conn]\" has no attribute \"execute\" [union-attr]\n"),
        "{out}"
    );
    assert!(
        out.contains("Found 3 errors in 2 files (checked 15 source files)\n"),
        "{out}"
    );

    let (_, code, kind) = run_fixture(&log.replace("in 2 files", "in 4 files"), 1);
    assert_eq!(code, 1);
    assert_eq!(kind, "generic");
}

#[test]
fn pyright_relative_paths_and_basedpyright_end_to_end() {
    let log = "\
{CWD}/src/auth.py
  {CWD}/src/auth.py:14:12 - error: Type \"None\" is not assignable to return type \"str\"
    \"None\" is not assignable to \"str\" (reportReturnType)
  {CWD}/src/auth.py:29:5 - warning: \"os\" is not accessed (reportUnusedImport)
{CWD}/src/db.py
  {CWD}/src/db.py:8:21 - error: Cannot access attribute \"execute\" for class \"None\"
    Attribute \"execute\" is unknown (reportOptionalMemberAccess)
2 errors, 1 warning, 0 informations
";
    let (out, code, kind) = run_fixture(log, 1);
    assert_eq!(code, 1, "{out}");
    assert_eq!(kind, "pyright", "{out}");
    assert!(
        out.contains("src/auth.py\n  14:12 error Type \"None\"")
            || out.contains("src\\auth.py\n  14:12 error Type \"None\""),
        "{out}"
    );
    assert!(
        out.contains("2 errors, 1 warning, 0 informations\n"),
        "{out}"
    );

    let based = "\
Loading pyproject.toml file at {CWD}/pyproject.toml
Assuming Python platform Linux
Searching for source files
Found 20 source files

{CWD}/src/a.py
  {CWD}/src/a.py:3:1 - error: \"x\" is not defined (reportUndefinedVariable)
  {CWD}/src/a.py:5:1 - note: Type of \"y\" is \"int\"
1 error, 0 warnings, 1 note
";
    let (out, code, kind) = run_fixture(based, 1);
    assert_eq!(code, 1, "{out}");
    assert_eq!(kind, "pyright", "{out}");
    assert!(out.contains("1 error, 0 warnings, 1 note\n"), "{out}");

    let (_, code, kind) = run_fixture(&log.replace("2 errors", "9 errors"), 1);
    assert_eq!(code, 1);
    assert!(
        matches!(kind.as_str(), "generic" | "plain"),
        "expected fallback summary kind, got {kind}"
    );
}

#[test]
fn dotnet_build_and_test_end_to_end() {
    let build_fail = "\
MSBuild version 17.8.3+195e7f5a3 for .NET
  Determining projects to restore...
  All projects are up-to-date for restore.
{CWD}/src/Program.cs(12,13): error CS0103: The name 'foo' does not exist in the current context [{CWD}/MyApp.csproj]
{CWD}/src/Utils.cs(5,9): error CS1002: ; expected [{CWD}/MyApp.csproj]

Build FAILED.

{CWD}/src/Program.cs(12,13): error CS0103: The name 'foo' does not exist in the current context [{CWD}/MyApp.csproj]
{CWD}/src/Utils.cs(5,9): error CS1002: ; expected [{CWD}/MyApp.csproj]
    0 Warning(s)
    2 Error(s)

Time Elapsed 00:00:01.18
";
    let (out, code, kind) = run_fixture(build_fail, 1);
    assert_eq!(code, 1, "{out}");
    assert_eq!(kind, "dotnet", "{out}");
    assert!(
        out.contains("src/Program.cs:12:13 CS0103 ")
            || out.contains("src\\Program.cs:12:13 CS0103 "),
        "{out}"
    );
    assert!(
        out.contains("Build FAILED. (0 Warning(s), 2 Error(s))\n"),
        "{out}"
    );

    let test_fail = "\
  Determining projects to restore...
  All projects are up-to-date for restore.
  MyApp.Tests -> {CWD}/bin/Debug/net8.0/MyApp.Tests.dll
Test run for {CWD}/bin/Debug/net8.0/MyApp.Tests.dll (.NETCoreApp,Version=v8.0)
Microsoft (R) Test Execution Command Line Tool Version 17.8.0 (x64)
Copyright (c) Microsoft Corporation.  All rights reserved.

Starting test execution, please wait...
A total of 1 test files matched the specified pattern.
  Failed MyApp.Tests.MathTests.Adds [12 ms]
  Error Message:
   Assert.Equal() Failure: Values differ
Expected: 5
Actual:   4
  Stack Trace:
     at MyApp.Tests.MathTests.Adds() in {CWD}/tests/MathTests.cs:line 14

Failed!  - Failed:     1, Passed:    11, Skipped:     0, Total:    12, Duration: 85 ms - MyApp.Tests.dll (net8.0)
";
    let (out, code, kind) = run_fixture(test_fail, 1);
    assert_eq!(code, 1, "{out}");
    assert_eq!(kind, "dotnet", "{out}");
    assert!(
        out.contains("FAIL MyApp.Tests.MathTests.Adds (tests/MathTests.cs:14): Assert.Equal() Failure: Values differ | Expected: 5 | Actual:   4\n")
            || out.contains("FAIL MyApp.Tests.MathTests.Adds (tests\\MathTests.cs:14): Assert.Equal() Failure: Values differ | Expected: 5 | Actual:   4\n"),
        "{out}"
    );
    assert!(
        out.contains("Failed! - Failed: 1, Passed: 11, Skipped: 0, Total: 12"),
        "{out}"
    );

    let test_pass = "\
  Determining projects to restore...
  All projects are up-to-date for restore.
  MyApp -> {CWD}/bin/Debug/net8.0/MyApp.dll
  MyApp.Tests -> {CWD}/bin/Debug/net8.0/MyApp.Tests.dll
Test run for {CWD}/bin/Debug/net8.0/MyApp.Tests.dll (.NETCoreApp,Version=v8.0)
Microsoft (R) Test Execution Command Line Tool Version 17.8.0 (x64)
Copyright (c) Microsoft Corporation.  All rights reserved.

Starting test execution, please wait...
A total of 1 test files matched the specified pattern.

Passed!  - Failed:     0, Passed:    12, Skipped:     0, Total:    12, Duration: 42 ms - MyApp.Tests.dll (net8.0)
";
    let (out, code, kind) = run_fixture(test_pass, 0);
    assert_eq!(code, 0, "{out}");
    assert_eq!(kind, "dotnet", "{out}");
    assert!(
        out.contains("Passed! - Failed: 0, Passed: 12, Skipped: 0, Total: 12"),
        "{out}"
    );

    let (_, code, kind) = run_fixture(&test_fail.replace("Failed:     1", "Failed:     2"), 1);
    assert_eq!(code, 1);
    assert_eq!(kind, "generic");
}

#[test]
fn gradle_and_maven_end_to_end() {
    let gradle_test = "\
> Task :compileJava UP-TO-DATE
> Task :processResources NO-SOURCE
> Task :classes UP-TO-DATE
> Task :compileTestJava UP-TO-DATE
> Task :processTestResources NO-SOURCE
> Task :testClasses UP-TO-DATE

> Task :test FAILED

AppTest > addsNumbers() FAILED
    org.opentest4j.AssertionFailedError at AppTest.java:14

1 test completed, 1 failed

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':test'.
> There were failing tests. See the report at: file:///work/build/reports/tests/test/index.html

* Try:
> Run with --stacktrace option to get the stack trace.

BUILD FAILED in 5s
1 actionable task: 1 executed
";
    let (out, code, kind) = run_fixture(gradle_test, 1);
    assert_eq!(code, 1, "{out}");
    assert_eq!(kind, "gradle", "{out}");
    assert!(out.contains("> Task :test FAILED\n"), "{out}");
    assert!(
        out.contains("FAIL AppTest > addsNumbers(): org.opentest4j.AssertionFailedError at AppTest.java:14\n"),
        "{out}"
    );
    assert!(out.contains("BUILD FAILED in 5s\n"), "{out}");

    let maven_compile = "\
[INFO] Scanning for projects...
[INFO] --- compiler:3.11.0:compile (default-compile) @ demo ---
[INFO] Compiling 5 source files with javac [debug target 17] to target/classes
[INFO] -------------------------------------------------------------
[ERROR] COMPILATION ERROR :
[INFO] -------------------------------------------------------------
[ERROR] {CWD}/src/main/java/App.java:[14,16] cannot find symbol
  symbol:   method missing()
  location: class App
[ERROR] {CWD}/src/main/java/App.java:[22,17] incompatible types: java.lang.String cannot be converted to int
[INFO] 2 errors
[INFO] -------------------------------------------------------------
[INFO] ------------------------------------------------------------------------
[INFO] BUILD FAILURE
[INFO] ------------------------------------------------------------------------
[INFO] Total time:  1.842 s
[INFO] Finished at: 2026-01-15T10:00:00Z
[INFO] ------------------------------------------------------------------------
[ERROR] Failed to execute goal org.apache.maven.plugins:maven-compiler-plugin:3.11.0:compile (default-compile) on project demo: Compilation failure: Compilation failure:
[ERROR] {CWD}/src/main/java/App.java:[14,16] cannot find symbol
[ERROR]   symbol:   method missing()
[ERROR]   location: class App
[ERROR] {CWD}/src/main/java/App.java:[22,17] incompatible types: java.lang.String cannot be converted to int
[ERROR] -> [Help 1]
";
    let (out, code, kind) = run_fixture(maven_compile, 1);
    assert_eq!(code, 1, "{out}");
    assert_eq!(kind, "maven", "{out}");
    assert_eq!(out.matches("cannot find symbol").count(), 1, "{out}");
    assert!(
        out.contains("BUILD FAILURE (Total time: 1.842 s)\n"),
        "{out}"
    );

    let maven_pass = "\
[INFO] Scanning for projects...
[INFO] --- resources:3.3.1:resources (default-resources) @ demo ---
[INFO] --- compiler:3.11.0:compile (default-compile) @ demo ---
[INFO] --- surefire:3.2.5:test (default-test) @ demo ---
[INFO] -------------------------------------------------------
[INFO]  T E S T S
[INFO] -------------------------------------------------------
[INFO] Running com.example.AppTest
[INFO] Tests run: 4, Failures: 0, Errors: 0, Skipped: 0, Time elapsed: 0.052 s -- in com.example.AppTest
[INFO]
[INFO] Results:
[INFO]
[INFO] Tests run: 4, Failures: 0, Errors: 0, Skipped: 0
[INFO] ------------------------------------------------------------------------
[INFO] BUILD SUCCESS
[INFO] ------------------------------------------------------------------------
[INFO] Total time:  2.314 s
";
    let (out, code, kind) = run_fixture(maven_pass, 0);
    assert_eq!(code, 0, "{out}");
    assert_eq!(kind, "maven", "{out}");
    assert!(
        out.contains("Tests run: 4, Failures: 0, Errors: 0, Skipped: 0\n"),
        "{out}"
    );
    assert!(
        out.contains("BUILD SUCCESS (Total time: 2.314 s)\n"),
        "{out}"
    );

    let (_, code, kind) = run_fixture(
        &maven_compile.replace("[INFO] 2 errors", "[INFO] 4 errors"),
        1,
    );
    assert_eq!(code, 1);
    assert!(
        matches!(kind.as_str(), "generic" | "plain"),
        "expected fallback summary kind, got {kind}"
    );
}

#[test]
fn dart_analyze_and_flutter_test_end_to_end() {
    let analyze = "\
Analyzing my_app...

   info • Prefer const with constant constructors • lib/main.dart:12:14 • prefer_const_constructors
warning • The value of the local variable 'x' isn't used • lib/main.dart:18:7 • unused_local_variable
  error • Undefined name 'foo' • lib/app.dart:24:10 • undefined_identifier
  error • Undefined name 'bar' • lib/app.dart:25:10 • undefined_identifier
  error • Undefined name 'baz' • lib/app.dart:26:10 • undefined_identifier
  error • Undefined name 'qux' • lib/app.dart:27:10 • undefined_identifier

6 issues found. (ran in 1.8s)
";
    let (out, code, kind) = run_fixture(analyze, 1);
    assert_eq!(code, 1, "{out}");
    assert_eq!(kind, "dart", "{out}");
    assert!(
        out.contains("lib/main.dart\n  12:14 info Prefer const with constant constructors (prefer_const_constructors)\n"),
        "{out}"
    );
    assert!(out.contains("6 issues found. (ran in 1.8s)\n"), "{out}");

    let flutter_pass = "\
00:00 +0: loading test/widget_test.dart
00:00 +0: loading test/math_test.dart
00:01 +0: Counter increments smoke test
00:01 +1: Auth login succeeds
00:01 +2: Math adds numbers
00:01 +3: Math subtracts numbers
00:01 +4: Math multiplies numbers
00:02 +5: Math divides numbers
00:02 +6: All tests passed!
";
    let (out, code, kind) = run_fixture(flutter_pass, 0);
    assert_eq!(code, 0, "{out}");
    assert_eq!(kind, "dart", "{out}");
    assert!(out.contains("+6: All tests passed!\n"), "{out}");

    let flutter_fail = "\
00:00 +0: loading test/widget_test.dart
00:01 +0: Counter increments smoke test
00:01 +1: Math adds numbers
00:01 +1 -1: Math adds numbers [E]
  Expected: <5>
    Actual: <4>

  package:matcher/src/expect/expect.dart 149:31  fail
  test/math_test.dart 14:5                       main.<fn>

00:02 +1 -1: Some tests failed.
";
    let (out, code, kind) = run_fixture(flutter_fail, 1);
    assert_eq!(code, 1, "{out}");
    assert_eq!(kind, "dart", "{out}");
    assert!(
        out.contains(
            "FAIL Math adds numbers (test/math_test.dart:14:5): Expected: <5> | Actual: <4>\n"
        ),
        "{out}"
    );
    assert!(out.contains("+1 -1: Some tests failed.\n"), "{out}");

    let (_, code, kind) = run_fixture(
        &flutter_fail.replace("-1: Some tests failed.", "-2: Some tests failed."),
        1,
    );
    assert_eq!(code, 1);
    assert!(
        matches!(kind.as_str(), "generic" | "plain"),
        "expected fallback summary kind, got {kind}"
    );
}

#[test]
fn short_success_omits_footer_only_when_complete() {
    let (text, status, _) = run_fixture("All checks passed!\n", 0);
    assert_eq!(status, 0);
    assert_eq!(text.trim_end(), "All checks passed!");
    let (text, status, _) = run_fixture("failed\n", 1);
    assert_eq!(status, 1);
    assert!(text.contains("exit: 1"));
    let (text, _, _) = run_fixture("", 0);
    assert!(text.contains("exit: 0"));
}
