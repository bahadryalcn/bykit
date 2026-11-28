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

fn shown(mode: &str) -> (String, i32) {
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
