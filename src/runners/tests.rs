use super::{mask, mask_output, mask_tokens, may_hold_credentials, path_token, secret_name};

/// The text of the summary, without its kind, for a log line of 18 tokens (`TYPICAL_LOG_LINE`
/// in `process`).
fn summarize(text: &str, code: i32, limit: usize) -> Option<String> {
    super::summarize(text, code, limit, 18).map(|summary| summary.text)
}

const CLEAN: &str = "\
============================= test session starts =============================
platform linux -- Python 3.12.1, pytest-8.1.1, pluggy-1.4.0
rootdir: /work
collected 3 items

tests/test_api.py ...                                                    [100%]

============================== 3 passed in 0.04s ===============================
";

#[test]
fn clean_pytest_run_collapses_to_totals() {
    assert_eq!(
        summarize(CLEAN, 0, 4000).as_deref(),
        Some("3 passed in 0.04s\n")
    );
}

#[test]
fn clean_pytest_run_with_other_lines_does_not_collapse() {
    let warned = CLEAN.replace(
        "\n====",
        "\n=== warnings summary ===\nx.py:1: DeprecationWarning: old\n====",
    );
    assert_eq!(summarize(&warned, 0, 4000), None);
    assert_eq!(summarize(&format!("{CLEAN}deploy done\n"), 0, 4000), None);
    assert_eq!(summarize(CLEAN, 1, 4000), None);
}

#[test]
fn pytest_totals_above_the_short_summary_take_the_generic_path() {
    let log = "=== 1 failed in 0.04s ===
=== short test summary info ===
FAILED a.py::b
";
    assert_eq!(summarize(log, 1, 4000), None);
}

const VITEST_CLEAN: &str = "\n RUN  v5.1.0 /work/app\n\n\n Test Files  1 passed (1)\n      Tests  2 passed (2)\n   Start at  02:48:56\n   Duration  273ms (import 39%)\n";

#[test]
fn clean_vitest_run_collapses_to_totals() {
    assert_eq!(
        summarize(VITEST_CLEAN, 0, 4000).as_deref(),
        Some("Test Files  1 passed (1)\nTests  2 passed (2)\n")
    );
    // Colour codes do not hide the shape.
    let coloured = VITEST_CLEAN.replace("RUN", "\u{1b}[7m RUN \u{1b}[0m");
    assert!(summarize(&coloured, 0, 4000).is_some());
}

#[test]
fn clean_vitest_run_with_other_output_does_not_collapse() {
    let printed = VITEST_CLEAN.replace("\n\n Test", "\nstdout | a.test.js\nhello\n\n Test");
    assert_eq!(summarize(&printed, 0, 4000), None);
    assert_eq!(summarize(&format!("{VITEST_CLEAN}deploy\n"), 0, 4000), None);
    assert_eq!(summarize(VITEST_CLEAN, 1, 4000), None);
}

#[test]
fn paths_are_made_relative_only_inside_the_base() {
    use super::relative_to;
    use std::path::Path;
    let base = Path::new(if cfg!(windows) {
        r"C:\work\app"
    } else {
        "/work/app"
    });
    let inside = if cfg!(windows) {
        r"C:\work\app\src\a.js"
    } else {
        "/work/app/src/a.js"
    };
    assert_eq!(
        relative_to(inside, base),
        if cfg!(windows) {
            r"src\a.js"
        } else {
            "src/a.js"
        }
    );
    // go prints forward slashes on Windows too.
    if cfg!(windows) {
        assert_eq!(relative_to("c:/work/app/x/y.go:3", base), "x/y.go:3");
    }
    // A sibling that only shares the prefix, the base itself and outside paths stay as they are.
    for path in [
        "/work/application/a.js",
        "/work/app",
        "/other/a.js",
        r"C:\work\apps\a.js",
    ] {
        assert_eq!(relative_to(path, base), path);
    }
}

#[test]
fn empty_tsc_and_eslint_logs_have_nothing_to_summarize() {
    assert_eq!(summarize("", 0, 4000), None);
    assert_eq!(summarize("\n", 0, 4000), None);
}

#[test]
fn tsc_summary_needs_a_failing_exit_and_only_diagnostics() {
    let log = "a.ts(1,2): error TS2322: bad\n".repeat(4);
    assert!(summarize(&log, 2, 4000).is_some());
    assert_eq!(summarize(&log, 0, 4000), None);
    assert_eq!(summarize(&format!("{log}note\n"), 2, 4000), None);
    // A continuation line with nothing above it is not a tsc log.
    assert_eq!(summarize("  detail\n", 2, 4000), None);
}

#[test]
fn a_summary_longer_than_a_short_log_is_not_used() {
    let summary = |log: &str| super::summarize(log, 2, 4000, 18);
    // A short pytest log costs fewer tokens than its summary with the `log:` line.
    let pytest = include_str!("../../tests/fixtures/run/pytest9-quiet-tb-no.log");
    assert!(super::summarize(pytest, 1, 4000, 18).is_none());
    // One tsc error: the row without `error` and the brackets is shorter, and whole.
    let found = summary("a.ts(1,2): error TS2322: bad\n").unwrap();
    assert_eq!(found.text, "a.ts:1:2 TS2322 bad\n");
    assert!(found.whole);
    // Four in one file: the summary is shorter and says all that the log does.
    let found = summary(&"a.ts(1,2): error TS2322: bad\n".repeat(4)).unwrap();
    assert!(found.whole, "{}", found.text);
    assert!(
        found.text.ends_with("\ntsc: 4 errors in 1 file\n"),
        "{}",
        found.text
    );
    // Up to eight files with one error each need no line that counts them.
    let rows = |n: usize| -> String {
        (0..n)
            .map(|i| format!("a{i}.ts(1,2): error TS2322: bad\n"))
            .collect()
    };
    let found = summary(&rows(8)).unwrap();
    assert!(found.whole, "{}", found.text);
    assert!(
        found.text.ends_with("a7.ts:1:2 TS2322 bad\n"),
        "{}",
        found.text
    );
    let found = summary(&rows(9)).unwrap();
    assert!(
        found.text.ends_with("\ntsc: 9 errors in 9 files\n"),
        "{}",
        found.text
    );
    // A row that is cut is not whole.
    let long = format!("a.ts(1,2): error TS2322: {}\n", "x".repeat(300));
    assert!(!summary(&long.repeat(4)).unwrap().whole);
    // Past the last lines, the generic output may leave out a warning: the summary stays even
    // when it is longer than those lines.
    let rows: String = (1..=9)
        .map(|i| format!("  {i}:1  warning  Unexpected console statement  no-console\n"))
        .collect();
    let log = format!("/w/a.js\n{rows}\n✖ 9 problems (0 errors, 9 warnings)\n");
    let found = super::summarize(&log, 0, 4000, 60).unwrap();
    assert!(found.text.contains("  1:1 warning "), "{}", found.text);
}

#[test]
fn only_script_lines_are_wrapper_lines() {
    let wrapper = |lines: &[&str]| super::has_wrapper_lines(lines);
    // pytest prints the failing source line after `> `.
    assert!(!wrapper(&[
        ">       assert inc(3) == 5",
        "E       assert 4 == 5"
    ]));
    assert!(wrapper(&["> demo@1.0.0 test", "> jest"]));
    assert!(wrapper(&["> a", "> jest"]));
    assert!(wrapper(&["npm error code 1"]));
}

#[test]
fn values_of_secret_names_are_masked() {
    for (text, masked) in [
        ("API_KEY=abc jest", "API_KEY=*** jest"),
        ("apiKey=abc,x=1", "apiKey=***"),
        ("set DB_PASSWORD=a&& jest", "set DB_PASSWORD=*** jest"),
        ("PGPASSWORD='a b' psql", "PGPASSWORD=*** psql"),
        ("MY_SECRET=\"a \\\" b\" jest", "MY_SECRET=*** jest"),
        ("TOKEN=ab\"c d\"e jest", "TOKEN=*** jest"),
        ("TOKEN=\"never closed jest", "TOKEN=***"),
        (r#"sh -c \"TOKEN=a jest\""#, r#"sh -c \"TOKEN=*** jest\""#),
        (r#"{\"token\":\"a\"}"#, r#"{\"token\":***}"#),
        (
            "{\"password\": \"a\", \"user\": \"b\"}",
            "{\"password\": ***, \"user\": \"b\"}",
        ),
        ("password: 'a'", "password: ***"),
        ("GOOGLE_CREDENTIALS := a", "GOOGLE_CREDENTIALS := ***"),
        ("_auth=YWJj", "_auth=***"),
        ("_auth: \"YWJj\"", "_auth: ***"),
        (
            "//npm.example.com/:_authToken=a",
            "//npm.example.com/:_authToken=***",
        ),
        (
            "//npm.example.com/:_password = \"a\"",
            "//npm.example.com/:_password = ***",
        ),
        ("x --api-key a y", "x --api-key *** y"),
        ("x --api-key=a y", "x --api-key=*** y"),
        ("x --password \"a b\" y", "x --password *** y"),
        ("x --auth a --passwd b", "x --auth *** --passwd ***"),
        ("[\"--token\", \"a\"]", "[\"--token\", ***]"),
        ("curl -H 'X-Api-Key: a b' u", "curl -H 'X-Api-Key: ***' u"),
        (
            "curl -H \"Private-Token: a\" u",
            "curl -H \"Private-Token: ***\" u",
        ),
    ] {
        let got = mask(text);
        assert!(
            got == masked || (masked == "apiKey=***" && got.starts_with(masked)),
            "{text}: {got}"
        );
    }
    // Ordinary words, messages without a value and names that only contain such a word.
    for text in [
        "--author me monkey=1 keyboard=us keywords=a tokenizer=bpe authority=x secretary=y",
        "git commit --author \"A B <a@example.com>\"",
        "invalid token at line 3",
        "SyntaxError: Unexpected token: 'x'",
        "key: \"name\" is missing",
        "Primary key: 'id'",
        "_auth: must be base64 encoded",
        "password: required",
        "option --token is required",
        "--no-auth jest",
        "--token --verbose",
        "if (token == null || key => x)",
        "TOKEN= jest",
        "TOKEN=\"\" jest",
        "authentication failed: no login",
        "https://example.com/a/b?x=1",
        "sk-learn-contrib-project-templates",
        "task-runner sk_",
    ] {
        assert_eq!(mask(text), text);
    }
    for name in [
        "key",
        "SSH_KEY",
        "sshKey",
        "Auth",
        "X-Auth-Token",
        "authorToken",
        "keyboardSecret",
    ] {
        assert!(secret_name(name), "{name}");
    }
    for name in [
        "author",
        "AUTHORS",
        "git-author",
        "monkey",
        "keyboard",
        "keywords",
        "tokenize",
        "user",
    ] {
        assert!(!secret_name(name), "{name}");
    }
}

#[test]
fn authorization_headers_and_url_logins_are_masked() {
    for (text, masked) in [
        ("Authorization: Bearer abc", "Authorization: ***"),
        ("authorization: ApiKey abc rest", "authorization: *** rest"),
        ("Authorization: abc", "Authorization: ***"),
        (
            "Authorization: Digest username=\"a\", response=\"b\"",
            "Authorization: ***",
        ),
        (
            "Authorization: AWS4-HMAC-SHA256 Credential=a/b, Signature=c",
            "Authorization: ***",
        ),
        (
            "Authorization: Custom k=\"a\", s=\"b\"",
            "Authorization: ***",
        ),
        (
            "curl -H 'Authorization: token a b' u",
            "curl -H 'Authorization: ***' u",
        ),
        (
            r#"sh -c "curl -H \"Authorization: Basic a b\" u""#,
            r#"sh -c "curl -H \"Authorization: ***\" u""#,
        ),
        (
            "{\"Authorization\": \"Bearer a\", \"b\": 1}",
            "{\"Authorization\": ***, \"b\": 1}",
        ),
        ("Proxy-Authorization: Basic abc", "Proxy-Authorization: ***"),
        (
            "http.extraheader=Authorization: basic abc",
            "http.extraheader=Authorization: ***",
        ),
        ("AUTHORIZATION=abc jest", "AUTHORIZATION=*** jest"),
        ("authorization=Bearer abc", "authorization=***"),
        (
            "git clone https://u:p@example.com/a.git",
            "git clone https://***@example.com/a.git",
        ),
        ("redis://:p@q@host:1/0", "redis://***@host:1/0"),
    ] {
        assert_eq!(mask(text), masked, "{text}");
    }
    for text in [
        "Authorization failed",
        "https://registry.npmjs.org/@types/node",
        "https://registry.npmjs.org/@types%2fnode/-/node-1.0.0.tgz",
    ] {
        assert_eq!(mask(text), text);
    }
}

#[test]
fn known_token_formats_are_masked_everywhere() {
    let long = "a1B2".repeat(9);
    for prefix in [
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "glpat-",
        "sk-",
        "sk_",
        "sk_live_",
        "sk-proj-",
        "xoxb-",
        "xoxp-",
        "npm_",
    ] {
        let got = mask_tokens(&format!("a {prefix}{long}, b")).into_owned();
        assert!(
            !got.contains(&long[..8]) && got.starts_with("a ") && got.ends_with("***, b"),
            "{got}"
        );
    }
    for (text, masked) in [
        ("AKIAIOSFODNN7EXAMPLE.", "AKIA***."),
        ("(ASIAIOSFODNN7EXAMPLE)", "(ASIA***)"),
        (
            "jwt eyJhbGciOiJI.eyJzdWIiOiIx.SflKxwRJ end",
            "jwt eyJ*** end",
        ),
        (
            "-----BEGIN RSA PRIVATE KEY----- MIIE -----END RSA PRIVATE KEY----- end",
            "-----BEGIN RSA PRIVATE KEY-----*** end",
        ),
        (
            "-----BEGIN PRIVATE KEY-----MIIE",
            "-----BEGIN PRIVATE KEY-----***",
        ),
    ] {
        assert_eq!(mask_tokens(text), masked);
    }
    for text in [
        "npm_config_registry npm_lifecycle_event",
        "-----BEGIN CERTIFICATE-----",
        "sk-learn-contrib-project-templates",
        "AKIA",
        "eyJ",
        "xox-files",
    ] {
        assert_eq!(mask_tokens(text), text);
    }
    // Rows of the test tools too, also where a row is cut in the middle of a token.
    let start = "x".repeat(215);
    let log = format!("a.ts(1,2): error TS2322: {start} ghp_{long}\n");
    let summary = summarize(&log, 2, 4000).unwrap();
    assert!(
        summary.contains('x') && !summary.contains("a1B2"),
        "{summary}"
    );
    // Enough other errors that the summary is shorter than the log.
    let others = "b.ts(1,1): error TS2322: x\n".repeat(8);
    let log = format!("{others}{}", log.replace(&start, "bad"));
    let found = super::summarize(&log, 2, 4000, 60).unwrap();
    assert!(
        found.text.contains("TS2322 bad ghp_***\n"),
        "{}",
        found.text
    );
    assert!(!found.whole);
}

#[test]
fn private_keys_in_step_output_are_masked_or_refused() {
    let lines = [
        "0.1 a",
        "0.1 -----BEGIN EC PRIVATE KEY-----",
        "0.1 Proc-Type: 4,ENCRYPTED",
        "0.1",
        "0.1 MIIE+/=",
        "0.1 -----END EC PRIVATE KEY-----",
        "0.2 b",
    ];
    let masked = [
        "a",
        "-----BEGIN EC PRIVATE KEY-----***",
        "***",
        "***",
        "***",
        "***",
        "b",
    ];
    assert_eq!(mask_output(&lines).unwrap(), masked);
    assert_eq!(mask_output(&lines[..5]), None);
    assert_eq!(mask_output(&[lines[1], "0.1 not a key", lines[5]]), None);
    assert_eq!(mask_output(&[lines[1], "0.1 Error", lines[5]]), None);
    assert_eq!(mask_output(&[]).unwrap(), Vec::<String>::new());
}

#[test]
fn url_paths_that_may_hold_a_token_are_found() {
    for path in [
        "https://npm.example.com/PATHTOKEN/x",
        "https://u:p@npm.example.com:8443/a/x7Fq2Lm9ZpR4/",
        "http://npm.example.com/9b2f6f0e-52c1-4b8e-9d3a-0f6f2f6f7a11/npm",
        "see https://dl.example.com/aBcDeFgHiJkLmNoP/basic/npm/.",
        "https://npm.example.com/t/0a1b2c3d4e5f6071/x",
        "https://registry.npmjs.org.example.com/PATHTOKEN/x",
    ] {
        assert!(path_token(path), "{path}");
    }
    for path in [
        "https://npm.example.com",
        "https://npm.example.com/repository/npm-group/@types%2freact-dom/-/react-dom-18.2.1.tgz",
        "https://npm.example.com/artifactory/api/npm/npm-local/is-arrayish/-/is-arrayish-0.3.2.tgz",
        "https://npm.example.com/babel-plugin-transform-es2015-modules-commonjs",
        "https://example.com/blog/2024-01-31/MyComponent",
        "https://registry.npmjs.org/PATHTOKEN/x7Fq2Lm9ZpR4",
        "https://github.com/a/b/commit/0a1b2c3d4e5f60718293a4b5c6d7e8f901234567",
        "PATHTOKEN/x7Fq2Lm9ZpR4 without a host",
    ] {
        assert!(!path_token(path), "{path}");
    }
}

/// Looking every line up in a list made 150,000 different warnings take over a minute, also
/// in a release build; this takes a few seconds in a debug build.
#[test]
fn many_different_lines_take_linear_time() {
    const WARNINGS: usize = 150_000;
    const FAILURES: usize = 40_000;
    let failed = "npm error code E404\nnpm error 404 Not Found\nnpm error 404\nnpm error 404 a\nnpm error 404 b\nnpm error 404 c\nnpm error 404 d\nnpm error A complete log of this run can be found in: /l\n";
    let list = |n: usize, row: &dyn Fn(usize) -> String| (0..n).map(row).collect::<String>();
    // `error-prone` is a failure word before the last lines, so length does not decide.
    let npm = list(WARNINGS, &|i| {
        let text = if i == 0 { "error-prone" } else { "old" };
        format!("npm warn deprecated pkg{i}@1.0.0: {text}\n")
    }) + failed;
    let tsc = list(FAILURES, &|i| {
        format!("src/f{i}.ts(1,2): error TS2322: bad\n")
    });
    let tests = list(FAILURES, &|i| {
        format!("--- FAIL: Test{i} (0.00s)\n    a_test.go:{i}: bad\n")
    });
    let go = format!("{tests}FAIL\nFAIL\texample.com/a\t0.1s\nFAIL\n");
    let start = std::time::Instant::now();
    let summary = summarize(&npm, 1, 4000).unwrap();
    assert!(
        summary.contains(&format!("… {} more npm warnings", WARNINGS - 10)),
        "{summary}"
    );
    assert!(summarize(&tsc, 2, 4000).is_some_and(|s| s.contains(&format!("in {FAILURES} files"))));
    assert!(summarize(&go, 1, 4000).is_some_and(|s| s.contains(&format!("{FAILURES} failures"))));
    let took = start.elapsed();
    assert!(took.as_secs() < 40, "{took:?}");
}

#[test]
fn tokens_count_the_pieces_of_the_tokenizer() {
    // In the comments: what `o200k_base` makes of each.
    for (text, count) in [
        (
            "src/a.ts(2,55): error TS2339: Property 'name' does not exist on type '{ id: number; }'.\n",
            28, // 29
        ),
        (
            "src/a.ts:2:55 TS2339 Property 'name' does not exist on type '{ id: number; }'.\n",
            25, // 26
        ),
        ("tsc: 3 errors in 3 files\n", 10), // 11
        (
            "  12:5  error  'x' is assigned a value but never used  no-unused-vars\n",
            23, // 23
        ),
        (
            "FAILED tests/test_a.py::test_case_75 - AssertionError: off by one in case 75\n",
            22, // 22
        ),
        ("a\r\n\r\n  b   \n", 5),                       // 5
        ("x  1234567 HTMLParser getValue\t\tend  ", 12), // 13
        (
            "============================= test session starts =============================\n",
            7, // 7
        ),
        (" \u{23af}\u{23af}\u{23af} Failed \u{2713} \u{2026} [100%]\n", 9), // 16
        ("", 0),
    ] {
        assert_eq!(super::tokens(text), count, "{text:?}");
    }
}

#[test]
fn tokens_ends_on_any_text_and_never_counts_more_than_its_chars() {
    // Every mix of the classes the scan tells apart, also the ones no log has.
    let alphabet = [
        'a', 'Z', '7', ' ', '\t', '\n', '\r', '/', '=', '(', '.', 'é', 'Ж', '中', '\u{a0}', '✓',
        '\u{1b}', '٣',
    ];
    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    for round in 0..20_000 {
        let mut text = String::new();
        for _ in 0..round % 40 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            text.push(alphabet[(seed % alphabet.len() as u64) as usize]);
        }
        let count = super::tokens(&text);
        assert!(count <= text.chars().count(), "{text:?}: {count}");
        assert_eq!(count == 0, text.is_empty(), "{text:?}");
    }
}

#[test]
fn pytest_attaches_assertion_evidence_only_from_unique_section() {
    let log = "\
============================= test session starts =============================
collected 3 items

test_a.py FFF                                                            [100%]

================================== FAILURES ===================================
__________________________________ test_bad ___________________________________

    def test_bad():
>       assert inc(3) == 5, \"math\"
E       AssertionError: math
E       \x1b[31massert 4 == 5\x1b[0m
E        +  where 4 = inc(3)

test_a.py:5: AssertionError
_________________________________ test_plain __________________________________

    def test_plain():
>       assert 1 == 2
E       assert 1 == 2

test_a.py:9: AssertionError
__________________________________ test_dup ___________________________________
E       AssertionError: first
E       assert 10 == 20
__________________________________ test_dup ___________________________________
E       AssertionError: second
E       assert 30 == 40
=========================== short test summary info ===========================
FAILED test_a.py::test_bad - AssertionError: math
FAILED test_a.py::test_plain - assert 1 == 2
FAILED m1/test_a.py::test_dup - AssertionError: first
FAILED m2/test_a.py::test_dup - AssertionError: second
======================== 4 failed in 0.12s ====================================
";
    let text = summarize(log, 1, 4000).unwrap();
    assert!(
        text.contains("FAILED test_a.py::test_bad - AssertionError: math | assert 4 == 5 | + where 4 = inc(3)\n"),
        "{text}"
    );
    assert!(
        text.contains("FAILED test_a.py::test_plain - assert 1 == 2\n"),
        "{text}"
    );
    assert!(!text.contains('\x1b'), "{text}");
    // Ambiguous duplicate section titles never borrow assertion evidence.
    assert!(
        text.contains("FAILED m1/test_a.py::test_dup - AssertionError: first\n"),
        "{text}"
    );
    assert!(!text.contains("assert 10 == 20"), "{text}");
    assert!(!text.contains("assert 30 == 40"), "{text}");
}

#[test]
fn vitest_3_rows_jest_same_file_and_singular_overflow_count() {
    let vitest3 = "
 RUN  v3.2.0 /work/app

 ❯ test/a.test.js (2 tests | 1 failed) 10ms
   × adds numbers 4ms
     → expected 4 to be 5

⎯⎯⎯⎯⎯⎯ Failed Tests 1 ⎯⎯⎯⎯⎯⎯⎯

 FAIL  test/a.test.js > adds numbers
AssertionError: expected 4 to be 5

 ❯ test/a.test.js:3:20

⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯[1/1]⎯


 Test Files  1 failed (1)
      Tests  1 failed | 1 passed (2)
   Start at  10:00:00
   Duration  100ms
";
    let text = summarize(vitest3, 1, 4000).unwrap();
    assert!(
        text.starts_with(
            "FAIL test/a.test.js > adds numbers (3:20): AssertionError: expected 4 to be 5\n"
        ),
        "{text}"
    );

    // Overflowing jest failures use singular/plural `more failed test(s)`, never `testss`.
    let mut jest = String::from("FAIL packages/app/src/a.test.js\n");
    for i in 0..4 {
        jest.push_str(&format!(
            "  ● suite › case {i}\n\n    Error: failure number {i} with enough padding text\n\n      at Object.<anonymous> (other_a.test.js:99:1)\n      at Object.<anonymous> (src/a.test.js:{}:7)\n\n",
            i + 10
        ));
    }
    jest.push_str("Test Suites: 1 failed, 1 total\nTests:       4 failed, 4 total\nSnapshots:   0 total\nTime:        0.5 s\nRan all test suites.\n");
    let full = summarize(&jest, 1, 4000).unwrap();
    // Matches `src/a.test.js` at folder boundary, not `other_a.test.js`.
    assert!(full.contains("case 0 (10:7):"), "{full}");
    assert!(!full.contains("(99:1)"), "{full}");
    let tight = summarize(&jest, 1, 240).unwrap();
    assert!(tight.contains("more failed test"), "{tight}");
    assert!(!tight.contains("testss"), "{tight}");
}

#[test]
fn ruff_concise_default_pass_and_rejects_ambiguous() {
    use crate::stats::SummaryKind;

    let concise = "\
src/app.py:12:5: F401 `os` imported but unused
src/app.py:20:1: E302 Expected 2 blank lines, found 1
src/app.py:30:89: E501 Line too long (95 > 88)
src/util.py:4:10: B006 Do not use mutable data structures for argument defaults
Found 4 errors.
";
    let found = super::summarize(concise, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Ruff));
    assert!(found.whole, "{}", found.text);
    assert!(
        found
            .text
            .contains("src/app.py\n  12:5 F401 `os` imported but unused\n"),
        "{}",
        found.text
    );
    assert!(
        found.text.contains("src/util.py:4:10 B006 "),
        "{}",
        found.text
    );
    assert!(found.text.ends_with("Found 4 errors.\n"), "{}", found.text);

    let full = "\
F401 [*] `os` imported but unused
 --> src/app.py:1:8
  |
1 | import os
  |        ^^ F401
2 |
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
    let found = super::summarize(full, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Ruff));
    assert!(!found.whole);
    assert!(found.text.contains("src/app.py\n  1:8 F401 `os` imported but unused\n  12:89 E501 Line too long (95 > 88)\n"), "{}", found.text);
    assert!(
        found
            .text
            .contains("[*] 1 fixable with the `--fix` option.\n"),
        "{}",
        found.text
    );

    // Direct clean pass & fixed-all pass.
    assert_eq!(
        super::ruff(&["All checks passed!"], 0, 4000),
        Some(("All checks passed!\n".to_owned(), true))
    );
    assert_eq!(
        super::ruff(&["Found 2 errors (2 fixed, 0 remaining)."], 0, 4000),
        Some(("Found 2 errors (2 fixed, 0 remaining).\n".to_owned(), true))
    );
    let coloured_pass = "\x1b[32mAll checks passed!\x1b[0m\n";
    let found = super::summarize(coloured_pass, 0, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Ruff));
    assert_eq!(found.text, "All checks passed!\n");

    // Rejects wrong exit code, count mismatch, stray lines, dangling header, mixed formats.
    assert!(super::summarize(full, 0, 4000, 18).is_none());
    assert!(super::summarize(
        &full.replace("Found 2 errors.", "Found 3 errors."),
        1,
        4000,
        18
    )
    .is_none());
    assert!(super::summarize(&format!("{full}extra noise\n"), 1, 4000, 18).is_none());
    assert!(super::ruff(&["All checks passed!"], 1, 4000).is_none());
    assert!(super::ruff(&["F401 unused", "", "Found 1 error."], 1, 4000).is_none());
}

#[test]
fn mypy_errors_pretty_pass_and_rejects_ambiguous() {
    use crate::stats::SummaryKind;

    let pretty = "\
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
    let found = super::summarize(pretty, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Mypy));
    assert!(!found.whole);
    assert!(
        found.text.contains("src/auth.py\n  14 Incompatible return value type (got \"None\", expected \"str\") [return-value]\n"),
        "{}",
        found.text
    );
    assert!(
        found.text.contains("src/db.py:8:12 Item \"None\""),
        "{}",
        found.text
    );
    assert!(
        found
            .text
            .ends_with("Found 3 errors in 2 files (checked 15 source files)\n"),
        "{}",
        found.text
    );

    assert_eq!(
        super::mypy(&["Success: no issues found in 12 source files"], 0, 4000),
        Some((
            "Success: no issues found in 12 source files\n".to_owned(),
            true
        ))
    );

    // Rejects count mismatch, file count mismatch, reveal_type note on Success, stray lines.
    assert!(super::summarize(pretty, 0, 4000, 18).is_none());
    assert!(super::summarize(
        &pretty.replace("Found 3 errors", "Found 4 errors"),
        1,
        4000,
        18
    )
    .is_none());
    assert!(super::summarize(&pretty.replace("in 2 files", "in 3 files"), 1, 4000, 18).is_none());
    assert!(super::summarize(&format!("{pretty}traceback\n"), 1, 4000, 18).is_none());
    assert!(super::mypy(
        &[
            "src/a.py:1: note: Revealed type is \"builtins.int\"",
            "Success: no issues found in 1 source file"
        ],
        0,
        4000
    )
    .is_none());
}

#[test]
fn pyright_and_basedpyright_diagnostics_and_rejects() {
    use crate::stats::SummaryKind;

    let log = "\
/work/app/src/auth.py
  /work/app/src/auth.py:14:12 - error: Type \"None\" is not assignable to return type \"str\"
    \"None\" is not assignable to \"str\" (reportReturnType)
  /work/app/src/auth.py:29:5 - warning: \"os\" is not accessed (reportUnusedImport)
/work/app/src/db.py
  /work/app/src/db.py:8:21 - error: Cannot access attribute \"execute\" for class \"None\"
    Attribute \"execute\" is unknown (reportOptionalMemberAccess)
2 errors, 1 warning, 0 informations
";
    let found = super::summarize(log, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Pyright));
    assert!(found.whole, "{}", found.text);
    assert!(
        found.text.contains("/work/app/src/auth.py\n  14:12 error Type \"None\" is not assignable to return type \"str\" | \"None\" is not assignable to \"str\" (reportReturnType)\n"),
        "{}",
        found.text
    );
    assert!(
        found
            .text
            .ends_with("2 errors, 1 warning, 0 informations\n"),
        "{}",
        found.text
    );

    let based = "\
Loading pyproject.toml file at /work/app/pyproject.toml
Assuming Python platform Linux
Searching for source files
Found 20 source files

/work/app/src/a.py
  /work/app/src/a.py:3:1 - error: \"x\" is not defined (reportUndefinedVariable)
  /work/app/src/a.py:5:1 - note: Type of \"y\" is \"int\"
1 error, 0 warnings, 1 note
";
    let found = super::summarize(based, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Pyright));
    assert!(
        found.text.contains("5:1 note Type of \"y\" is \"int\"\n"),
        "{}",
        found.text
    );
    assert!(
        found.text.ends_with("1 error, 0 warnings, 1 note\n"),
        "{}",
        found.text
    );

    assert_eq!(
        super::pyright(&["0 errors, 0 warnings, 0 informations"], 0, 4000),
        Some(("0 errors, 0 warnings, 0 informations\n".to_owned(), true))
    );

    // Rejects count mismatch, exit code disagreement, dangling header, stray lines.
    assert!(super::summarize(log, 0, 4000, 18).is_none());
    assert!(super::summarize(&log.replace("2 errors", "3 errors"), 1, 4000, 18).is_none());
    assert!(super::summarize(&format!("{log}unexpected\n"), 1, 4000, 18).is_none());
    assert!(super::pyright(
        &["/work/a.py", "0 errors, 0 warnings, 0 informations"],
        0,
        4000
    )
    .is_none());
}

#[test]
fn dotnet_build_and_test_digests_and_rejects() {
    use crate::stats::SummaryKind;

    let build_fail = "\
MSBuild version 17.8.3+195e7f5a3 for .NET
  Determining projects to restore...
  All projects are up-to-date for restore.
/work/MyApp/Program.cs(12,13): error CS0103: The name 'foo' does not exist in the current context [/work/MyApp/MyApp.csproj]
/work/MyApp/Program.cs(18,9): error CS1002: ; expected [/work/MyApp/MyApp.csproj]

Build FAILED.

/work/MyApp/Program.cs(12,13): error CS0103: The name 'foo' does not exist in the current context [/work/MyApp/MyApp.csproj]
/work/MyApp/Program.cs(18,9): error CS1002: ; expected [/work/MyApp/MyApp.csproj]
    0 Warning(s)
    2 Error(s)

Time Elapsed 00:00:01.18
";
    let found = super::summarize(build_fail, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Dotnet));
    assert!(
        found.text.contains("/work/MyApp/Program.cs\n  12:13 CS0103 The name 'foo' does not exist in the current context\n  18:9 CS1002 ; expected\n"),
        "{}",
        found.text
    );
    assert!(
        found
            .text
            .ends_with("Build FAILED. (0 Warning(s), 2 Error(s))\n"),
        "{}",
        found.text
    );

    let build_ok = "\
MSBuild version 17.8.3+195e7f5a3 for .NET
  Determining projects to restore...
  All projects are up-to-date for restore.
  MyApp -> /work/MyApp/bin/Debug/net8.0/MyApp.dll

Build succeeded.
    0 Warning(s)
    0 Error(s)

Time Elapsed 00:00:01.42
";
    let found = super::summarize(build_ok, 0, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Dotnet));
    assert_eq!(found.text, "Build succeeded. (0 Warning(s), 0 Error(s))\n");

    let test_fail = "\
  Determining projects to restore...
  All projects are up-to-date for restore.
  MyApp.Tests -> /work/MyApp.Tests/bin/Debug/net8.0/MyApp.Tests.dll
Test run for /work/MyApp.Tests/bin/Debug/net8.0/MyApp.Tests.dll (.NETCoreApp,Version=v8.0)
Microsoft (R) Test Execution Command Line Tool Version 17.8.0 (x64)
Copyright (c) Microsoft Corporation.  All rights reserved.

Starting test execution, please wait...
A total of 1 test files matched the specified pattern.
  Failed MyApp.Tests.MathTests.Adds [12 ms]
  Error Message:
   Assert.Equal() Failure: A -> B
Expected: 5
Actual:   4
  Stack Trace:
     at System.RuntimeMethodHandle.InvokeMethod() in /_/src/System.cs:line 1
     at MyApp.Tests.MathTests.Adds() in /work/MyApp.Tests/MathTests.cs:line 14
  Failed MyApp.Tests.DbTests.Connects [3 ms]
  Error Message:
   System.InvalidOperationException : boom
   Failed to open socket
  Stack Trace:
     at MyApp.Tests.DbTests.Connects() in /work/MyApp.Tests/DbTests.cs:line 28

Failed!  - Failed:     2, Passed:    10, Skipped:     0, Total:    12, Duration: 85 ms - MyApp.Tests.dll (net8.0)
";
    let found = super::summarize(test_fail, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Dotnet));
    assert!(
        found.text.contains("FAIL MyApp.Tests.MathTests.Adds (/work/MyApp.Tests/MathTests.cs:14): Assert.Equal() Failure: A -> B | Expected: 5 | Actual:   4\n"),
        "{}",
        found.text
    );
    assert!(
        found.text.contains("FAIL MyApp.Tests.DbTests.Connects (/work/MyApp.Tests/DbTests.cs:28): System.InvalidOperationException : boom | Failed to open socket\n"),
        "{}",
        found.text
    );
    assert!(
        found.text.ends_with("Failed! - Failed: 2, Passed: 10, Skipped: 0, Total: 12, Duration: 85 ms - MyApp.Tests.dll (net8.0)\n"),
        "{}",
        found.text
    );

    // Rejects count mismatch, wrong exit code, crash (`Failed: 0`), stray lines.
    assert!(super::summarize(build_fail, 0, 4000, 18).is_none());
    assert!(
        super::summarize(&build_fail.replace("2 Error(s)", "3 Error(s)"), 1, 4000, 18).is_none()
    );
    assert!(super::summarize(test_fail, 0, 4000, 18).is_none());
    assert!(super::summarize(
        &test_fail.replace("Failed:     2", "Failed:     3"),
        1,
        4000,
        18
    )
    .is_none());
    assert!(super::summarize(&format!("{build_ok}unexpected\n"), 0, 4000, 18).is_none());
}

#[test]
fn gradle_maven_and_dart_digests_and_rejects() {
    use crate::stats::SummaryKind;

    let gradle_fail = "\
> Task :app:compileJava FAILED
/work/app/src/main/java/App.java:14: error: cannot find symbol
        return missing();
               ^
  symbol:   method missing()
  location: class App
/work/app/src/main/java/App.java:22: error: incompatible types: String cannot be converted to int
        int x = \"hi\";
                ^
2 errors

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:compileJava'.
> Compilation failed; see the compiler error output for details.

* Try:
> Run with --stacktrace option to get the stack trace.

BUILD FAILED in 2s
1 actionable task: 1 executed
";
    let found = super::summarize(gradle_fail, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Gradle));
    assert!(
        found.text.contains("> Task :app:compileJava FAILED\n"),
        "{}",
        found.text
    );
    assert!(
        found.text.contains(
            "/work/app/src/main/java/App.java:14 cannot find symbol (symbol: method missing())\n"
        ),
        "{}",
        found.text
    );
    assert!(
        found.text.contains("BUILD FAILED in 2s\n"),
        "{}",
        found.text
    );

    let gradle_kotlin = "\
> Task :app:compileKotlin FAILED
e: file:///C:/work/app/App.kt:12:9 Unresolved reference: foo
e: file:///work/app/App.kt:18:5 Type mismatch: inferred type is String but Int was expected

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:compileKotlin'.
> Compilation error. See log for more details

* Try:
> Run with --stacktrace option to get the stack trace.

BUILD FAILED in 3s
1 actionable task: 1 executed
";
    let found = super::summarize(gradle_kotlin, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Gradle));
    assert!(
        found
            .text
            .contains("C:/work/app/App.kt:12:9 Unresolved reference: foo\n"),
        "{}",
        found.text
    );
    assert!(
        found.text.contains("/work/app/App.kt:18:5 Type mismatch"),
        "{}",
        found.text
    );

    let gradle_pass = "\
> Task :compileJava UP-TO-DATE
> Task :processResources NO-SOURCE
> Task :classes UP-TO-DATE
> Task :compileTestJava UP-TO-DATE
> Task :processTestResources NO-SOURCE
> Task :testClasses UP-TO-DATE
> Task :test

BUILD SUCCESSFUL in 4s
1 actionable task: 1 executed
";
    let found = super::summarize(gradle_pass, 0, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Gradle));
    assert_eq!(
        found.text,
        "BUILD SUCCESSFUL in 4s\n1 actionable task: 1 executed\n"
    );
    assert!(super::summarize(gradle_pass, 1, 4000, 18).is_none());
    assert!(super::summarize(&gradle_fail.replace("2 errors", "3 errors"), 1, 4000, 18).is_none());

    let maven_surefire = "\
[INFO] Scanning for projects...
[INFO] --- surefire:3.2.5:test (default-test) @ demo ---
[INFO] -------------------------------------------------------
[INFO]  T E S T S
[INFO] -------------------------------------------------------
[INFO] Running com.example.AppTest
[ERROR] Tests run: 3, Failures: 1, Errors: 1, Skipped: 0, Time elapsed: 0.081 s <<< FAILURE! -- in com.example.AppTest
[INFO] Results:
[INFO]
[ERROR] Failures:
[ERROR]   AppTest.addsNumbers:14 expected: <5> but was: <4>
[ERROR] Errors:
[ERROR]   AppTest.loadsUser:29 » IllegalState user missing
[INFO]
[ERROR] Tests run: 3, Failures: 1, Errors: 1, Skipped: 0
[INFO] ------------------------------------------------------------------------
[INFO] BUILD FAILURE
[INFO] ------------------------------------------------------------------------
[INFO] Total time:  3.112 s
[ERROR] Failed to execute goal org.apache.maven.plugins:maven-surefire-plugin:3.2.5:test (default-test) on project demo: There are test failures.
[ERROR] -> [Help 1]
";
    let found = super::summarize(maven_surefire, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Maven));
    assert!(
        found
            .text
            .contains("FAIL AppTest.addsNumbers:14 expected: <5> but was: <4>\n"),
        "{}",
        found.text
    );
    assert!(
        found
            .text
            .contains("ERROR AppTest.loadsUser:29 » IllegalState user missing\n"),
        "{}",
        found.text
    );
    assert!(
        found
            .text
            .contains("Tests run: 3, Failures: 1, Errors: 1, Skipped: 0\n"),
        "{}",
        found.text
    );
    assert!(
        found
            .text
            .ends_with("BUILD FAILURE (Total time: 3.112 s)\n"),
        "{}",
        found.text
    );
    assert!(super::summarize(maven_surefire, 0, 4000, 18).is_none());
    assert!(super::summarize(
        &maven_surefire.replace("Failures: 1, Errors: 1", "Failures: 2, Errors: 1"),
        1,
        4000,
        18
    )
    .is_none());

    let dart_analyze = "\
Analyzing my_app...

   info • Prefer const with constant constructors • lib/main.dart:12:14 • prefer_const_constructors
warning • The value of the local variable 'x' isn't used • lib/main.dart:18:7 • unused_local_variable
  error • Undefined name 'foo' • lib/app.dart:24:10 • undefined_identifier
  error • Undefined name 'bar' • lib/app.dart:25:10 • undefined_identifier
  error • Undefined name 'baz' • lib/app.dart:26:10 • undefined_identifier
  error • Undefined name 'qux' • lib/app.dart:27:10 • undefined_identifier

6 issues found. (ran in 1.8s)
";
    let found = super::summarize(dart_analyze, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Dart));
    assert!(found.text.contains("lib/main.dart\n  12:14 info Prefer const with constant constructors (prefer_const_constructors)\n"), "{}", found.text);
    assert!(
        found.text.ends_with("6 issues found. (ran in 1.8s)\n"),
        "{}",
        found.text
    );
    assert!(super::summarize(dart_analyze, 0, 4000, 18).is_none());
    assert!(super::summarize(
        &dart_analyze.replace("6 issues found.", "7 issues found."),
        1,
        4000,
        18
    )
    .is_none());

    // Windows ASCII dash separator and clean pass.
    let dash = "  error - Undefined name 'foo' - lib/app.dart:24:10 - undefined_identifier\n1 issue found.\n";
    let (dash_text, dash_whole) = super::dart(&dash.lines().collect::<Vec<_>>(), 1, 4000).unwrap();
    assert!(dash_whole);
    assert!(dash_text
        .contains("lib/app.dart:24:10 error Undefined name 'foo' (undefined_identifier)\n"));
    assert_eq!(
        super::dart(
            &["Analyzing my_app...", "", "No issues found! (ran in 1.4s)"],
            0,
            4000
        ),
        Some(("No issues found! (ran in 1.4s)\n".to_owned(), false))
    );

    let flutter_fail = "\
00:00 +0: loading test/widget_test.dart
00:01 +0: Counter increments smoke test
00:01 +1: Math adds numbers
00:01 +1 -1: Math adds numbers [E]
  ══╡ EXCEPTION CAUGHT BY FLUTTER TEST FRAMEWORK ╞══
  Expected: <5>
    Actual: <4>

  package:matcher/src/expect/expect.dart 149:31  fail
  test/math_test.dart 14:5                       main.<fn>

00:02 +1 -1: Auth loads user
00:02 +1 -2: Auth loads user [E]
  Bad state: user missing
  test/auth_test.dart 29:7  main.<fn>

00:02 +1 -2: Some tests failed.
";
    let found = super::summarize(flutter_fail, 1, 4000, 18).unwrap();
    assert!(matches!(found.kind, SummaryKind::Dart));
    assert!(
        found.text.contains(
            "FAIL Math adds numbers (test/math_test.dart:14:5): Expected: <5> | Actual: <4>\n"
        ),
        "{}",
        found.text
    );
    assert!(
        found
            .text
            .contains("FAIL Auth loads user (test/auth_test.dart:29:7): Bad state: user missing\n"),
        "{}",
        found.text
    );
    assert!(
        found.text.ends_with("+1 -2: Some tests failed.\n"),
        "{}",
        found.text
    );
    assert!(super::summarize(flutter_fail, 0, 4000, 18).is_none());
    assert!(super::summarize(
        &flutter_fail.replace("-2: Some tests failed.", "-3: Some tests failed."),
        1,
        4000,
        18
    )
    .is_none());

    // Tight budget enforces overflow counter cleanly.
    let tight = super::summarize(dart_analyze, 1, 200, 18).unwrap();
    assert!(tight.text.contains("more issue"), "{}", tight.text);
    assert!(
        tight.text.ends_with("6 issues found. (ran in 1.8s)\n"),
        "{}",
        tight.text
    );
}

#[test]
fn small_output_with_a_credential_is_recognised() {
    for text in [
        "ok\nAPI_KEY=abc123\n",
        "Authorization: Bearer abc.def\n",
        "clone https://bob:hunter2@example.com/x\n",
        "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.abc\n",
        "AKIAIOSFODNN7EXAMPLE\n",
        "-----BEGIN RSA PRIVATE KEY-----\n",
        "from https://npm.example.com/PATHTOKEN/pkgs/\n",
    ] {
        assert!(may_hold_credentials(text), "{text}");
    }
    for text in [
        "src/keyboard.rs\nsrc/author.rs\n",
        "invalid token at line 3\n",
        "see https://example.com/docs/setup\n",
        "12 files checked\n",
    ] {
        assert!(!may_hold_credentials(text), "{text}");
    }
}

#[test]
fn vitest_error_lines_of_github_keep_the_summary() {
    let log = "
 RUN  v3.2.0 /work/app

 ❯ test/a.test.js (2 tests | 1 failed) 10ms
   × adds numbers 4ms
     → expected 4 to be 5

⎯⎯⎯⎯⎯⎯ Failed Tests 1 ⎯⎯⎯⎯⎯⎯⎯

 FAIL  test/a.test.js > adds numbers
AssertionError: expected 4 to be 5

 ❯ test/a.test.js:3:20

⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯[1/1]⎯


 Test Files  1 failed (1)
      Tests  1 failed | 1 passed (2)
   Start at  10:00:00
   Duration  100ms
";
    let plain = super::summarize(log, 1, 4000, 18).unwrap().text;
    let error = "\n::error file=/work/app/test/a.test.js,title=test/a.test.js > adds numbers,line=3,column=20::AssertionError: expected 4 to be 5%0A%0A\n";
    let found = super::summarize(&format!("{log}{error}"), 1, 4000, 18).unwrap();
    assert_eq!(found.text, plain);
    // A note of the test itself is news.
    let notice = format!("{log}{error}::notice file=a.test.js,line=3::look here\n");
    assert!(super::summarize(&notice, 1, 4000, 18).is_none());
}

#[test]
fn dotnet_failures_of_xunit_and_nunit_show_both_values() {
    let log = |test: &str| {
        format!(
            "\
  Determining projects to restore...
  App.Tests -> /work/App.Tests/bin/Debug/net8.0/App.Tests.dll
Test run for /work/App.Tests/bin/Debug/net8.0/App.Tests.dll (.NETCoreApp,Version=v8.0)
A total of 1 test files matched the specified pattern.
{test}
Failed!  - Failed:     1, Passed:     1, Skipped:     0, Total:     2, Duration: 14 ms - App.Tests.dll (net8.0)
"
        )
    };
    let xunit = log("\
[xUnit.net 00:00:00.12]     MathTests.Text [FAIL]
  Failed MathTests.Text [2 ms]
  Error Message:
   Assert.Equal() Failure: Strings differ
           ↓ (pos 0)
Expected: \"alpha\"
Actual:   \"beta\"
           ↑ (pos 0)
  Stack Trace:
     at MathTests.Text() in /work/App.Tests/T.cs:line 9
   at System.Reflection.MethodBaseInvoker.InvokeWithNoArgs(Object obj, BindingFlags flags)
");
    let found = super::summarize(&xunit, 1, 4000, 18).unwrap();
    assert!(
        found.text.contains(
            "FAIL MathTests.Text (/work/App.Tests/T.cs:9): Assert.Equal() Failure: Strings differ | Expected: \"alpha\" | Actual:   \"beta\"\n"
        ),
        "{}",
        found.text
    );
    let nunit = log("
  Failed Total [21 ms]
  Error Message:
     The sum
  Assert.That(total, Is.EqualTo(3))
  Expected: 3
  But was:  4

  Stack Trace:
     at MathTests.Total() in /work/App.Tests/T.cs:line 4

1)    at MathTests.Total() in /work/App.Tests/T.cs:line 4

");
    let found = super::summarize(&nunit, 1, 4000, 18).unwrap();
    assert!(
        found.text.contains(
            "FAIL Total (/work/App.Tests/T.cs:4): The sum | Assert.That(total, Is.EqualTo(3)) | Expected: 3 | But was:  4\n"
        ),
        "{}",
        found.text
    );
}

#[test]
fn gradle_shows_warnings_that_fail_and_every_cause() {
    let werror = "\
> Task :app:compileJava FAILED
/work/app/A.java:3: warning: [rawtypes] found raw type: List
    List a;
    ^
  missing type arguments for generic class List<E>
error: warnings found and -Werror specified
1 error
1 warning

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:compileJava'.
> Compilation failed; see the compiler error output for details.

BUILD FAILED in 2s
";
    let found = super::summarize(werror, 1, 4000, 18).unwrap();
    assert_eq!(
        found.text,
        "> Task :app:compileJava FAILED\nerror: warnings found and -Werror specified\n/work/app/A.java:3 warning: [rawtypes] found raw type: List\nBUILD FAILED in 2s\n"
    );
    let causes = "\
> Task :app:compileJava FAILED

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:compileJava'.
> Could not resolve all files for configuration ':app:compileClasspath'.
   > Could not find com.a:one:1.0.
     Searched in the following locations:
       - https://repo.maven.apache.org/maven2/com/a/one/1.0/one-1.0.pom
     Required by:
         project :app
   > Could not find com.b:two:2.0.
     Required by:
         project :app

BUILD FAILED in 1s
";
    let found = super::summarize(causes, 1, 4000, 18).unwrap();
    assert_eq!(
        found.text,
        "> Task :app:compileJava FAILED\nExecution failed for task ':app:compileJava'.\n> Could not resolve all files for configuration ':app:compileClasspath'.\n> Could not find com.a:one:1.0.\n> Could not find com.b:two:2.0.\n… 6 more lines on what went wrong in the log\nBUILD FAILED in 1s\n"
    );
}

#[test]
fn maven_adds_up_modules_and_names_each_one_that_failed() {
    let log = "\
[INFO] Running a.CoreTest
[ERROR] Tests run: 3, Failures: 1, Errors: 0, Skipped: 0, Time elapsed: 0.05 s <<< FAILURE! -- in a.CoreTest
[ERROR] a.CoreTest.adds -- Time elapsed: 0.004 s <<< FAILURE!
org.opentest4j.AssertionFailedError: expected: <5> but was: <4>
\tat a.CoreTest.adds(CoreTest.java:14)

[INFO] Results:
[INFO]
[ERROR] Failures: 
[ERROR]   CoreTest.adds:14 expected: <5> but was: <4>
[INFO]
[ERROR] Tests run: 3, Failures: 1, Errors: 0, Skipped: 0
[INFO]
[INFO] Results:
[INFO]
[INFO] Tests run: 7, Failures: 0, Errors: 0, Skipped: 1
[INFO]
[INFO] BUILD FAILURE
[INFO] Total time:  3.1 s
[ERROR] Failed to execute goal org.apache.maven.plugins:maven-surefire-plugin:3.2.5:test (default-test) on project core: There are test failures.
[ERROR]
[ERROR] Failed to execute goal on project web: Could not resolve dependencies for project a:web:jar:1: a:gone:jar:9 was not found -> [Help 1]
";
    let found = super::summarize(log, 1, 4000, 18).unwrap();
    assert_eq!(
        found.text,
        "FAIL CoreTest.adds:14 expected: <5> but was: <4>\n\
Failed to execute goal org.apache.maven.plugins:maven-surefire-plugin:3.2.5:test (default-test) on project core: There are test failures.\n\
Failed to execute goal on project web: Could not resolve dependencies for project a:web:jar:1: a:gone:jar:9 was not found -> [Help 1]\n\
Tests run: 10, Failures: 1, Errors: 0, Skipped: 1 (sum of 2 totals)\n\
BUILD FAILURE (Total time: 3.1 s)\n"
    );
}

#[test]
fn maven_reruns_are_one_failure_and_messages_keep_their_lines() {
    let log = "\
[WARNING] Tests run: 3, Failures: 0, Errors: 0, Skipped: 1, Time elapsed: 0.031 s -- in ATest
[INFO] Results:
[INFO]
[WARNING] Tests run: 3, Failures: 0, Errors: 0, Skipped: 1
[INFO]
[INFO] Results:
[INFO]
[ERROR] Failures: 
[ERROR] CTest.total
[ERROR]   Run 1: CTest.total:2 
expected: 100
 but was: 42
[ERROR]   Run 2: CTest.total:2 
expected: 100
 but was: 41
[INFO]
[ERROR]   CTest.sum:4 sum
wrong ==> expected: <1> but was: <2>
[INFO]
[WARNING] Flakes: 
[WARNING] CTest.flaky
[ERROR]   Run 1: CTest.flaky:2 not yet ==> expected: <true> but was: <false>
[INFO]   Run 2: PASS
[INFO]
[INFO]
[ERROR] Tests run: 4, Failures: 2, Errors: 0, Skipped: 0, Flakes: 1
[INFO]
[INFO] BUILD FAILURE
[INFO] Total time:  8.4 s
[ERROR] Failed to execute goal org.apache.maven.plugins:maven-surefire-plugin:3.5.2:test (default-test) on project c: There are test failures.
[ERROR] After correcting the problems, you can resume the build with the command
[ERROR]   mvn <args> -rf :c
";
    let found = super::summarize(log, 1, 4000, 18).unwrap();
    assert_eq!(
        found.text,
        "FAIL CTest.total:2 expected: 100 but was: 42\n\
FAIL CTest.sum:4 sum wrong ==> expected: <1> but was: <2>\n\
FLAKY CTest.flaky:2 not yet ==> expected: <true> but was: <false>\n\
Tests run: 7, Failures: 2, Errors: 0, Skipped: 1, Flakes: 1 (sum of 2 totals)\n\
BUILD FAILURE (Total time: 8.4 s)\n"
    );
}

#[test]
fn gradle_continue_names_each_cause_and_puts_warnings_last() {
    let mut log = "> Task :a:compileJava FAILED\n".to_owned();
    for i in 1..=90 {
        log += &format!(
            "/w/a/A.java:{i}: warning: [rawtypes] found raw type: List\n    List a;\n    ^\n"
        );
    }
    log += "\
error: warnings found and -Werror specified
1 error
90 warnings

> Task :b:test FAILED

BTest > total() FAILED
    org.opentest4j.AssertionFailedError at BTest.java:1

1 test completed, 1 failed

> Task :c:compileJava FAILED
> Task :d:jar

[Incubating] Problems report is available at: file:///w/build/reports/problems/problems-report.html

FAILURE: Build completed with 3 failures.

1: Task failed with an exception.
-----------
* What went wrong:
Execution failed for task ':a:compileJava'.
> Compilation failed; see the compiler output below.
  error: warnings found and -Werror specified

* Try:
> Run with --scan to get full insights from a Build Scan (powered by Develocity).
==============================================================================

2: Task failed with an exception.
-----------
* What went wrong:
Execution failed for task ':b:test'.
> There were failing tests. See the report at: file:///w/b/index.html

* Try:
> Run with --scan to get full insights from a Build Scan (powered by Develocity).
==============================================================================

3: Task failed with an exception.
-----------
* What went wrong:
Execution failed for task ':c:compileJava'.
> Could not resolve all files for configuration ':c:compileClasspath'.
   > Could not find com.example.nope:missing:1.0.
     Required by:
         project ':c'

* Try:
> Run with --scan to get full insights from a Build Scan (powered by Develocity).
==============================================================================

BUILD FAILED in 9s
4 actionable tasks: 4 executed
";
    let found = super::summarize(&log, 1, 4000, 18).unwrap();
    let expected = "\
> Task :a:compileJava FAILED
> Task :b:test FAILED
> Task :c:compileJava FAILED
error: warnings found and -Werror specified
FAIL BTest > total(): org.opentest4j.AssertionFailedError at BTest.java:1
Execution failed for task ':c:compileJava'.
> Could not resolve all files for configuration ':c:compileClasspath'.
> Could not find com.example.nope:missing:1.0.
/w/a/A.java:1 warning: [rawtypes] found raw type: List
";
    assert!(found.text.starts_with(expected), "{}", found.text);
    assert!(
        found.text.ends_with(
            "/w/a/A.java:10 warning: [rawtypes] found raw type: List\n\
… 2 more lines on what went wrong in the log\n… 80 more warnings in the log\n\
1 test completed, 1 failed\nBUILD FAILED in 9s\n4 actionable tasks: 4 executed\n"
        ),
        "{}",
        found.text
    );
}

#[test]
fn dotnet_test_names_the_project_that_does_not_compile() {
    let log = "  Determining projects to restore...
/w/N/T.cs(5,32): error CS0234: The type or namespace name 'Legacy' does not exist [/w/N/N.csproj]
/w/X/T.cs(5,28): warning xUnit2020: Do not use Assert.True(false, message) [/w/X/X.csproj]
  X -> /w/X/bin/Debug/net8.0/X.dll
Test run for /w/X/bin/Debug/net8.0/X.dll (.NETCoreApp,Version=v8.0)
VSTest version 17.11.2 (x64)VSTest version 17.11.2 (x64)

Starting test execution, please wait...
A total of 1 test files matched the specified pattern.
[xUnit.net 00:00:00.10]     XT.Th(s: \"a b\") [FAIL]
  Failed XT.Th(s: \"a b\") [3 ms]
  Error Message:
   Assert.Equal() Failure: Strings differ
Expected: \"z\"
Actual:   \"a b\"
  Stack Trace:
     at XT.Th(String s) in /w/X/T.cs:line 6

Failed!  - Failed:     1, Passed:     1, Skipped:     0, Total:     2, Duration: 22 ms - X.dll (net8.0)
";
    let found = super::summarize(log, 1, 4000, 18).unwrap();
    assert_eq!(
        found.text,
        "/w/N/T.cs:5:32 CS0234 The type or namespace name 'Legacy' does not exist\n\
FAIL XT.Th(s: \"a b\") (/w/X/T.cs:6): Assert.Equal() Failure: Strings differ | Expected: \"z\" | Actual:   \"a b\"\n\
Failed! - Failed: 1, Passed: 1, Skipped: 0, Total: 2, Duration: 22 ms - X.dll (net8.0)\n\
1 build warning in the log\n"
    );
}

#[test]
fn surefire_2_and_gradle_causes_of_several_lines_are_known() {
    let surefire = "\
[INFO] Running CTest
[ERROR] Tests run: 1, Failures: 1, Errors: 0, Skipped: 0, Time elapsed: 0.028 s <<< FAILURE! - in CTest
[ERROR] p(String)[1]  Time elapsed: 0.021 s  <<< FAILURE!
org.opentest4j.AssertionFailedError: not yet
\tat CTest.p(CTest.java:2)

[INFO] Results:
[INFO]
[ERROR] Failures: 
[ERROR]   CTest.p:2 not yet
[INFO]
[ERROR] Tests run: 1, Failures: 1, Errors: 0, Skipped: 0
[INFO]
[INFO] BUILD FAILURE
[INFO] Total time:  7.5 s
[ERROR] Failed to execute goal org.apache.maven.plugins:maven-surefire-plugin:2.22.2:test (default-test) on project c: There are test failures.
";
    let found = super::summarize(surefire, 1, 4000, 18).unwrap();
    assert_eq!(
        found.text,
        "FAIL CTest.p:2 not yet\n\
Tests run: 1, Failures: 1, Errors: 0, Skipped: 0\nBUILD FAILURE (Total time: 7.5 s)\n"
    );
    let gradle = "\
FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':c:chk'.
> License check failed for 2 files:
    src/A.java
    src/B.java

BUILD FAILED in 5s
";
    let found = super::summarize(gradle, 1, 4000, 18).unwrap();
    assert_eq!(
        found.text,
        "Execution failed for task ':c:chk'.\n> License check failed for 2 files:\n\
src/A.java\nsrc/B.java\nBUILD FAILED in 5s\n"
    );
}
