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
