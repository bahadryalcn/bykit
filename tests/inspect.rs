use assert_cmd::{cargo::cargo_bin_cmd, Command};
use std::fs;
use tempfile::{tempdir, TempDir};

fn inspect(dir: &TempDir, name: &str) -> Command {
    let mut cmd = cargo_bin_cmd!("bykit");
    cmd.current_dir(dir.path())
        .env("BYKIT_STATS", "off")
        .args(["inspect", name]);
    cmd
}

fn output(cmd: &mut Command) -> String {
    String::from_utf8(cmd.assert().success().get_output().stdout.clone()).unwrap()
}

#[test]
fn js_body_imports_and_calls_respect_scope() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("tax.js"), "import { rate } from './rates.js';\nexport function computeTax(amount, region, year) {\n  return amount * rate(region, year);\n}\n").unwrap();
    fs::write(src.join("pricing.js"), "import { computeTax } from './tax.js';\nconst tax = computeTax(subtotalCents, region, year);\n// computeTax(fake)\n").unwrap();
    fs::write(src.join("skip.js"), "computeTax(excluded);").unwrap();
    fs::write(dir.path().join("outside.js"), "computeTax(outside);").unwrap();
    let text = output(inspect(&dir, "computeTax").args(["src", "-g", "!skip.js"]));
    for part in [
        "impact:",
        "src/tax.js:2",
        "return amount * rate",
        "from './rates.js'",
        "src/pricing.js:2",
        "computeTax(subtotalCents, region, year)",
        "src/pricing.js:1",
        "1 dependent file",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    for part in ["excluded", "outside", "fake"] {
        assert!(!text.contains(part), "{text}");
    }
}

#[test]
fn trace_includes_local_data_dependencies_and_enclosing_caller() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("tax.js"), "const unused = require('./unused');\nconst rules = JSON.parse(fs.readFileSync('config.json'));\nfunction due(amount) {\n  const result = amount * rules.rate;\n  return result;\n}\n").unwrap();
    fs::write(
        dir.path().join("order.js"),
        "import {due} from './tax.js';\nfunction total(amount) {\n  return due(amount);\n}\n",
    )
    .unwrap();
    let compact = output(&mut inspect(&dir, "due"));
    assert!(compact.contains("order.js:3 in total"), "{compact}");
    assert!(compact.contains("config.json"), "{compact}");
    assert!(!compact.contains("./unused"), "{compact}");
    let full = output(inspect(&dir, "due").arg("--all"));
    assert!(full.contains("./unused"), "{full}");
    assert!(full.contains("dependent files\n  order.js"), "{full}");
}

#[test]
fn dependencies_are_opt_in_bounded_and_limited_to_the_walk() {
    let dir = tempdir().unwrap();
    // A skipped file makes impact partial without invalidating other bindings.
    fs::File::create(dir.path().join("large.bin"))
        .unwrap()
        .set_len(2 * 1024 * 1024)
        .unwrap();
    let src = dir.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(
        src.join("charge.js"),
        r#"const { round } = require('./money');
const config = JSON.parse(fs.readFileSync(path.join(__dirname, '../settings.json'), 'utf8'));
function charge(price, country) {
    if (config.enabled) return round(price * config.rates[country]);
    return config.label;
}
"#,
    )
    .unwrap();
    fs::write(
        src.join("money.js"),
        "function round(x) { return Math.round(x); }\nfunction privateInfo() { return 9999; }",
    )
    .unwrap();
    fs::write(
        dir.path().join("settings.json"),
        r#"{"rates":{"CH":0.08,"NL":0.21},"enabled":true,"label":"do-not-print","unrelated":9999}"#,
    )
    .unwrap();
    let plain = output(&mut inspect(&dir, "charge"));
    assert!(!plain.contains("0.21") && !plain.contains("Math.round"));
    let text = output(inspect(&dir, "charge").arg("-d"));
    for part in ["Math.round", "0.21", "enabled = true"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(
        !text.contains("do-not-print") && !text.contains("9999"),
        "{text}"
    );
    let scoped = output(inspect(&dir, "charge").args(["--deps", "src"]));
    assert!(
        scoped.contains("Math.round") && !scoped.contains("0.21"),
        "{scoped}"
    );
    let excluded = output(inspect(&dir, "charge").args(["-d", "-g", "!money.js", "-g", "!*.json"]));
    assert!(
        !excluded.contains("Math.round") && !excluded.contains("0.21"),
        "{excluded}"
    );
}

#[test]
fn rust_ambiguity_and_missing() {
    let dir = tempdir().unwrap();
    for name in ["a.rs", "b.rs"] {
        fs::write(dir.path().join(name), "use crate::math::double;\npub fn price(x: i32) -> i32 {\n    double(x)\n}\nfn main() { price(42); }\n").unwrap();
    }
    let text = output(&mut inspect(&dir, "price"));
    for part in [
        "ambiguous",
        "a.rs:2",
        "b.rs:2",
        "double(x)",
        "use crate::math::double",
        "a.rs:5 in main",
        "price(42)",
    ] {
        assert!(text.contains(part), "{text}");
    }
    let missing = inspect(&dir, "absent").assert().code(1);
    assert!(
        String::from_utf8_lossy(&missing.get_output().stderr).contains("no declarations"),
        "{:?}",
        missing.get_output()
    );
}

#[test]
fn dependency_context_respects_byte_limit_and_skips_ambiguous_relative_reads() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("settings.json"), r#"{"rate":911}"#).unwrap();
    fs::write(dir.path().join("settings.json"), r#"{"rate":512}"#).unwrap();
    let values = (0..6)
        .map(|i| (format!("key{i}"), serde_json::json!({("x".repeat(220)): i})))
        .collect::<serde_json::Map<_, _>>();
    fs::write(
        src.join("values.json"),
        serde_json::to_vec(&values).unwrap(),
    )
    .unwrap();
    fs::write(
        src.join("price.js"),
        r#"const settings = JSON.parse(fs.readFileSync('settings.json', 'utf8'));
const config = require('./values.json');
function price() {
  return [settings.rate, config.key0, config.key1, config.key2, config.key3, config.key4, config.key5];
}
"#,
    ).unwrap();
    let result = output(inspect(&dir, "price").arg("-d"));
    let (_, context) = result
        .split_once("local dependencies (heuristic)\n")
        .unwrap();
    let rows = context
        .lines()
        .take_while(|s| s.starts_with("  "))
        .collect::<Vec<_>>();
    assert!(rows.len() >= 2, "{result}");
    assert!(rows.iter().map(|row| row.len() + 1).sum::<usize>() <= 1024);
    assert!(!context.contains("rate ="), "{result}");
}

#[test]
fn many_calls_are_bounded_and_all_recovers_tail() {
    let dir = tempdir().unwrap();
    let mut source = String::from("function ping() {}\n");
    for i in 0..100 {
        source.push_str(&format!("ping({i});\n"));
    }
    fs::write(dir.path().join("x.js"), source).unwrap();
    let text = output(&mut inspect(&dir, "ping"));
    assert!(
        text.contains("100 likely call sites")
            && text.contains("--all")
            && !text.contains("ping(99)"),
        "{text}"
    );
    assert!(
        output(inspect(&dir, "ping").args(["--budget", "300", "--page", "2"])).contains("ping(")
    );
    assert!(output(inspect(&dir, "ping").arg("--all")).contains("x.js:101  ping(99)"));
}

/// `src/pricing.js` imports `src/tax.js`; nothing declares `pricing`.
fn pricing() -> TempDir {
    let dir = tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(
        src.join("pricing.js"),
        "import { computeTax } from './tax.js';\nimport rates from './rates.js';\n\nexport function total(cents) {\n  return cents + computeTax(cents, rates);\n}\n",
    )
    .unwrap();
    fs::write(
        src.join("tax.js"),
        "export function computeTax(amount, rates) {\n  return amount * rates.ch;\n}\n",
    )
    .unwrap();
    fs::write(src.join("rates.js"), "export default { ch: 0.081 };\n").unwrap();
    // Not source files.
    fs::write(dir.path().join("pricing.md"), "# Notes\n").unwrap();
    fs::write(dir.path().join("pricing.json"), "{}").unwrap();
    dir
}

fn missing(cmd: &mut Command) -> String {
    String::from_utf8(cmd.assert().code(1).get_output().stderr.clone()).unwrap()
}

#[test]
fn a_file_name_without_a_declaration_shows_the_file() {
    let dir = pricing();
    let text = output(&mut inspect(&dir, "pricing"));
    assert!(
        text.starts_with(
            "no declaration \"pricing\"; file src/pricing.js\n1: import { computeTax } from './tax.js';\n"
        ),
        "{text}"
    );
    assert!(text.ends_with("6: }\n"), "{text}");
    assert!(!text.contains("impact:"), "{text}");
    let deps = output(inspect(&dir, "pricing").arg("-d"));
    let (_, context) = deps
        .split_once("local dependencies (heuristic)\n")
        .unwrap_or_else(|| panic!("{deps}"));
    assert_eq!(
        context,
        "  src/tax.js:1  export function computeTax(amount, rates) { return amount * rates.ch; }\n  src/rates.js\n"
    );
    let json: serde_json::Value =
        serde_json::from_str(&output(inspect(&dir, "pricing").arg("--json"))).unwrap();
    assert_eq!(json["file"], "src/pricing.js", "{json}");
    assert_eq!(json["total"], 0, "{json}");
    assert!(json["output"].as_str().unwrap().contains("6: }"), "{json}");
    let json: serde_json::Value =
        serde_json::from_str(&output(inspect(&dir, "total").arg("--json"))).unwrap();
    assert!(json.get("file").is_none(), "{json}");
}

#[test]
fn references_to_a_file_name_stay_after_the_file() {
    let dir = pricing();
    fs::write(
        dir.path().join("src/main.js"),
        "pricing(1);\nconst alias = pricing;\n",
    )
    .unwrap();
    let text = output(&mut inspect(&dir, "pricing"));
    let file = text.find("6: }").unwrap_or_else(|| panic!("{text}"));
    for part in [
        "likely call sites",
        "src/main.js:1",
        "other references",
        "src/main.js:2",
    ] {
        assert!(text[file..].contains(part), "{part}: {text}");
    }
}

#[test]
fn a_declaration_wins_over_a_file() {
    let dir = pricing();
    fs::write(dir.path().join("src/total.js"), "export default 1;\n").unwrap();
    let text = output(&mut inspect(&dir, "total"));
    assert!(text.contains("declaration src/pricing.js:4"), "{text}");
    assert!(!text.contains("src/total.js"), "{text}");
}

#[test]
fn several_files_with_the_name_are_listed() {
    let dir = pricing();
    for i in 0..7 {
        let sub = dir.path().join(format!("m{i}"));
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("pricing.ts"), "export default 1;\n").unwrap();
    }
    let text = missing(&mut inspect(&dir, "pricing"));
    for part in [
        "no declarations for \"pricing\"",
        "files named \"pricing\"\n  m0/pricing.ts\n",
        "  +3 more (--all)",
        "narrow by path: bykit inspect pricing m0/pricing.ts",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(!text.contains("export default"), "{text}");
    assert!(missing(inspect(&dir, "pricing").arg("--all")).contains("src/pricing.js"));
    let narrowed = output(inspect(&dir, "pricing").arg("m0/pricing.ts"));
    assert!(narrowed.contains("1: export default 1;"), "{narrowed}");
}

#[test]
fn only_an_unqualified_name_in_scope_after_a_complete_scan_finds_a_file() {
    let dir = pricing();
    fs::create_dir(dir.path().join("other")).unwrap();
    fs::write(dir.path().join(".gitignore"), "ignored/\n").unwrap();
    fs::create_dir(dir.path().join("ignored")).unwrap();
    fs::write(dir.path().join("ignored/hidden.js"), "export default 1;\n").unwrap();
    let plain = "impact: 0 declarations, 0 likely call sites, 0 other references (heuristic)\n";
    for (name, args) in [
        ("absent", &[][..]),
        ("Pricing", &[]),
        ("pricin", &[]),
        ("hidden", &[]),
        ("pricing", &["other"]),
        ("pricing", &["-g", "!pricing.js"]),
        ("src.pricing", &[]),
        ("src::pricing", &[]),
    ] {
        let text = missing(inspect(&dir, name).args(args));
        assert!(
            text.starts_with(plain) && text.contains("no declarations for"),
            "{name} {args:?}: {text}"
        );
        assert!(!text.contains("file"), "{name} {args:?}: {text}");
    }
    // A skipped file can hold the declaration: the file still shows, with a warning.
    fs::File::create(dir.path().join("large.js"))
        .unwrap()
        .set_len(2 * 1024 * 1024)
        .unwrap();
    let output = inspect(&dir, "pricing").assert().success();
    let text = String::from_utf8_lossy(&output.get_output().stdout).into_owned();
    assert!(
        text.starts_with("no declaration \"pricing\" found (partial scan); file src/pricing.js\n")
            && text.contains("skipped"),
        "{text}"
    );
}

#[test]
fn a_large_file_shows_its_start_and_the_command_for_the_rest() {
    let dir = tempdir().unwrap();
    let mut source = String::from("\n");
    for i in 0..200 {
        source.push_str(&format!("// row {i:03} {}\n", "y".repeat(40)));
    }
    fs::write(dir.path().join("big.js"), &source).unwrap();
    fs::write(dir.path().join("use.js"), "use(big);\n").unwrap();
    let text = output(&mut inspect(&dir, "big"));
    assert!(text.chars().count() <= 4000, "{text}");
    assert!(!text.contains("--page"), "{text}");
    assert!(text.ends_with("use.js:1  use(big);\n"), "{text}");
    let (_, rest) = text
        .split_once("rest: bykit read big.js --lines ")
        .unwrap_or_else(|| panic!("{text}"));
    let range = rest.lines().next().unwrap();
    let start: usize = range.strip_suffix(":201").unwrap().parse().unwrap();
    // Every line before the range is shown whole.
    for (i, line) in source.lines().enumerate().take(start - 1) {
        assert!(
            text.contains(&format!("\n{}: {line}\n", i + 1)),
            "{i}: {text}"
        );
    }
    let all = output(inspect(&dir, "big").arg("--all"));
    assert!(all.contains("201: // row 199"), "{all}");
}

fn shop() -> TempDir {
    let dir = tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(".gitignore", "node_modules/\nsecret.js\n");
    write("README.md", "Run the payment tests.\n");
    write("node_modules/payment/index.js", "export default 1;\n");
    write("secret.js", "export default 1;\n");
    write(
        "src/money.js",
        "export function cents(a) {\n  return a;\n}\n",
    );
    write("src/modules/payments/service.js", "const x = 1;\n");
    write("src/modules/payments/view.js", "const y = 1;\n");
    write("src/modules/tax/my rules.js", "const z = 1;\n");
    write("test/Payments.test.js", "const t = 1;\n");
    dir
}

#[test]
fn a_folder_lists_its_files_by_folder_without_ignored_ones() {
    let dir = shop();
    let all = "directory . (7 files)\n\
        .gitignore README.md\n\
        src/ money.js\n\
        src/modules/payments/ service.js view.js\n\
        src/modules/tax/ \"my rules.js\"\n\
        test/ Payments.test.js\n";
    assert_eq!(output(&mut inspect(&dir, ".")), all);
    assert_eq!(
        output(&mut inspect(&dir, "src")),
        "directory src (4 files)\n\
        src/ money.js\n\
        src/modules/payments/ service.js view.js\n\
        src/modules/tax/ \"my rules.js\"\n"
    );
    let nested = "directory src/modules/payments (2 files)\n\
        src/modules/payments/ service.js view.js\n";
    for name in ["src/modules/payments", "./src/modules/payments/"] {
        assert_eq!(output(&mut inspect(&dir, name)), nested, "{name}");
    }
    #[cfg(windows)]
    assert_eq!(output(&mut inspect(&dir, r"src\modules\payments")), nested);
    let globbed = output(inspect(&dir, "src").args(["-g", "!view.js"]));
    assert!(
        globbed.starts_with("directory src (3 files)\n") && !globbed.contains("view.js"),
        "{globbed}"
    );
    let value: serde_json::Value =
        serde_json::from_str(&output(inspect(&dir, "src/modules").arg("--json"))).unwrap();
    assert_eq!(value["directory"], "src/modules");
    assert_eq!(value["files"], 3);
    assert_eq!(value["total"], 3);
    assert_eq!(value["pages"], 1);
    assert!(value.get("omittedFiles").is_none(), "{value}");
    assert!(value["output"]
        .as_str()
        .unwrap()
        .starts_with("directory src/modules (3 files)\n"));
    fs::create_dir(dir.path().join("empty")).unwrap();
    assert_eq!(
        output(&mut inspect(&dir, "empty")),
        "directory empty (0 files)\n"
    );
}

#[test]
fn a_long_folder_listing_keeps_the_count_and_names_every_folder() {
    let dir = tempdir().unwrap();
    for folder in ["alpha", "beta", "gamma"] {
        fs::create_dir(dir.path().join(folder)).unwrap();
        let files = if folder == "beta" { 80 } else { 2 };
        for i in 0..files {
            fs::write(dir.path().join(format!("{folder}/file-{i:02}.js")), "").unwrap();
        }
    }
    let text = output(inspect(&dir, ".").args(["--budget", "400"]));
    assert!(text.chars().count() <= 400, "{text}");
    for part in [
        "directory . (84 files)\n",
        "\nalpha/ file-00.js file-01.js\n",
        "\nbeta/ (80 files)\n",
        "\ngamma/ file-00.js file-01.js\n",
        "\n80 file names not shown (--all), or list one folder: bykit inspect FOLDER\n",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    let all = output(inspect(&dir, ".").args(["--budget", "400", "--all"]));
    assert!(
        all.contains("file-79.js") && !all.contains("not shown"),
        "{all}"
    );
    let value: serde_json::Value = serde_json::from_str(&output(
        inspect(&dir, ".").args(["--budget", "600", "--json"]),
    ))
    .unwrap();
    assert_eq!(value["files"], 84);
    assert_eq!(value["omittedFiles"], 80);
    assert_eq!(value["pages"], 1);
}

#[test]
fn a_file_path_shows_the_file() {
    let dir = shop();
    let shown = "file src/money.js\n1: export function cents(a) {\n2:   return a;\n3: }\n";
    for name in ["src/money.js", "./src/money.js"] {
        assert_eq!(
            output(&mut inspect(&dir, name)).trim_end(),
            shown.trim_end()
        );
    }
    #[cfg(windows)]
    assert_eq!(
        output(&mut inspect(&dir, r"src\money.js")).trim_end(),
        shown.trim_end()
    );
    // A bare file name with its extension, which nothing declares.
    let text = output(&mut inspect(&dir, "README.md"));
    assert!(
        text.starts_with("file README.md\n1: Run the payment tests."),
        "{text}"
    );
    let value: serde_json::Value =
        serde_json::from_str(&output(inspect(&dir, "src/money.js").arg("--json"))).unwrap();
    assert_eq!(value["file"], "src/money.js");
    assert!(value.get("total").is_none(), "{value}");
}

#[test]
fn a_file_path_with_deps_shows_local_dependencies() {
    let dir = pricing();
    let text = output(inspect(&dir, "src/pricing.js").arg("-d"));
    assert!(text.starts_with("file src/pricing.js\n"), "{text}");
    assert!(
        text.contains("local dependencies (heuristic)\n  src/tax.js:1  export function computeTax"),
        "{text}"
    );
}

#[test]
fn a_declaration_wins_over_a_folder() {
    let dir = shop();
    fs::create_dir(dir.path().join("cents")).unwrap();
    fs::write(dir.path().join("cents/a.txt"), "").unwrap();
    let text = output(&mut inspect(&dir, "cents"));
    assert!(text.contains("declaration src/money.js:1"), "{text}");
    assert!(!text.contains("directory"), "{text}");
    assert_eq!(
        output(&mut inspect(&dir, "./cents")),
        "directory cents (1 file)\ncents/ a.txt\n"
    );
}

#[test]
fn a_word_near_a_name_lists_folders_then_files() {
    let dir = shop();
    // The reference in README.md: exit code 0, as before.
    let text = output(&mut inspect(&dir, "payment"));
    assert!(
        text.starts_with(
            "impact: 0 declarations, 0 likely call sites, 1 other reference (heuristic)\n\
             no declarations for \"payment\"\n\
             paths containing \"payment\"\n  \
             src/modules/payments/ (2 files)\n  \
             test/Payments.test.js\n\
             other references\n  README.md:1"
        ),
        "{text}"
    );
    assert!(!text.contains("node_modules"), "{text}");
    // No reference has this spelling: exit code 1, as before.
    let value: serde_json::Value =
        serde_json::from_str(&missing(inspect(&dir, "PAYMENT").arg("--json"))).unwrap();
    assert_eq!(
        value["similarPaths"],
        serde_json::json!(["src/modules/payments/", "test/Payments.test.js"])
    );
    assert!(value.get("similarOmitted").is_none(), "{value}");
    for i in 0..10 {
        fs::write(dir.path().join(format!("src/payment-{i}.js")), "").unwrap();
    }
    let many = output(&mut inspect(&dir, "payment"));
    assert!(many.contains("  +4 more (--all)\n"), "{many}");
    assert!(output(inspect(&dir, "payment").arg("--all")).contains("src/payment-9.js"));
    let nothing = missing(&mut inspect(&dir, "refund"));
    assert!(!nothing.contains("paths containing"), "{nothing}");
}

#[test]
fn a_path_that_does_not_exist_names_the_closest_ones() {
    let dir = shop();
    // The symbol scan would look for `js` here.
    assert_eq!(
        missing(&mut inspect(&dir, "src/payments.js")),
        "no file \"src/payments.js\"\n\
        paths containing \"payments\"\n  \
        src/modules/payments/ (2 files)\n  \
        test/Payments.test.js\n"
    );
    // A file of this name in another folder comes before its stem.
    assert_eq!(
        missing(&mut inspect(&dir, "lib/money.js")),
        "no file \"lib/money.js\"\npaths containing \"money.js\"\n  src/money.js\n"
    );
    assert_eq!(
        missing(&mut inspect(&dir, "src/refund.js")),
        "no file \"src/refund.js\"\n"
    );
    let folder = missing(&mut inspect(&dir, "src/modules/payment"));
    assert!(
        folder.contains("paths containing \"payment\"\n  src/modules/payments/ (2 files)\n"),
        "{folder}"
    );
    let value: serde_json::Value =
        serde_json::from_str(&missing(inspect(&dir, "lib/money.js").arg("--json"))).unwrap();
    assert_eq!(value["similarPaths"], serde_json::json!(["src/money.js"]));
}
