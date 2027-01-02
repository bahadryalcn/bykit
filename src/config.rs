use crate::{
    files::{commit, Document},
    input, Error, Result,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// A host already supplied the CLI card for this provider process. This only
/// affects startup text, never tool availability, permission checks or hooks.
pub(crate) fn host_guided() -> bool {
    std::env::var_os("BYKIT_HOST_GUIDED").is_some_and(|v| v == "1")
}

#[derive(Default)]
pub struct Config {
    pub budget: usize,
    pub explicit_budget: bool,
    pub stats_enabled: bool,
    pub format: Option<Format>,
    pub warning: String,
    pub checks: BTreeMap<String, CheckEntry>,
    /// The directory of the project bykit.json, if there is one: `paths` of checks are relative
    /// to it.
    pub project_dir: Option<PathBuf>,
    /// `ask.command` from the user config, never from a project's: it runs a program.
    /// `None` when unset, `Some(Err(message))` when malformed, which only `ask` reports.
    pub ask: Option<std::result::Result<Vec<String>, String>>,
}
impl Config {
    /// The command of a check. An unknown name's error lists the known names on its second
    /// line, because stats take the reason from the first.
    pub fn check(&self, name: &str) -> Result<&[String]> {
        const SHOWN: usize = 20;
        if let Some(entry) = self.checks.get(name) {
            return Ok(&entry.command);
        }
        let names: Vec<&str> = self.checks.keys().map(String::as_str).collect();
        let known = if names.is_empty() {
            "no checks are configured (`checks` in bykit.json)".into()
        } else if names.len() > SHOWN {
            let more = names.len() - SHOWN;
            format!("checks: {} and {more} more", names[..SHOWN].join(", "))
        } else {
            format!("checks: {}", names.join(", "))
        };
        Err(input(format!("unknown check: {name}\n{known}")))
    }
    /// The program and arguments `ask` runs, at least one, none empty. A missing or
    /// malformed setting is an input error with the stats reason `config`.
    pub fn ask_command(&self) -> Result<&[String]> {
        let message = match &self.ask {
            Some(Ok(command)) => return Ok(command),
            Some(Err(message)) => message.clone(),
            None => {
                let place = user_path()
                    .filter(|path| path.is_absolute())
                    .map_or_else(String::new, |p| format!(" ({})", crate::files::display(&p)));
                format!("ask needs ask.command in the user config{place}, such as {ASK_EXAMPLE}")
            }
        };
        Err(Error {
            reason: Some("config"),
            ..input(message)
        })
    }
}
/// One entry of `checks`: either a bare command array, or
/// `{"command": [...], "paths": ["src/**"]}`, where `paths` are glob patterns relative to the
/// bykit.json that `check --changed` matches against the changed files.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct CheckEntry {
    pub command: Vec<String>,
    pub paths: Vec<String>,
}

fn strings(value: &Value) -> Option<Vec<String>> {
    serde_json::from_value::<Vec<String>>(value.clone()).ok()
}

/// The `checks` object. Unknown keys of an entry are warnings; a wrong type is an error.
fn parse_checks(
    value: Option<&Value>,
    warnings: &mut Vec<String>,
) -> Result<BTreeMap<String, CheckEntry>> {
    let mut checks = BTreeMap::new();
    let Some(value) = value else {
        return Ok(checks);
    };
    let Some(map) = value.as_object() else {
        return Err(input("checks must be an object of name: command"));
    };
    for (name, entry) in map {
        let parsed = if let Some(map) = entry.as_object() {
            for key in map.keys() {
                if key != "command" && key != "paths" {
                    warnings.push(format!("checks.{name}.{key}"));
                }
            }
            let command = map.get("command").and_then(strings).ok_or_else(|| {
                input(format!(
                    "checks.{name}.command must be an array of strings, such as [\"npm\", \"test\"]"
                ))
            })?;
            let paths = match map.get("paths") {
                None => Vec::new(),
                Some(paths) => strings(paths)
                    .filter(|paths| !paths.iter().any(|p| p.trim().is_empty()))
                    .ok_or_else(|| {
                        input(format!(
                            "checks.{name}.paths must be an array of glob patterns, such as [\"src/**\"]"
                        ))
                    })?,
            };
            CheckEntry { command, paths }
        } else {
            let command = strings(entry).ok_or_else(|| {
                input(format!(
                    "checks.{name} must be an array of strings or {{\"command\": [...], \"paths\": [...]}}"
                ))
            })?;
            CheckEntry {
                command,
                paths: Vec::new(),
            }
        };
        checks.insert(name.clone(), parsed);
    }
    Ok(checks)
}

const ASK_EXAMPLE: &str = r#"{"ask": {"command": ["node", "C:/tools/ask.mjs"]}}"#;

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
/// The user file's `ask` value; an object without `command` sets nothing.
fn ask_command(ask: &Value, path: &Path) -> Option<std::result::Result<Vec<String>, String>> {
    let command = if ask.is_object() {
        ask.get("command")?
    } else {
        ask
    };
    let argv = serde_json::from_value::<Vec<String>>(command.clone())
        .ok()
        .filter(|argv| ask.is_object() && !argv.is_empty() && !argv.iter().any(String::is_empty));
    Some(argv.ok_or_else(|| {
        format!(
            "{}: ask.command must be a non-empty array of non-empty strings, such as {ASK_EXAMPLE}",
            crate::files::display(path)
        )
    }))
}
fn same_file(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).is_ok_and(|a| fs::canonicalize(b).is_ok_and(|b| a == b))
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
        "ask" => &["command"],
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
        .find(|p| !absent(p) && p.is_file());
    load_from(user_path(), project)
}
/// Whether nothing at all is at `path`; `false` means "look". Every call looks for bykit.json
/// in each folder up to the drive root. On Windows the open behind `Path::is_file` costs about
/// ten times more there than one attribute query, which also gives a certain "not found".
#[cfg(windows)]
pub(crate) fn absent(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND},
        Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES},
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // std opens a relative or long (248 units with the NUL) path in its full `\\?\` form and
    // every other path as it is: only the latter names the same file here.
    if !path.is_absolute() || wide.len() >= 248 {
        return false;
    }
    // SAFETY: the path ends in NUL and outlives the call.
    unsafe {
        GetFileAttributesW(wide.as_ptr()) == INVALID_FILE_ATTRIBUTES
            && matches!(GetLastError(), ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND)
    }
}
#[cfg(not(windows))]
pub(crate) fn absent(_: &Path) -> bool {
    false
}
fn load_from(user: Option<PathBuf>, project: Option<PathBuf>) -> Result<Config> {
    // A relative user path (from an empty or relative APPDATA, XDG_CONFIG_HOME or HOME)
    // points into the current directory, maybe a checkout, so its `ask` is not trusted.
    let trusted = user.clone().filter(|path| path.is_absolute());
    let mut value = json!({"budget": 4000, "stats": {"enabled": true}});
    let mut explicit_budget = false;
    let mut warnings = Vec::new();
    let (mut ask, mut ask_ignored) = (None, false);
    let project_dir = project
        .as_deref()
        .filter(|path| path.is_file())
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    let paths = user.into_iter().map(|path| (path, true));
    for (path, is_user) in paths.chain(project.map(|path| (path, false))) {
        if absent(&path) || !path.exists() {
            continue;
        }
        let bytes = fs::read(&path)?;
        let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
        let mut next: Value = serde_json::from_slice(bytes)?;
        let Some(map) = next.as_object_mut() else {
            return Err(input(format!(
                "{}: config must be an object",
                crate::files::display(&path)
            )));
        };
        // Taken out before the merge, so no project value can reach the merged config.
        if let Some(found) = map.shift_remove("ask") {
            if is_user && trusted.is_some() {
                unknown(&found, "ask", &mut warnings);
                ask = ask_command(&found, &path);
            } else if !trusted.as_deref().is_some_and(|t| same_file(t, &path)) {
                ask_ignored = true;
            }
        }
        explicit_budget |= map.contains_key("budget");
        unknown(&next, "", &mut warnings);
        merge(&mut value, next);
    }
    let checks = parse_checks(value.get("checks"), &mut warnings)?;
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
    let mut warning = Vec::new();
    if !warnings.is_empty() {
        warning.push(format!(
            "warning: unknown config keys ignored: {}",
            warnings.join(", ")
        ));
    }
    if ask_ignored {
        warning.push(
            "warning: ask.command in a project bykit.json is ignored (user config only)".into(),
        );
    }
    Ok(Config {
        explicit_budget,
        budget,
        stats_enabled,
        format,
        checks,
        project_dir,
        warning: warning.join("\n"),
        ask,
    })
}

const BLOCK_START: &str =
    "Never write files with Python, Node or shell scripts or heredocs: they change line endings.";
const BLOCK: &str = "Edit with your own edit tool or `bykit edit`/`bykit replace`. See `bykit edit -h` for patch examples.
Bykit first. Search with `bykit find -e PAT -- PATH` (-c counts matching lines). Read with `bykit read FILE`, `--outline` or `bykit read a.ts:40-90 b.ts:10-30`.
Orient with `map`, `symbol NAME`, `refs NAME`, `deps FILE`, `history FILE` or `diff`.
Start tests and builds with `bykit run -- CMD`. `bykit log` finds diagnostics in its saved `log:`.
Use `json` (`--has` for locale keys), `sql`, `http :PORT/path`, `env`, `shot`, `mv` (`--refs`) or `wait`.
Use `ask` only when the user says it is set up. See `bykit --help` for `batch`, `mcp` and other commands.
Narrow output or use `--page N`; pipes into `tail`, `head` or `grep` can hide the exit code. Use `--all` for complete output.
Read-only scripts only when no bykit command fits; name the gap.";
const NINTH_BLOCK: &str = "Edit with your own edit tool or `bykit edit`/`bykit replace`. See `bykit edit -h` for patch examples.
Search with `find` (`--max N`, `--files`). Read with `read`, `--outline` or `read a.ts:40-90 b.ts:10-30`.
Orient with `map`, `symbol NAME`, `refs NAME`, `deps FILE`, `history FILE` or `diff`.
Start tests and builds with `bykit run -- CMD`. `bykit log` finds diagnostics in its saved `log:`.
Use `json` (`--has` for locale keys), `sql`, `http :PORT/path`, `env`, `shot`, `mv` (`--refs`) or `wait`.
Use `ask` only when the user says it is set up. See `bykit --help` for `batch`, `mcp` and other commands.
Narrow output or use `--page N`; pipes into `tail`, `head` or `grep` can hide the exit code. Use `--all` for complete output.
Read-only scripts only when no bykit command fits; name the gap.";
const EIGHTH_BLOCK: &str = "Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`, `--max N`), big files (`read`, also
`read a.ts:40-90 b.ts:10-30`), JSON and locale keys (`json`, `--has` checks keys across files),
SQLite (`sql`), long command output (`run -- <cmd>`), long diffs (`diff`), PNGs (`shot`), moving
files (`mv`, `--refs` lists mentions of the old path) and waiting for a port, URL or file
(`wait`, not `sleep`).
Orient with `map` (repository overview), `symbol NAME` (declarations), `deps FILE` (imports and
importers) and `history FILE` (commits and blame). Also: `http :PORT/path` (local API),
`env` (.env keys, never values), `batch` (several read-only queries), `mcp` (MCP server).
Start tests and builds with `bykit run -- CMD`; `bykit log` finds diagnostics in its saved `log:`.
Use `run --all` only for complete output. Piping into `tail`, `head` or `grep` can hide a failing
exit code. Use `ask` for typed decisions only when the user says it is set up.
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is short and paged, so it needs no pipe. Narrow `find` with paths, `--glob '!*.test.*'`
or `--files`, then use `--page N`; `--all` only when needed.
`bykit --help` shows which command fits; read `bykit edit --help` before your first patch.";
/// The rest of the block that 0.3.3 and 0.4.0 wrote after `BLOCK_START`.
const SEVENTH_BLOCK: &str = "Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`), big files (`read`), JSON and locale keys
(`json`, `--has` checks keys across files), SQLite (`sql`), long command output (`run -- <cmd>`),
long diffs (`diff`), PNGs (`shot`), moving files (`mv`, `--refs` lists mentions of the old path)
and waiting for a port, URL or file (`wait`, not `sleep`).
Start tests and builds with `bykit run -- CMD`. For more context, use `bykit find` or
`bykit read --lines` on the saved `log:` path. Use `run --all` only for complete output.
Piping into `tail`, `head` or `grep` can hide a failing exit code.
Use `ask` for typed decisions only when the user says it is set up.
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is short and paged, so it needs no pipe. Narrow `find` with paths, `--glob '!*.test.*'`
or `--files`, then use `--page N`; `--all` only when needed.
`bykit --help` shows which command fits; read `bykit edit --help` before your first patch.";
/// The rest of the block that 0.3.2 wrote after `BLOCK_START`.
const SIXTH_BLOCK: &str = "Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`), big files (`read`), JSON and locale keys
(`json`, `--has` checks keys across files), SQLite (`sql`), long command output (`run -- <cmd>`),
long diffs (`diff`), PNGs (`shot`), moving files (`mv`, `--refs` lists mentions of the old path)
and waiting for a port, URL or file (`wait`, not `sleep`).
Use `bykit run -- CMD`; do not pipe checks into `tail`, `head` or `grep` (that can hide a failing exit code).
Use `ask` for typed decisions only when the user says it is set up.
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is short and paged, so it needs no pipe. Narrow `find` with paths, `--glob '!*.test.*'`
or `--files`, then use `--page N`; `--all` only when needed.
`bykit --help` shows which command fits; read `bykit edit --help` before your first patch.";
/// The rest of the block that 0.3.1 wrote after `BLOCK_START`. Neither an earlier block nor
/// the current one may contain the other, or `init` would not settle.
const FIFTH_BLOCK: &str = "Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`), big files (`read`), JSON and locale keys
(`json`, `--has` checks keys across files), SQLite (`sql`), long command output (`run -- <cmd>`),
long diffs (`diff`), PNGs (`shot`), moving files (`mv`, `--refs` lists mentions of the old path)
and waiting for a port, URL or file (`wait`, not `sleep`).
Use `bykit run -- CMD`; do not pipe checks into `tail`, `head` or `grep` (that can hide a failing exit code).
Use `ask` for typed decisions only when the user says it is set up.
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is paged: narrow by path first, then `--page N`; `--all` only when needed.";
/// The same for 0.3.0.
const FOURTH_BLOCK: &str = "Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`), big files (`read`), JSON and locale keys
(`json`, `--has` checks keys across files), SQLite (`sql`), long command output (`run -- <cmd>`),
long diffs (`diff`), PNGs (`shot`), moving files (`mv`, `--refs` lists mentions of the old path)
and waiting for a port, URL or file (`wait`, not `sleep`).
Use `ask` for typed decisions only when the user says it is set up.
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is paged: narrow by path first, then `--page N`; `--all` only when needed.";
/// The same for 0.2.x.
const THIRD_BLOCK: &str = "Edit with your own edit tool or `bykit edit`/`bykit replace`.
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
const SKILL: &str = include_str!("../skills/bykit/SKILL.md");
const BLOCK_STARTS: [&str; 4] = [
    BLOCK_START,
    SECOND_BLOCK_START,
    PREVIOUS_BLOCK_START,
    LEGACY_BLOCK_START,
];

fn imports_agents(text: &str) -> bool {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .is_some_and(|line| matches!(line, "@AGENTS.md" | "@./AGENTS.md"))
}

pub fn bykit_block_status(path: &Path) -> (bool, bool) {
    Document::load(path).map_or((false, false), |doc| {
        if doc.text.contains(crate::setup::INSTRUCTIONS_START) {
            return (
                true,
                doc.text
                    .contains(&crate::setup::rendered_instruction_block()),
            );
        }
        let has_block = BLOCK_STARTS.iter().any(|start| doc.text.contains(start));
        if !has_block && path.ends_with("CLAUDE.md") && imports_agents(&doc.text) {
            return bykit_block_status(&path.with_file_name("AGENTS.md"));
        }
        (
            has_block,
            doc.text.contains(&format!("{BLOCK_START}\n{BLOCK}")),
        )
    })
}

fn previous_guidance() -> [String; 9] {
    // Generated blocks of earlier versions; `init` refreshes them once.
    [
        format!("{BLOCK_START}\n{NINTH_BLOCK}"),
        format!("{BLOCK_START}\n{EIGHTH_BLOCK}"),
        format!("{BLOCK_START}\n{SEVENTH_BLOCK}"),
        format!("{BLOCK_START}\n{SIXTH_BLOCK}"),
        format!("{BLOCK_START}\n{FIFTH_BLOCK}"),
        format!("{BLOCK_START}\n{FOURTH_BLOCK}"),
        format!("{BLOCK_START}\n{THIRD_BLOCK}"),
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
    ]
}

/// Only migrate a complete, unchanged init block on line boundaries.
pub(crate) fn generated_guidance(text: &str) -> Option<std::ops::Range<usize>> {
    std::iter::once(format!("{BLOCK_START}\n{BLOCK}"))
        .chain(previous_guidance())
        .find_map(|block| {
            let start = text.find(&block)?;
            let end = start + block.len();
            ((start == 0 || text[..start].ends_with('\n'))
                && (end == text.len() || text[end..].starts_with('\n')))
            .then_some(start..end)
        })
}

pub(crate) fn plan_init_into(
    root: &Path,
    install_skill: bool,
    include_claude_skill: bool,
    write_guidance: bool,
    docs: &mut BTreeMap<PathBuf, Document>,
    create_dirs: &mut Vec<PathBuf>,
) -> Result<()> {
    let config_path = root.join("bykit.json");
    if !config_path.exists() && !docs.contains_key(&config_path) {
        // The CLI already defaults to 4000. Writing it here would also opt
        // every freshly configured project into explicit MCP pagination.
        let mut config = json!({"stats": {"enabled": true}});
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
    if write_guidance {
        for name in ["AGENTS.md", "CLAUDE.md"] {
            let path = root.join(name);
            if path.is_file() {
                // One of them can be a link to the other, and it stays one.
                let path = fs::canonicalize(&path).unwrap_or(path);
                let mut doc = Document::load(&path)?;
                if doc.text.contains(crate::setup::INSTRUCTIONS_START) {
                    // The project already opted into setup's shorter managed guidance.
                    continue;
                }
                if name == "CLAUDE.md"
                    && imports_agents(&doc.text)
                    && fs::canonicalize(root.join("AGENTS.md")).is_ok_and(|agents| agents != path)
                {
                    if let Some(duplicate) = generated_guidance(&doc.text) {
                        doc.text.replace_range(duplicate, "");
                        docs.insert(path, doc);
                    }
                    continue;
                }
                if let Some(range) = generated_guidance(&doc.text) {
                    if doc.text[range.clone()] == block {
                        continue;
                    }
                    doc.text.replace_range(range, &block);
                } else {
                    // Customized older guidance belongs to the repository owner.
                    if BLOCK_STARTS.iter().any(|line| doc.text.contains(line)) {
                        continue;
                    }
                    doc.text = format!("{}\n\n{block}\n", doc.text.trim_end());
                }
                docs.insert(path, doc);
            }
        }
    }
    if install_skill {
        // Windows checkouts can embed CRLF while Document::load normalizes to LF.
        let skill = SKILL.replace("\r\n", "\n");
        let canonical_root = root.canonicalize()?;
        let mut skill_targets = vec![root
            .join(".agents")
            .join("skills")
            .join("bykit")
            .join("SKILL.md")];
        if include_claude_skill || root.join(".claude").is_dir() || root.join("CLAUDE.md").is_file()
        {
            skill_targets.push(
                root.join(".claude")
                    .join("skills")
                    .join("bykit")
                    .join("SKILL.md"),
            );
        }
        for path in skill_targets {
            let (_, parent) =
                crate::mv::resolve_folder(path.parent().expect("skill has a parent"))?;
            let path = parent.join("SKILL.md");
            let path = match path.canonicalize() {
                Ok(resolved) => resolved,
                Err(error)
                    if error.kind() == std::io::ErrorKind::NotFound
                        && fs::symlink_metadata(&path)
                            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
                {
                    path
                }
                Err(error) => return Err(error.into()),
            };
            if !path.starts_with(&canonical_root) {
                return Err(input("the skill path must stay inside the repository"));
            }
            if path.is_file() {
                let mut doc = Document::load(&path)?;
                if doc.text != skill {
                    doc.text.clone_from(&skill);
                    docs.insert(path, doc);
                }
            } else {
                create_dirs.push(parent);
                docs.insert(path, Document::new(skill.clone()));
            }
        }
    }
    Ok(())
}

pub fn init(install_skill: bool, invocation: &mut crate::governance::Invocation) -> Result<String> {
    let root = project_root("init")?;
    let mut docs = BTreeMap::new();
    let mut create_dirs = Vec::new();
    plan_init_into(
        &root,
        install_skill,
        false,
        true,
        &mut docs,
        &mut create_dirs,
    )?;
    invocation.check_paths(docs.keys().map(PathBuf::as_path))?;
    for parent in create_dirs {
        fs::create_dir_all(parent)?;
    }
    // Asked before the write: afterwards every file exists.
    let verbs: Vec<&str> = docs
        .keys()
        .map(|path| if path.exists() { "updated" } else { "created" })
        .collect();
    commit(&docs)?;
    if docs.is_empty() {
        Ok("Already initialized; no changes".into())
    } else {
        Ok(docs
            .keys()
            .zip(verbs)
            .map(|(p, verb)| {
                // A resolved path outside the current directory has this prefix on Windows.
                let shown = crate::files::display(p);
                format!("{verb} {}", shown.strip_prefix("//?/").unwrap_or(&shown))
            })
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

pub(crate) fn project_root(command: &str) -> Result<PathBuf> {
    std::env::current_dir()?
        .ancestors()
        .find(|path| path.join(".git").exists())
        .map(Path::to_path_buf)
        .ok_or_else(|| input(format!("{command} requires a Git repository")))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Files {
        dir: tempfile::TempDir,
    }

    impl Files {
        fn new() -> Self {
            Self {
                dir: tempfile::tempdir().unwrap(),
            }
        }
        fn write(&self, name: &str, text: &str) -> PathBuf {
            let path = self.dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }
    }

    const USER: &str = r#"{"ask": {"command": ["user-tool", "--x"]}}"#;
    const PROJECT: &str = r#"{"budget": 300, "ask": {"command": ["project-tool"]}}"#;
    const IGNORED: &str =
        "warning: ask.command in a project bykit.json is ignored (user config only)";

    fn command(config: &Config) -> &[String] {
        config.ask_command().unwrap()
    }

    #[test]
    fn project_ask_never_wins() {
        let files = Files::new();
        let user = files.write("home/bykit/bykit.json", USER);
        let project = files.write("repo/bykit.json", PROJECT);
        let config = load_from(Some(user.clone()), Some(project.clone())).unwrap();
        assert_eq!(command(&config), ["user-tool", "--x"]);
        assert_eq!(config.budget, 300);
        assert_eq!(config.warning, IGNORED);

        // Without a user value, the project's is not a fallback: not with a user file that
        // has no `ask`, nor with a missing one, nor with none at all.
        let empty = files.write("empty/bykit/bykit.json", "{}");
        let missing = files.dir.path().join("none/bykit.json");
        for user in [Some(empty), Some(missing), None] {
            let config = load_from(user, Some(project.clone())).unwrap();
            assert!(config.ask.is_none(), "{:?}", config.ask);
            assert_eq!(config.warning, IGNORED);
        }

        // A malformed user value is not replaced by a valid project one either.
        let bad = files.write("bad/bykit/bykit.json", r#"{"ask": {"command": []}}"#);
        let config = load_from(Some(bad), Some(project)).unwrap();
        assert!(matches!(config.ask, Some(Err(_))), "{:?}", config.ask);

        // Any project `ask` warns, whatever its shape, next to the unknown-key warning.
        let odd = files.write("odd/bykit.json", r#"{"zzz": 1, "ask": null}"#);
        let config = load_from(Some(user), Some(odd)).unwrap();
        assert_eq!(command(&config), ["user-tool", "--x"]);
        assert_eq!(
            config.warning,
            format!("warning: unknown config keys ignored: zzz\n{IGNORED}")
        );
    }

    #[test]
    fn one_file_found_by_both_lookups_is_the_user_file() {
        let files = Files::new();
        let user = files.write("home/bykit/bykit.json", USER);
        // The same file under another spelling.
        let other = files.dir.path().join("home/bykit/../bykit/bykit.json");
        assert_ne!(user, other);
        for project in [user.clone(), other] {
            let config = load_from(Some(user.clone()), Some(project)).unwrap();
            assert_eq!(command(&config), ["user-tool", "--x"]);
            assert_eq!(config.warning, "");
        }
    }

    #[test]
    fn malformed_ask_is_an_error_only_for_ask() {
        let files = Files::new();
        for value in [
            r#"{"command": "tool"}"#,
            r#"{"command": []}"#,
            r#"{"command": [""]}"#,
            r#"{"command": ["tool", ""]}"#,
            r#"{"command": ["tool", 1]}"#,
            r#"{"command": null}"#,
            r#"["tool"]"#,
            r#""tool""#,
            "null",
        ] {
            let text = format!(r#"{{"budget": 500, "ask": {value}}}"#);
            let user = files.write("home/bykit/bykit.json", &text);
            let config = load_from(Some(user), None).unwrap();
            assert_eq!(config.budget, 500, "{value}");
            assert_eq!(config.warning, "", "{value}");
            let error = config.ask_command().unwrap_err();
            assert_eq!((error.code, error.reason), (2, Some("config")), "{value}");
            assert!(
                error
                    .message
                    .contains("ask.command must be a non-empty array of non-empty strings"),
                "{value}: {}",
                error.message
            );
        }
    }

    #[test]
    fn unset_ask_and_unknown_ask_keys() {
        let files = Files::new();
        let user = files.write("home/bykit/bykit.json", r#"{"ask": {"comand": ["x"]}}"#);
        let config = load_from(Some(user), None).unwrap();
        assert_eq!(
            config.warning,
            "warning: unknown config keys ignored: ask.comand"
        );
        let error = config.ask_command().unwrap_err();
        assert_eq!((error.code, error.reason), (2, Some("config")));
        assert!(
            error.message.starts_with("ask needs ask.command"),
            "{}",
            error.message
        );
    }

    #[test]
    fn decision_is_still_accepted() {
        let files = Files::new();
        let text = r#"{"decision": {"sources": [{"id": "clef", "endpoint": "e", "model": "m", "threshold": 0.85}]}}"#;
        let user = files.write("home/bykit/bykit.json", text);
        let project = files.write("repo/bykit.json", text);
        let config = load_from(Some(user), Some(project)).unwrap();
        assert_eq!(config.warning, "");
        assert!(config.ask.is_none());
    }

    #[test]
    fn absent_is_only_sure_of_missing_names() {
        let files = Files::new();
        let file = files.write("repo/bykit.json", "{}");
        let dir = file.parent().unwrap();
        assert!(!absent(&file));
        assert!(!absent(dir));
        assert!(!absent(Path::new("relative/missing.json")));
        assert_eq!(absent(&dir.join("missing.json")), cfg!(windows));
        assert_eq!(absent(&dir.join("missing/bykit.json")), cfg!(windows));
        let long = dir.join("x".repeat(250)).join("bykit.json");
        assert!(!absent(&long));
    }
}
