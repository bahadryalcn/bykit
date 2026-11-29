use assert_cmd::cargo::cargo_bin_cmd;
use std::io::Write;
use tempfile::tempdir;

const PYTEST_FAILING: &str = "\
============================= test session starts =============================
platform linux -- Python 3.12.1, pytest-8.1.1, pluggy-1.4.0
collected 6 items

tests/test_api.py ..F                                                    [ 50%]
tests/test_db.py .EF                                                     [100%]

=================================== ERRORS ====================================
_________________________ ERROR at setup of test_conn _________________________

    @pytest.fixture
    def conn():
>       raise RuntimeError('database is locked')
E       RuntimeError: database is locked

tests/test_db.py:5: RuntimeError
=================================== FAILURES ===================================
_______________________________ test_login ____________________________________

    def test_login():
>       assert login('bob') == 200
E       AssertionError: login failed for bob
E       assert 403 == 200

tests/test_api.py:14: AssertionError
______________________________ TestRepo.test_save _____________________________

    def test_save(self):
        row = None
>       assert row['id'] == 7
E       TypeError: 'NoneType' object is not subscriptable

tests/test_db.py:30: TypeError
=========================== short test summary info ============================
FAILED tests/test_api.py::test_login - AssertionError: login failed for bob
FAILED tests/test_db.py::TestRepo::test_save - TypeError: 'NoneType' object is no...
ERROR tests/test_db.py::test_conn - RuntimeError: database is locked
============== 2 failed, 3 passed, 1 error in 0.52s ==============================
";

const PYTEST_PASSING: &str = "\
============================= test session starts =============================
collected 3 items

tests/test_api.py ...                                                    [100%]

============================== 3 passed in 0.04s ===============================
";

const PYTEST_COLLECTION_ERROR: &str = "\
============================= test session starts =============================
collected 0 items / 1 error

=================================== ERRORS ====================================
______________________ ERROR collecting tests/test_x.py _______________________
ImportError while importing test module 'tests/test_x.py'.
E   ModuleNotFoundError: No module named 'missing_dep'
=========================== short test summary info ============================
ERROR tests/test_x.py
!!!!!!!!!!!!!!!!!!!! Interrupted: 1 error during collection !!!!!!!!!!!!!!!!!!!!
=============================== 1 error in 0.10s ===============================
";

const PYTEST_MISMATCH: &str = "\
============================= test session starts =============================
collected 4 items

=================================== FAILURES ===================================
_______________________________ test_a ________________________________________
E       AssertionError: boom
=========================== short test summary info ============================
FAILED tests/test_a.py::test_a - AssertionError: boom
======================== 3 failed, 1 passed in 0.10s ==========================
";

const CARGO_FAILING: &str = "\
   Compiling demo v0.1.0 (/work/demo)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.20s
     Running unittests src/lib.rs (target/debug/deps/demo-1a2b3c)

running 3 tests
test math::adds ... ok
test math::halves ... FAILED
test io::reads ... FAILED

failures:

---- math::halves stdout ----

thread 'math::halves' (101) panicked at src/math.rs:12:9:
assertion `left == right` failed: halves wrong
  left: 4
 right: 5
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- io::reads stdout ----

thread 'io::reads' (102) panicked at src/io.rs:30:14:
file missing: NotFound
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    io::reads
    math::halves

test result: FAILED. 1 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

error: test failed, to rerun pass `--lib`
";

const CARGO_BINARIES: &str = "\
     Running unittests src/lib.rs (target/debug/deps/demo-1a2b3c)

running 2 tests
test a ... ok
test b ... ok

test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/api.rs (target/debug/deps/api-4d5e6f)

running 2 tests
test health ... ok
test create ... FAILED

failures:

---- create stdout ----

thread 'create' (7) panicked at tests/api.rs:9:5:
created twice

failures:
    create

test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests demo

running 1 test
test src/lib.rs - double (line 3) ... FAILED

failures:

---- src/lib.rs - double (line 3) stdout ----
Test executable failed (exit status: 101).

failures:
    src/lib.rs - double (line 3)

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s

";

const CARGO_PASSING: &str = "\
running 2 tests
test a ... ok
test b ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 1 test
test c ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
";

const CARGO_COMPILE_ERROR: &str = "\
   Compiling demo v0.1.0 (/work/demo)
error[E0425]: cannot find value `nope` in this scope
 --> src/lib.rs:3:5
  |
3 |     nope
  |     ^^^^ not found in this scope

error: could not compile `demo` (lib test) due to 1 previous error
";

const CARGO_MISMATCH: &str = "\
running 2 tests
test a ... FAILED
test b ... FAILED

failures:

---- a stdout ----

thread 'a' (1) panicked at src/lib.rs:1:1:
only a is listed

failures:
    a

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
";

const CARGO_PANIC_OUTSIDE: &str = "\
running 1 test
test a ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

thread 'main' (1) panicked at src/main.rs:4:5:
harness blew up
error: test failed, to rerun pass `--bin demo`
";

/// Child mode: print one of the logs above and exit with the code it would have had.
const PYTEST_SESSION_A: &str = "\
============================= test session starts =============================
collected 1 item

tests/test_a.py F                                                        [100%]

=================================== FAILURES ===================================
_______________________________ test_alpha ____________________________________
E       AssertionError: alpha broke

=========================== short test summary info ============================
FAILED tests/test_a.py::test_alpha - AssertionError: alpha broke
============================== 1 failed in 0.10s ===============================
";

const PYTEST_SESSION_B_PASS: &str = "\
============================= test session starts =============================
collected 2 items

tests/test_b.py ..                                                       [100%]

============================== 2 passed in 0.05s ===============================
";

const PYTEST_SESSION_B_FAIL: &str = "\
============================= test session starts =============================
collected 2 items

tests/test_b.py F.                                                       [100%]

=================================== FAILURES ===================================
_______________________________ test_beta _____________________________________
E       AssertionError: beta broke

=========================== short test summary info ============================
FAILED tests/test_b.py::test_beta - AssertionError: beta broke
========================= 1 failed, 1 passed in 0.05s ==========================
";

// The failing test's section comes first, so a search across all sections would hand the
// setup error the other test's message.
const PYTEST_CLIPPED: &str = "\
============================= test session starts =============================
collected 2 items

tests/test_a.py .F                                                       [100%]

=================================== FAILURES ===================================
_______________________________ test_a ________________________________________
E       ValueError: bad value for the a test

tests/test_a.py:9: ValueError
=================================== ERRORS ====================================
_________________________ ERROR at setup of test_b ____________________________
E       ValueError: bad value for the b fixture

tests/test_b.py:5: ValueError
=========================== short test summary info ============================
FAILED tests/test_a.py::test_a - ValueError: bad value for...
ERROR tests/test_b.py::test_b - ValueError: bad value for...
=================== 1 failed, 1 passed, 1 error in 0.10s =======================
";

const PYTEST_DUPLICATE_NAMES: &str = "\
============================= test session starts =============================
collected 2 items

tests/m1/test_x.py F                                                     [ 50%]
tests/m2/test_x.py F                                                     [100%]

=================================== FAILURES ===================================
_______________________________ test_x ________________________________________
E       ValueError: first module message

_______________________________ test_x ________________________________________
E       ValueError: second module message

=========================== short test summary info ============================
FAILED tests/m1/test_x.py::test_x - ValueError: first module...
FAILED tests/m2/test_x.py::test_x - ValueError: second modul...
============================== 2 failed in 0.10s ===============================
";

const CARGO_CRASH: &str = "\
     Running unittests src/lib.rs (target/debug/deps/demo-1a2b3c)

running 1 test
test ok_one ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/deep.rs (target/debug/deps/deep-4d5e6f)

running 1 test

thread 'deep' has overflowed its stack
fatal runtime error: stack overflow
error: test failed, to rerun pass `--test deep`

Caused by:
  process didn't exit successfully: `target/debug/deps/deep-4d5e6f` (exit code: 0xc00000fd, STATUS_STACK_OVERFLOW)
";

const CARGO_FAIL_AND_CRASH: &str = "\
     Running unittests src/lib.rs (target/debug/deps/demo-1a2b3c)

running 1 test
test bad_one ... FAILED

failures:

---- bad_one stdout ----

thread 'bad_one' (1) panicked at src/lib.rs:3:5:
plain failure

failures:
    bad_one

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
     Running tests/deep.rs (target/debug/deps/deep-4d5e6f)

running 1 test

thread 'deep' has overflowed its stack
fatal runtime error: stack overflow
error: test failed, to rerun pass `--test deep`
error: 2 targets failed:
    `--lib`
    `--test deep`
";

// The JS fixtures below are trimmed copies of logs captured through `bykit run --all` from
// `tsc 5.9`, `eslint 9.36` (stylish) and `vitest 5.1`, with piped (non-terminal) output.
const TSC_FAILING: &str = "\
src/m1.ts(2,14): error TS2322: Type 'number' is not assignable to type 'string'.
src/m1.ts(3,70): error TS2552: Cannot find name 'undefinedVar1'. Did you mean 'undefined'?
src/m1.ts(5,31): error TS2322: Type 'string' is not assignable to type 'number'.
src/m2.ts(2,14): error TS2322: Type 'number' is not assignable to type 'string'.
src/multi.ts(2,34): error TS2345: Argument of type 'string' is not assignable to parameter of type 'number'.
  Type 'string' is not assignable to type 'number'.
src/multi.ts(3,18): error TS2554: Expected 2 arguments, but got 1.
";

const TSC_MISSING_FILE: &str = "\
src/m1.ts(2,14): error TS2322: Type 'number' is not assignable to type 'string'.
error TS6053: File 'src/gone.ts' not found.
";

const TSC_FOUND_MISMATCH: &str = "\
src/m1.ts(2,14): error TS2322: Type 'number' is not assignable to type 'string'.
src/m2.ts(2,14): error TS2322: Type 'number' is not assignable to type 'string'.
Found 3 errors in 2 files.
";

const TSC_CRASH: &str = "\
error TS5058: The specified path does not exist: 'nope.json'.
";

const ESLINT_FAILING: &str = r"
C:\work\app\src\f1.js
  1:1   error    Unexpected var, use let or const instead         no-var
  3:7   warning  'keep' is never reassigned. Use 'const' instead  prefer-const
  4:29  error    'missing1' is not defined                        no-undef

C:\work\app\src\f2.js
  4:9  error  Expected '===' and instead saw '=='  eqeqeq
  5:1  error  Parsing error: Unexpected token }

✖ 5 problems (4 errors, 1 warning)
  2 errors and 1 warning potentially fixable with the `--fix` option.

";

const ESLINT_WARNINGS: &str = r"
C:\work\app\warn\src\w1.js
  1:5  warning  'a1' is never reassigned. Use 'const' instead  prefer-const
  2:1  warning  Unexpected console statement                   no-console

C:\work\app\warn\src\w2.js
  2:1  warning  Unexpected console statement  no-console

✖ 3 problems (0 errors, 3 warnings)
  0 errors and 1 warning potentially fixable with the `--fix` option.

";

const ESLINT_MISMATCH: &str = r"
C:\work\app\src\f1.js
  1:1  error  Unexpected var, use let or const instead  no-var

✖ 3 problems (3 errors, 0 warnings)

";

const ESLINT_CRASH: &str = "\
ESLint: 9.36.0

TypeError: Key \"rules\": Key \"no-such-rule-zzz\": Could not find \"no-such-rule-zzz\" in plugin \"@\".
    at throwRuleNotFoundError (node_modules/eslint/lib/config/config.js:100:16)
";

const VITEST_FAILING: &str = "
 RUN  v5.1.0 C:/work/app

 ❯ test/a1.test.js (4 tests | 2 failed) 10ms
   ❯ suite1 (4)
     × compares strings 1 4ms
     × deep equal 1 3ms
 ❯ test/thrown.test.js (2 tests | 1 failed | 1 skipped) 4ms
   × throws in test 3ms

⎯⎯⎯⎯⎯⎯ Failed Tests 3 ⎯⎯⎯⎯⎯⎯⎯

 FAIL  test/a1.test.js > suite1 > compares strings 1
AssertionError: expected 'abc1' to be 'abd1' // Object.is equality

Expected: \"abd1\"
Received: \"abc1\"

 ❯ test/a1.test.js:3:53
      1| describe(\"suite1\", () => {
      3|   test(\"compares strings 1\", () => { expect(\"abc1\").toBe(\"abd1\"); });
       |                                                     ^

⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯[1/3]⎯

 FAIL  test/a1.test.js > suite1 > deep equal 1
AssertionError: expected { a: 1, b: [ 1, 2, 3 ] } to deeply equal { a: 1, b: [ 1, 2, 4 ] }

- Expected
+ Received

  {
    \"a\": 1,
  }

 ❯ test/a1.test.js:4:63

⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯[2/3]⎯

 FAIL  test/thrown.test.js > throws in test
Error: kaboom here
 ❯ test/thrown.test.js:1:38
      1| test(\"throws in test\", () => { throw new Error(\"kaboom here\"); });

⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯[3/3]⎯


 Test Files  2 failed | 1 passed (3)
      Tests  3 failed | 12 passed | 1 skipped (16)
   Start at  02:48:51
   Duration  971ms (worker 42%, tests 25%, import 23%, transform 9%, environment 1%)

";

const VITEST_PASSING: &str = "
 RUN  v5.1.0 C:/work/app


 Test Files  1 passed (1)
      Tests  2 passed (2)
   Start at  02:48:56
   Duration  273ms (import 39%, transform 28%, worker 26%, tests 6%)

";

const VITEST_MISMATCH: &str = "
 RUN  v5.1.0 C:/work/app

⎯⎯⎯⎯⎯⎯ Failed Tests 3 ⎯⎯⎯⎯⎯⎯⎯

 FAIL  test/a.test.js > one
AssertionError: nope

 ❯ test/a.test.js:3:5

⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯[1/3]⎯


 Test Files  1 failed (1)
      Tests  3 failed | 1 passed (4)
   Start at  02:48:56
   Duration  273ms

";

const VITEST_CRASH: &str = "
 RUN  v5.1.0 C:/work/app

 ❯ a.test.js (0 test)

⎯⎯⎯⎯⎯⎯ Failed Suites 1 ⎯⎯⎯⎯⎯⎯⎯

 FAIL  a.test.js [ a.test.js ]
Error: Cannot find module './missing.js' imported from C:/work/app/a.test.js
 ❯ a.test.js:1:1

⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯[1/1]⎯


 Test Files  1 failed (1)
      Tests  no tests
   Start at  02:48:58
   Duration  355ms

";

#[test]
fn runner_fixture() {
    let Ok(mode) = std::env::var("BYKIT_RUNNER_CHILD") else {
        return;
    };
    let (text, code) = match mode.as_str() {
        "pytest" => (PYTEST_FAILING.to_owned(), 1),
        "pytest-pass" => (PYTEST_PASSING.to_owned(), 0),
        "pytest-collection" => (PYTEST_COLLECTION_ERROR.to_owned(), 2),
        "pytest-mismatch" => (PYTEST_MISMATCH.to_owned(), 1),
        "cargo" => (CARGO_FAILING.to_owned(), 101),
        "cargo-binaries" => (CARGO_BINARIES.to_owned(), 101),
        "cargo-pass" => (CARGO_PASSING.to_owned(), 0),
        "cargo-pass-warn" => (
            format!(
                "warning: unused variable: `x`
{CARGO_PASSING}"
            ),
            0,
        ),
        "pytest-two-pass" => (format!("{PYTEST_SESSION_A}{PYTEST_SESSION_B_PASS}"), 0),
        "pytest-two-fail" => (format!("{PYTEST_SESSION_A}{PYTEST_SESSION_B_FAIL}"), 1),
        "pytest-clipped" => (PYTEST_CLIPPED.to_owned(), 1),
        "pytest-duplicates" => (PYTEST_DUPLICATE_NAMES.to_owned(), 1),
        "pytest-pass-warn" => (
            PYTEST_PASSING.replace(
                "\n====",
                "\n=== warnings summary ===\ntests/test_api.py:3: DeprecationWarning: old api\n====",
            ),
            0,
        ),
        "pytest-pass-trailer" => (
            format!("{PYTEST_PASSING}deploy: uploading artifacts\n"),
            0,
        ),
        "cargo-crash" => (CARGO_CRASH.to_owned(), 101),
        "cargo-fail-crash" => (CARGO_FAIL_AND_CRASH.to_owned(), 101),
        "cargo-compile" => (CARGO_COMPILE_ERROR.to_owned(), 101),
        "cargo-mismatch" => (CARGO_MISMATCH.to_owned(), 101),
        "cargo-outside" => (CARGO_PANIC_OUTSIDE.to_owned(), 101),
        "pytest-many" => {
            let mut text = String::from("=== short test summary info ===\n");
            for i in 0..300 {
                text.push_str(&format!(
                    "FAILED tests/test_many.py::test_case_{i} - AssertionError: wrong value {i}\n"
                ));
            }
            text.push_str("=== 300 failed, 5 passed in 1.00s ===\n");
            (text, 1)
        }
        "cargo-many" => {
            let mut text = String::from("running 300 tests\nfailures:\n");
            for i in 0..300 {
                text.push_str(&format!(
                    "\n---- t::case_{i} stdout ----\n\nthread 't::case_{i}' (1) panicked at src/lib.rs:1:1:\nwrong value {i}\n"
                ));
            }
            text.push_str("\nfailures:\n");
            for i in 0..300 {
                text.push_str(&format!("    t::case_{i}\n"));
            }
            text.push_str("\ntest result: FAILED. 0 passed; 300 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s\n");
            (text, 101)
        }
        _ => return,
    };
    let mut out = std::io::stdout();
    out.write_all(text.as_bytes()).unwrap();
    out.flush().unwrap();
    std::process::exit(code);
}

/// `bykit run` on the fixture, returning (stdout, stderr, exit code); failures print on stderr.
fn run(mode: &str, extra: &[&str]) -> (String, String, i32) {
    let home = tempdir().unwrap();
    let output = cargo_bin_cmd!("bykit")
        .current_dir(home.path())
        .env("APPDATA", home.path())
        .env("LOCALAPPDATA", home.path())
        .env("XDG_STATE_HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("HOME", home.path())
        .env("BYKIT_RUNNER_CHILD", mode)
        .arg("run")
        .args(extra)
        .arg("--")
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", "runner_fixture", "--nocapture"])
        .output()
        .unwrap();
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
        output.status.code().unwrap(),
    )
}

/// The tsc/eslint/vitest logs. They must not carry the libtest harness's own `running 1 test`
/// line (those summaries reject stray output), so they are printed by a script, not by the
/// fixture child above.
fn js_log(mode: &str) -> Option<(String, i32)> {
    Some(match mode {
        "tsc" => (TSC_FAILING.to_owned(), 2),
        "tsc-missing-file" => (TSC_MISSING_FILE.to_owned(), 2),
        "tsc-found-mismatch" => (TSC_FOUND_MISMATCH.to_owned(), 2),
        "tsc-crash" => (TSC_CRASH.to_owned(), 1),
        "tsc-trailer" => (format!("{TSC_FAILING}deploy: skipped\n"), 2),
        "eslint" => (ESLINT_FAILING.to_owned(), 1),
        "eslint-warnings" => (ESLINT_WARNINGS.to_owned(), 0),
        "eslint-mismatch" => (ESLINT_MISMATCH.to_owned(), 1),
        "eslint-crash" => (ESLINT_CRASH.to_owned(), 2),
        "eslint-stray" => (format!("{ESLINT_WARNINGS}deploy: skipped\n"), 0),
        "tsc-foreign-error" => (
            format!("{TSC_FAILING}  Error: ENOSPC: no space left on device\n"),
            2,
        ),
        "tsc-stack-frame" => (
            format!("{TSC_FAILING}  at Object.<anonymous> (/work/build.js:10:5)\n"),
            2,
        ),
        "tsc-long-chain" => {
            let mut text = String::from(
                "src/m.ts(1,1): error TS2322: Type 'A' is not assignable to type 'B'.\n",
            );
            for depth in 0..12 {
                text.push_str(&format!("  Types of property 'p{depth}' are incompatible.\n"));
            }
            (text, 2)
        }
        "tsc-clipped-chain" => (
            format!(
                "src/m.ts(1,1): error TS2322: Type '{}' is not assignable to type 'B'.\n  Type '{}' is missing.\n",
                "A".repeat(150),
                "C".repeat(150)
            ),
            2,
        ),
        "vitest-trailer" => (format!("{VITEST_FAILING}  Error: worker crashed\n"), 1),
        "vitest-stray-in-section" => (
            VITEST_FAILING.replacen(
                "\n\n Test Files",
                "\n\nError: other tool failed\n\n Test Files",
                1,
            ),
            1,
        ),
        "vitest" => (VITEST_FAILING.to_owned(), 1),
        "vitest-pass" => (VITEST_PASSING.to_owned(), 0),
        "vitest-mismatch" => (VITEST_MISMATCH.to_owned(), 1),
        "vitest-crash" => (VITEST_CRASH.to_owned(), 1),
        _ => return None,
    })
}

/// `bykit run` on a script that prints `text` and exits with `code`.
fn run_script(text: &str, code: i32) -> (String, i32) {
    let home = tempdir().unwrap();
    std::fs::write(home.path().join("log.txt"), text).unwrap();
    let (script, args): (std::path::PathBuf, Vec<String>) = if cfg!(windows) {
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
        (
            std::path::PathBuf::from("sh"),
            vec![script.display().to_string()],
        )
    };
    let mut command = cargo_bin_cmd!("bykit");
    command
        .current_dir(home.path())
        .env("APPDATA", home.path())
        .env("LOCALAPPDATA", home.path())
        .env("XDG_STATE_HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("HOME", home.path())
        .args(["run", "--"])
        .arg(&script)
        .args(args);
    let output = command.output().unwrap();
    (
        format!(
            "{}{}",
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap()
        ),
        output.status.code().unwrap(),
    )
}

fn shown(mode: &str) -> (String, i32) {
    if let Some((text, code)) = js_log(mode) {
        return run_script(&text, code);
    }
    let (out, err, code) = run(mode, &[]);
    (format!("{out}{err}"), code)
}

#[test]
fn pytest_failures_and_errors_get_ids_reasons_and_totals() {
    let (text, code) = shown("pytest");
    assert_eq!(code, 1, "{text}");
    for fact in [
        "FAILED tests/test_api.py::test_login - AssertionError: login failed for bob",
        // pytest clipped this reason; the `E` line has the whole message.
        "FAILED tests/test_db.py::TestRepo::test_save - TypeError: 'NoneType' object is not subscriptable",
        "ERROR tests/test_db.py::test_conn - RuntimeError: database is locked",
        "2 failed, 3 passed, 1 error in 0.52s",
        "log: ",
        "exit: 1",
    ] {
        assert!(text.contains(fact), "missing {fact:?}: {text}");
    }
    assert!(!text.contains("test session starts"), "{text}");
    assert!(!text.contains("platform linux"), "{text}");
    assert!(!text.contains("def test_login"), "{text}");
}

#[test]
fn passing_pytest_prints_only_totals_and_footer() {
    let (text, code) = shown("pytest-pass");
    assert_eq!(code, 0);
    // The libtest harness running this fixture adds its own "running 1 test" line, so the log is
    // not pure pytest chatter and keeps the generic path; the pure collapse is unit-tested in
    // `src/runners.rs`.
    assert!(text.contains("3 passed in 0.04s"), "{text}");
    assert!(text.trim_end().ends_with("exit: 0"), "{text}");
}

#[test]
fn pytest_collection_error_falls_back_to_generic_output() {
    let (text, code) = shown("pytest-collection");
    assert_eq!(code, 2);
    assert!(text.contains("ModuleNotFoundError"), "{text}");
    assert!(text.contains("1 error in 0.10s"), "{text}");
}

#[test]
fn pytest_count_mismatch_falls_back_to_generic_output() {
    let (text, _) = shown("pytest-mismatch");
    // The generic path keeps the exception line and the summary; the runner path would have
    // claimed only one of three failures.
    assert!(text.contains("E       AssertionError: boom"), "{text}");
    assert!(text.contains("3 failed, 1 passed"), "{text}");
}

#[test]
fn cargo_failures_show_panic_message_left_right_and_totals() {
    let (text, code) = shown("cargo");
    assert_eq!(code, 101, "{text}");
    for fact in [
        "FAILED math::halves: assertion `left == right` failed: halves wrong | left: 4 | right: 5",
        "FAILED io::reads: file missing: NotFound",
        "test result: FAILED. 1 passed; 2 failed; 0 ignored",
        "error: test failed, to rerun pass `--lib`",
        "exit: 101",
    ] {
        assert!(text.contains(fact), "missing {fact:?}: {text}");
    }
    assert!(!text.contains("Compiling demo"), "{text}");
    assert!(!text.contains("RUST_BACKTRACE"), "{text}");
}

#[test]
fn cargo_sums_every_test_binary_and_doctest() {
    let (text, _) = shown("cargo-binaries");
    assert!(
        text.contains("test result: FAILED. 3 passed; 2 failed; 1 ignored (3 test binaries)"),
        "{text}"
    );
    assert!(text.contains("FAILED create: created twice"), "{text}");
    assert!(
        text.contains(
            "FAILED src/lib.rs - double (line 3): Test executable failed (exit status: 101)."
        ),
        "{text}"
    );
}

#[test]
fn passing_cargo_prints_only_the_summed_totals() {
    let (text, code) = shown("cargo-pass");
    assert_eq!(code, 0);
    assert!(
        text.starts_with("test result: ok. 3 passed; 0 failed; 0 ignored (2 test binaries)\nlog: "),
        "{text}"
    );
}

#[test]
fn cargo_compile_error_falls_back_to_generic_output() {
    let (text, code) = shown("cargo-compile");
    assert_eq!(code, 101);
    assert!(
        text.contains("error[E0425]: cannot find value `nope`"),
        "{text}"
    );
    assert!(text.contains("could not compile `demo`"), "{text}");
}

#[test]
fn cargo_count_mismatch_falls_back_to_generic_output() {
    let (text, _) = shown("cargo-mismatch");
    // Generic output keeps the panic line; both failures are named by the test lines.
    assert!(text.contains("test b ... FAILED"), "{text}");
    assert!(text.contains("2 failed"), "{text}");
}

#[test]
fn cargo_panic_outside_a_test_falls_back_to_generic_output() {
    let (text, _) = shown("cargo-outside");
    assert!(text.contains("harness blew up"), "{text}");
}

#[test]
fn hundreds_of_failures_fold_to_the_budget_and_say_how_many_remain() {
    for (mode, first, last_total) in [
        (
            "pytest-many",
            "FAILED tests/test_many.py::test_case_0 - AssertionError: wrong value 0",
            "300 failed, 5 passed in 1.00s",
        ),
        (
            "cargo-many",
            "FAILED t::case_0: wrong value 0",
            "test result: FAILED. 0 passed; 300 failed; 0 ignored",
        ),
    ] {
        let (out, err, _) = run(mode, &["--budget", "2000"]);
        let text = format!("{out}{err}");
        assert!(text.contains(first), "{mode}: {text}");
        assert!(text.contains(last_total), "{mode}: {text}");
        assert!(text.contains(" more "), "{mode}: {text}");
        assert!(text.contains("in the log"), "{mode}: {text}");
        assert!(text.chars().count() < 2600, "{mode}: {}", text.len());
        assert!(!text.contains("case_299"), "{mode}: {text}");
    }
}

#[test]
fn all_flag_still_prints_the_whole_log() {
    let (out, err, _) = run("pytest", &["--all"]);
    let text = format!("{out}{err}");
    assert!(text.contains("test session starts"), "{text}");
    assert!(text.contains("def test_login"), "{text}");
}

#[test]
fn passing_cargo_with_stray_output_keeps_it() {
    let (text, code) = shown("cargo-pass-warn");
    assert_eq!(code, 0);
    // Generic path: the totals are not the whole answer.
    assert!(text.contains("running 1 test"), "{text}");
}

#[test]
fn failed_pytest_session_is_not_hidden_by_a_later_passing_one() {
    let (text, code) = shown("pytest-two-pass");
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("alpha broke"), "{text}");
    assert!(text.contains("1 failed in 0.10s"), "{text}");
}

#[test]
fn two_pytest_sessions_are_never_matched_against_one_count() {
    // Both sessions fail once, so the last session's count equals the first session's list.
    let (text, code) = shown("pytest-two-fail");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("alpha broke"), "{text}");
    assert!(text.contains("beta broke"), "{text}");
}

#[test]
fn crashed_cargo_test_binary_is_not_hidden() {
    let (text, code) = shown("cargo-crash");
    assert_eq!(code, 101, "{text}");
    assert!(text.contains("STATUS_STACK_OVERFLOW"), "{text}");
    assert!(text.contains("overflowed its stack"), "{text}");
}

#[test]
fn cargo_failure_plus_crash_takes_the_generic_path() {
    let (text, _) = shown("cargo-fail-crash");
    assert!(text.contains("2 targets failed"), "{text}");
    assert!(text.contains("overflowed its stack"), "{text}");
}

#[test]
fn clipped_reasons_come_only_from_the_tests_own_section() {
    let (text, _) = shown("pytest-clipped");
    assert!(
        text.contains("FAILED tests/test_a.py::test_a - ValueError: bad value for the a test"),
        "{text}"
    );
    assert!(
        text.contains("ERROR tests/test_b.py::test_b - ValueError: bad value for the b fixture"),
        "{text}"
    );
}

#[test]
fn duplicate_test_names_keep_the_clipped_reason() {
    let (text, _) = shown("pytest-duplicates");
    assert!(
        text.contains("FAILED tests/m1/test_x.py::test_x - ValueError: first module..."),
        "{text}"
    );
    assert!(
        text.contains("FAILED tests/m2/test_x.py::test_x - ValueError: second modul..."),
        "{text}"
    );
    assert!(!text.contains("first module message"), "{text}");
}

#[test]
fn passing_pytest_with_warnings_keeps_them() {
    let (text, code) = shown("pytest-pass-warn");
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("DeprecationWarning: old api"), "{text}");
}

#[test]
fn passing_pytest_keeps_output_after_the_totals() {
    let (text, code) = shown("pytest-pass-trailer");
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("deploy: uploading artifacts"), "{text}");
}

#[test]
fn tsc_errors_across_files_are_grouped_with_every_message() {
    let (text, code) = shown("tsc");
    assert_eq!(code, 2, "{text}");
    for fact in [
        "src/m1.ts\n  (2,14) TS2322 Type 'number' is not assignable to type 'string'.\n  (3,70) TS2552 Cannot find name 'undefinedVar1'. Did you mean 'undefined'?\n  (5,31) TS2322 Type 'string' is not assignable to type 'number'.\nsrc/m2.ts\n  (2,14) TS2322",
        "src/multi.ts\n  (2,34) TS2345 Argument of type 'string' is not assignable to parameter of type 'number'. | Type 'string' is not assignable to type 'number'.\n  (3,18) TS2554 Expected 2 arguments, but got 1.",
        "tsc: 6 errors in 3 files",
        "exit: 2",
    ] {
        assert!(text.contains(fact), "missing {fact:?}: {text}");
    }
    assert!(!text.contains("error TS2322"), "{text}");
}

#[test]
fn tsc_with_a_file_less_error_takes_the_generic_path() {
    let (text, code) = shown("tsc-missing-file");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("error TS2322"), "{text}");
    assert!(
        text.contains("error TS6053: File 'src/gone.ts' not found."),
        "{text}"
    );
}

#[test]
fn tsc_found_count_that_differs_from_the_diagnostics_falls_back() {
    let (text, _) = shown("tsc-found-mismatch");
    assert!(text.contains("Found 3 errors in 2 files."), "{text}");
    assert!(text.contains("error TS2322"), "{text}");
}

#[test]
fn tsc_crash_and_stray_output_fall_back() {
    let (text, code) = shown("tsc-crash");
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("error TS5058: The specified path does not exist"),
        "{text}"
    );
    let (text, _) = shown("tsc-trailer");
    assert!(text.contains("deploy: skipped"), "{text}");
    assert!(text.contains("error TS2322"), "{text}");
}

#[test]
fn tsc_only_real_message_chains_continue_a_diagnostic() {
    // Another tool's indented error or a stack frame is never swallowed as a continuation.
    let (text, _) = shown("tsc-foreign-error");
    assert!(text.contains("ENOSPC: no space left on device"), "{text}");
    let (text, _) = shown("tsc-stack-frame");
    assert!(text.contains("at Object.<anonymous>"), "{text}");
    // A runaway chain and a chain that would be clipped fall back, losing nothing.
    let (text, _) = shown("tsc-long-chain");
    assert!(text.contains("Types of property 'p11'"), "{text}");
    let (text, _) = shown("tsc-clipped-chain");
    assert!(text.contains(&"C".repeat(150)), "{text}");
    // A genuine chain is still summarized.
    let (text, _) = shown("tsc");
    assert!(text.contains("tsc: 6 errors in 3 files"), "{text}");
}

#[test]
fn vitest_stray_output_around_a_matching_failure_falls_back() {
    let (text, code) = shown("vitest-trailer");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Error: worker crashed"), "{text}");
    let (text, _) = shown("vitest-stray-in-section");
    assert!(text.contains("Error: other tool failed"), "{text}");
}

#[test]
fn eslint_problems_group_under_their_file_with_the_tools_totals() {
    let (text, code) = shown("eslint");
    assert_eq!(code, 1, "{text}");
    for fact in [
        "C:\\work\\app\\src\\f1.js\n  1:1 error Unexpected var, use let or const instead (no-var)\n  3:7 warning 'keep' is never reassigned. Use 'const' instead (prefer-const)\n  4:29 error 'missing1' is not defined (no-undef)\nC:\\work\\app\\src\\f2.js\n  4:9 error Expected '===' and instead saw '==' (eqeqeq)\n  5:1 error Parsing error: Unexpected token }",
        "✖ 5 problems (4 errors, 1 warning)",
        "2 errors and 1 warning potentially fixable with the `--fix` option.",
        "exit: 1",
    ] {
        assert!(text.contains(fact), "missing {fact:?}: {text}");
    }
    assert!(!text.contains("no-var  "), "{text}");
}

#[test]
fn eslint_warnings_only_run_lists_every_warning() {
    let (text, code) = shown("eslint-warnings");
    assert_eq!(code, 0, "{text}");
    for fact in [
        "  1:5 warning 'a1' is never reassigned. Use 'const' instead (prefer-const)",
        "  2:1 warning Unexpected console statement (no-console)",
        "C:\\work\\app\\warn\\src\\w2.js",
        "✖ 3 problems (0 errors, 3 warnings)",
        "exit: 0",
    ] {
        assert!(text.contains(fact), "missing {fact:?}: {text}");
    }
    assert_eq!(text.matches("no-console").count(), 2, "{text}");
}

#[test]
fn eslint_count_mismatch_crash_and_stray_output_fall_back() {
    let (text, _) = shown("eslint-mismatch");
    assert!(text.contains("3 problems (3 errors, 0 warnings)"), "{text}");
    assert!(text.contains("no-var"), "{text}");
    let (text, code) = shown("eslint-crash");
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("Could not find \"no-such-rule-zzz\""),
        "{text}"
    );
    let (text, _) = shown("eslint-stray");
    assert!(text.contains("deploy: skipped"), "{text}");
    assert!(
        text.contains("Unexpected console statement  no-console"),
        "{text}"
    );
}

#[test]
fn vitest_failures_show_id_location_and_message_then_the_totals() {
    let (text, code) = shown("vitest");
    assert_eq!(code, 1, "{text}");
    for fact in [
        "FAIL test/a1.test.js > suite1 > compares strings 1 (3:53): AssertionError: expected 'abc1' to be 'abd1' // Object.is equality",
        "FAIL test/a1.test.js > suite1 > deep equal 1 (4:63): AssertionError: expected { a: 1, b: [ 1, 2, 3 ] } to deeply equal { a: 1, b: [ 1, 2, 4 ] }",
        "FAIL test/thrown.test.js > throws in test (1:38): Error: kaboom here",
        "Test Files  2 failed | 1 passed (3)",
        "Tests  3 failed | 12 passed | 1 skipped (16)",
        "exit: 1",
    ] {
        assert!(text.contains(fact), "missing {fact:?}: {text}");
    }
    assert!(!text.contains("Received:"), "{text}");
    assert!(!text.contains("Duration"), "{text}");
}

#[test]
fn passing_vitest_keeps_its_totals() {
    // The libtest harness adds its own lines, so this takes the generic path; the pure collapse
    // is unit-tested in `src/runners.rs`.
    let (text, code) = shown("vitest-pass");
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("Tests  2 passed (2)"), "{text}");
}

#[test]
fn vitest_count_mismatch_and_failed_suites_fall_back() {
    let (text, _) = shown("vitest-mismatch");
    assert!(text.contains("AssertionError: nope"), "{text}");
    assert!(text.contains("3 failed | 1 passed (4)"), "{text}");
    assert!(text.contains("Failed Tests 3"), "{text}");
    let (text, code) = shown("vitest-crash");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Cannot find module './missing.js'"), "{text}");
    assert!(text.contains("Failed Suites 1"), "{text}");
}
