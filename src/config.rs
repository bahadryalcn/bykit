use crate::{
    files::{commit, Document},
    input, Result,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::PathBuf};

#[derive(Default)]
pub struct Config {
    pub budget: usize,
    pub stats_enabled: bool,
    pub format: Option<Format>,
    pub warning: String,
    pub checks: BTreeMap<String, Vec<String>>,
}
#[derive(Deserialize)]
pub struct Format {
    pub command: Vec<String>,
    pub extensions: Vec<String>,
}

fn user_path() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }
    .map(|p| p.join("bykit/bykit.json"))
}
fn merge(target: &mut Value, source: Value) {
    if let (Some(to), Some(from)) = (target.as_object_mut(), source.as_object()) {
        for (key, value) in from {
            if let Some(existing) = to.get_mut(key) {
                merge(existing, value.clone());
            } else {
                to.insert(key.clone(), value.clone());
            }
        }
    } else {
        *target = source;
    }
}
fn unknown(value: &Value, prefix: &str, result: &mut Vec<String>) {
    let allowed: &[&str] = match prefix {
        "" => &["budget", "format", "checks", "decision", "stats"],
        "format" => &["command", "extensions"],
        "checks" => return,
        "decision" => &["sources"],
        "stats" => &["enabled"],
        "decision.sources[]" => &["id", "endpoint", "model", "threshold"],
        _ => return,
    };
    if let Some(map) = value.as_object() {
        for (key, value) in map {
            let path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            if !allowed.contains(&key.as_str()) {
                result.push(path);
            } else if path == "decision.sources" {
                if let Some(sources) = value.as_array() {
                    for source in sources {
                        unknown(source, "decision.sources[]", result);
                    }
                }
            } else {
                unknown(value, &path, result);
            }
        }
    }
}
pub fn load() -> Result<Config> {
    let cwd = std::env::current_dir()?;
    let project = cwd
        .ancestors()
        .map(|p| p.join("bykit.json"))
        .find(|p| p.is_file());
    let mut value = json!({"budget": 4000, "stats": {"enabled": true}});
    let mut warnings = Vec::new();
    for path in user_path().into_iter().chain(project) {
        if !path.exists() {
            continue;
        }
        let bytes = fs::read(&path)?;
        let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
        let next: Value = serde_json::from_slice(bytes)?;
        if !next.is_object() {
            return Err(input(format!(
                "{}: config must be an object",
                crate::files::display(&path)
            )));
        }
        unknown(&next, "", &mut warnings);
        merge(&mut value, next);
    }
    let budget = value["budget"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| input("budget must be a nonnegative integer"))?;
    let stats_enabled = value["stats"]["enabled"]
        .as_bool()
        .ok_or_else(|| input("stats.enabled must be boolean"))?;
    let format = value
        .get("format")
        .map(|v| serde_json::from_value::<Format>(v.clone()))
        .transpose()?;
    if format.as_ref().is_some_and(|f| f.command.is_empty()) {
        return Err(input("format.command must not be empty"));
    }
    warnings.sort();
    warnings.dedup();
    Ok(Config {
        budget,
        stats_enabled,
        format,
        checks: value
            .get("checks")
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()?
            .unwrap_or_default(),
        warning: if warnings.is_empty() {
            String::new()
        } else {
            format!(
                "warning: unknown config keys ignored: {}",
                warnings.join(", ")
            )
        },
    })
}

const BLOCK_START: &str =
    "Never write files with Python, Node or shell scripts or heredocs: they change line endings.";
const BLOCK: &str = "Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`), big files (`read`), JSON and locale keys
(`json`, `--has` checks keys across files), SQLite (`sql`), long command output (`run -- <cmd>`),
long diffs (`diff`) and PNGs (`shot`).
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is paged: narrow by path first, then `--page N`; `--all` only when needed.";
const SECOND_BLOCK_START: &str = "Use bykit when available and suitable for the operation.";
const PREVIOUS_BLOCK_START: &str =
    "Never write Python, Node or shell scripts to edit, search or inspect files.";
const LEGACY_BLOCK_START: &str =
    "Use `bykit` for file work instead of writing Python/Node/shell scripts:";
const BLOCK_TOOLS: &str = "`bykit read` for big files,
`bykit diff` for long diffs, `bykit run -- <cmd>` for long command output,
`bykit find` for searches that may return many results (usage counts,
repo-wide scans, before a bulk change), `bykit edit`/`replace` for multi-place
edits, `bykit json` for JSON (`--has` checks keys across locale files), `bykit sql` for SQLite, `bykit shot` for screenshots.";
const BLOCK_PAGING: &str = "Output is paged: narrow by path first, then
`--page N`; `--all` only when the task needs every result.";

pub fn init() -> Result<String> {
    let cwd = std::env::current_dir()?;
    let root = cwd
        .ancestors()
        .find(|p| p.join(".git").exists())
        .ok_or_else(|| input("init requires a Git repository"))?;
    let mut docs = BTreeMap::new();
    let config_path = root.join("bykit.json");
    if !config_path.exists() {
        let mut config = json!({"budget": 4000, "stats": {"enabled": true}});
        let package = root.join("package.json");
        if package.is_file() {
            let package: Value = serde_json::from_slice(&fs::read(package)?)?;
            let manager = if root.join("pnpm-lock.yaml").exists() {
                "pnpm"
            } else if root.join("yarn.lock").exists() {
                "yarn"
            } else if root.join("bun.lock").exists() || root.join("bun.lockb").exists() {
                "bun"
            } else {
                "npm"
            };
            let mut checks = serde_json::Map::new();
            for (key, candidates) in [
                ("changed", &["check:changed"][..]),
                ("full", &["check:web", "check", "test"][..]),
            ] {
                if let Some(script) = candidates
                    .iter()
                    .find(|s| package["scripts"][**s].is_string())
                {
                    checks.insert(key.into(), json!([manager, "run", script]));
                }
            }
            if !checks.is_empty() {
                config["checks"] = Value::Object(checks);
            }
        }
        docs.insert(
            config_path,
            Document::new(format!("{}\n", serde_json::to_string_pretty(&config)?)),
        );
    }
    let block = format!("{BLOCK_START}\n{BLOCK}");
    // Generated blocks of earlier versions; `init` refreshes them once.
    let previous_blocks = [
        format!(
            "{SECOND_BLOCK_START}\nOtherwise use a suitable tool, including read-only Python, Node or shell commands.\n\
             For authorized edits, patches and scoped scripts (including heredocs) are fine.\n\
             Preserve encoding, line endings and unrelated edits, and review the diff after writing.\n\
             {BLOCK_TOOLS}\n{BLOCK_PAGING}"
        ),
        format!(
            "{PREVIOUS_BLOCK_START}\nUse bykit where output is large or edits are bulk: {BLOCK_TOOLS}\n\
             For a single definition or a one-place edit,\nyour own tools are enough. {BLOCK_PAGING}"
        ),
    ];
    for name in ["AGENTS.md", "CLAUDE.md"] {
        let path = root.join(name);
        if path.is_file() {
            let mut doc = Document::load(&path)?;
            if let Some(previous) = previous_blocks
                .iter()
                .find(|b| doc.text.contains(b.as_str()))
            {
                doc.text = doc.text.replace(previous.as_str(), &block);
            } else {
                // Customized older guidance belongs to the repository owner.
                let starts = [
                    BLOCK_START,
                    SECOND_BLOCK_START,
                    PREVIOUS_BLOCK_START,
                    LEGACY_BLOCK_START,
                ];
                if starts.iter().any(|line| doc.text.contains(line)) {
                    continue;
                }
                doc.text = format!("{}\n\n{block}\n", doc.text.trim_end());
            }
            docs.insert(path, doc);
        }
    }
    commit(&docs)?;
    if docs.is_empty() {
        Ok("Already initialized; no changes".into())
    } else {
        Ok(docs
            .keys()
            .map(|p| format!("updated {}", crate::files::display(p)))
            .collect::<Vec<_>>()
            .join("\n"))
    }
}
