use assert_cmd::cargo::cargo_bin_cmd;
use tempfile::tempdir;

/// Runs this test binary again as the child of `bykit run`, printing the log for `mode`.
fn run(mode: &str) -> String {
    let home = tempdir().unwrap();
    let output = cargo_bin_cmd!("bykit")
        .current_dir(home.path())
        .env("APPDATA", home.path())
        .env("LOCALAPPDATA", home.path())
        .env("XDG_STATE_HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("HOME", home.path())
        .env("BYKIT_PYTEST_CHILD", mode)
        .args(["run", "--"])
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", "pytest_fixture", "--nocapture"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn pytest_fixture() {
    let Ok(mode) = std::env::var("BYKIT_PYTEST_CHILD") else {
        return;
    };
    match mode.as_str() {
        "pytest" => {
            println!(
                "============================= test session starts ============================="
            );
            println!("collected 300 items\n");
            println!(
                "test_suite.py .......................................................... [ 19%]"
            );
            println!(
                "................F....................................................... [ 43%]"
            );
            println!(
                "...................F.................................................... [ 67%]"
            );
            println!(
                "......................F................................................. [ 91%]"
            );
            println!(
                "..........................                                               [100%]\n"
            );
            println!(
                "================================== FAILURES ==================================="
            );
            println!(
                "________________________________ test_case_75 _________________________________\n"
            );
            println!("    def test_case_75():");
            println!(">       assert 75 + 1 == 77, 'off by one in case 75'");
            println!("E       AssertionError: off by one in case 75");
            println!("E       assert (75 + 1) == 77\n");
            println!("test_suite.py:224: AssertionError");
            println!(
                "________________________________ test_case_150 ________________________________\n"
            );
            println!("    def test_case_150():");
            println!("        user = None");
            println!(">       assert user['id'] == 7");
            println!("               ^^^^^^^^^^");
            println!("E       TypeError: 'NoneType' object is not subscriptable\n");
            println!("test_suite.py:450: TypeError");
            println!(
                "________________________________ test_case_225 ________________________________\n"
            );
            println!("    def test_case_225():");
            println!(">       raise TimeoutError('upstream timed out after 5000 ms')");
            println!("E       TimeoutError: upstream timed out after 5000 ms\n");
            println!("test_suite.py:675: TimeoutError");
            println!(
                "=========================== short test summary info ==========================="
            );
            println!("FAILED test_suite.py::test_case_75 - AssertionError: off by one in case 75");
            println!(
                "FAILED test_suite.py::test_case_150 - TypeError: 'NoneType' object is not sub..."
            );
            println!(
                "FAILED test_suite.py::test_case_225 - TimeoutError: upstream timed out after ..."
            );
            println!(
                "======================== 3 failed, 297 passed in 0.40s ========================"
            );
        }
        "noisy" => {
            for index in 0..400 {
                println!("INFO worker {index} recovered from ConnectionError, retrying");
                println!("DEBUG cache miss handled as KeyError for key user:{index}");
                println!("E   note: retry policy for TimeoutError is {index} attempts");
                println!("Estimated {index} rows; ValueError checks enabled");
            }
            println!("E       ValueError: bad config value 'mode=fast'");
            for index in 0..400 {
                println!("INFO shard {index} saw no OSError");
            }
        }
        _ => {}
    }
    // Keep the child's own libtest trailer away from the facts under test.
    for index in 0..10 {
        println!("teardown {index}");
    }
}

#[test]
fn run_keeps_pytest_exception_lines() {
    let text = run("pytest");
    for fact in [
        "test_case_75",
        "test_case_150",
        "test_case_225",
        "off by one in case",
        "TypeError: 'NoneType' object is not subscriptable",
        "upstream timed out after 5000 ms",
        "3 failed",
    ] {
        assert!(text.contains(fact), "missing {fact:?}: {text}");
    }
}

#[test]
fn run_keeps_incidental_exception_names_out_of_hits() {
    let text = run("noisy");
    assert!(
        text.contains("E       ValueError: bad config value 'mode=fast'"),
        "{text}"
    );
    // Mid-line exception names are no hits; at most a couple show as context of the one hit.
    assert!(text.matches("ConnectionError").count() <= 2, "{text}");
    assert!(
        text.matches("retry policy for TimeoutError").count() <= 2,
        "{text}"
    );
    assert!(text.matches("OSError").count() <= 6, "{text}");
    assert!(text.len() < 1500, "{}: {text}", text.len());
}
