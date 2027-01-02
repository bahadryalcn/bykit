use crate::{
    data, diff, files, impact, output,
    paging::{Body, Opts},
    process, read, refs, scan_deadline, search, sql, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    borrow::Cow,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

/// Requests that scan directory trees, each already on up to 16 threads of its own.
const HEAVY_WORKERS: usize = 2;

#[derive(Clone, Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Request {
    Read {
        path: PathBuf,
        lines: Option<String>,
        symbol: Option<String>,
        at: Option<usize>,
        line_numbers: Option<bool>,
        #[serde(default)]
        full: bool,
        #[serde(default)]
        outline: bool,
    },
    Symbol {
        name: String,
        #[serde(default)]
        paths: Vec<PathBuf>,
        #[serde(default)]
        body: bool,
    },
    Json {
        #[serde(alias = "file")]
        path: PathBuf,
        query: Option<String>,
        #[serde(default)]
        keys: bool,
    },
    Find {
        pattern: String,
        #[serde(default)]
        paths: Vec<PathBuf>,
        #[serde(default)]
        glob: Vec<String>,
        #[serde(default, alias = "literal")]
        fixed: bool,
        #[serde(default)]
        ignore_case: bool,
        #[serde(default)]
        context: usize,
        #[serde(default)]
        files: bool,
        #[serde(default)]
        count: bool,
        page: Option<usize>,
        #[serde(default)]
        full: bool,
    },
    Sql {
        #[serde(alias = "path")]
        database: PathBuf,
        query: Option<String>,
        #[serde(default)]
        schema: bool,
        #[serde(default)]
        inspect: bool,
        #[serde(default)]
        profile: bool,
        timeout: Option<u64>,
    },
    Log {
        path: Option<PathBuf>,
        #[serde(default)]
        paths: Vec<PathBuf>,
        #[serde(rename = "match")]
        pattern: Option<String>,
        query: Option<String>,
    },
    Diff {
        cwd: Option<PathBuf>,
        #[serde(default)]
        paths: Vec<PathBuf>,
        file: Option<PathBuf>,
        #[serde(default)]
        staged: bool,
        base: Option<String>,
    },
    Refs {
        name: String,
        #[serde(default)]
        paths: Vec<PathBuf>,
        #[serde(default)]
        glob: Vec<String>,
    },
    Impact {
        path: Option<PathBuf>,
        #[serde(default)]
        paths: Vec<PathBuf>,
        symbol: Option<String>,
        #[serde(default)]
        glob: Vec<String>,
        cwd: Option<PathBuf>,
        depth: Option<usize>,
        #[serde(default)]
        imports: bool,
    },
}

/// How MCP relative paths are handled for a batch or direct tool call.
#[derive(Clone, Copy)]
pub(crate) enum RootPolicy<'a> {
    Allow,
    Block(&'a str),
    MultiRoot(&'a [PathBuf]),
}

pub(crate) fn multi_root_unresolved_error(total: usize) -> String {
    format!(
        "cannot resolve relative path: client reported {total} workspace roots; pass absolute paths or launch with --cwd"
    )
}

/// Probes `roots` for a single relative path and returns the uniquely matching root.
pub(crate) fn resolve_root_for_relative<'a>(
    rel: &Path,
    roots: &'a [PathBuf],
) -> std::result::Result<&'a Path, String> {
    let total = roots.len();
    if rel.as_os_str().is_empty()
        || rel
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(multi_root_unresolved_error(total));
    }
    let mut matched: Option<&Path> = None;
    let mut count = 0usize;
    for root in roots {
        if root.join(rel).exists() {
            count += 1;
            if matched.is_none() {
                matched = Some(root.as_path());
            }
        }
    }
    match count {
        1 => Ok(matched.expect("one matching root")),
        0 => Err(multi_root_unresolved_error(total)),
        n => Err(format!(
            "cannot resolve relative path: matches {n} of {total} workspace roots; pass absolute paths or launch with --cwd"
        )),
    }
}

/// Resolves a single relative path against 2+ valid workspace roots.
pub(crate) fn resolve_relative_in_roots(
    rel: &Path,
    roots: &[PathBuf],
) -> std::result::Result<PathBuf, String> {
    resolve_root_for_relative(rel, roots).map(|root| root.join(rel))
}

/// Finds the single workspace root that uniquely contains every relative path in `first` + `rest`.
pub(crate) fn resolve_common_root_for_paths(
    first: Option<&Path>,
    rest: &[PathBuf],
    roots: &[PathBuf],
) -> std::result::Result<PathBuf, String> {
    let mut chosen: Option<&Path> = None;
    for p in first.into_iter().chain(rest.iter().map(PathBuf::as_path)) {
        if p.is_absolute() {
            continue;
        }
        let root = resolve_root_for_relative(p, roots)?;
        match chosen {
            None => chosen = Some(root),
            Some(prev) if prev == root => {}
            Some(_) => return Err(multi_root_unresolved_error(roots.len())),
        }
    }
    chosen
        .map(Path::to_path_buf)
        .ok_or_else(|| multi_root_unresolved_error(roots.len()))
}

pub(crate) enum Step {
    Valid(Request),
    Invalid {
        cmd: &'static str,
        target: String,
        error: String,
    },
}

fn allowed_fields(cmd: &str) -> Option<(&'static str, &'static [&'static str])> {
    match cmd {
        "read" => Some((
            "read",
            &[
                "path",
                "lines",
                "symbol",
                "at",
                "line_numbers",
                "full",
                "outline",
            ],
        )),
        "symbol" => Some(("symbol", &["name", "paths", "body"])),
        "json" => Some(("json", &["path", "file", "query", "keys"])),
        "find" => Some((
            "find",
            &[
                "pattern",
                "paths",
                "glob",
                "fixed",
                "literal",
                "ignore_case",
                "context",
                "files",
                "count",
                "page",
                "full",
            ],
        )),
        "sql" => Some((
            "sql",
            &[
                "database", "path", "query", "schema", "inspect", "profile", "timeout",
            ],
        )),
        "log" => Some(("log", &["path", "paths", "match", "query"])),
        "diff" => Some(("diff", &["cwd", "paths", "file", "staged", "base"])),
        "refs" => Some(("refs", &["name", "paths", "glob"])),
        "impact" => Some((
            "impact",
            &["path", "paths", "symbol", "glob", "cwd", "depth", "imports"],
        )),
        _ => None,
    }
}

fn validate_item_envelope(item: &serde_json::Value) -> std::result::Result<&'static str, String> {
    let Some(obj) = item.as_object() else {
        return Err(match Request::deserialize(item) {
            Err(error) => error.to_string(),
            Ok(_) => "expected a request object".to_owned(),
        });
    };
    let Some(cmd_val) = obj.get("cmd") else {
        return Err("missing field `cmd`".to_owned());
    };
    let Some(cmd_str) = cmd_val.as_str() else {
        let probe = serde_json::json!({ "cmd": cmd_val });
        return Err(match Request::deserialize(probe) {
            Err(error) => error.to_string(),
            Ok(_) => "invalid type for `cmd`, expected a string".to_owned(),
        });
    };
    let Some((canonical_cmd, allowed)) = allowed_fields(cmd_str) else {
        if matches!(
            cmd_str,
            "replace" | "edit" | "write" | "patch" | "mv" | "run" | "exec" | "shell"
        ) {
            return Err(format!(
                "unknown variant `{cmd_str}`: this tool only reads. Use your edit tool or the \
                 shell: bykit replace OLD NEW PATH --apply, bykit run -- CMD"
            ));
        }
        let probe = serde_json::json!({ "cmd": cmd_str });
        return Err(match Request::deserialize(probe) {
            Err(error) => error.to_string(),
            Ok(_) => format!("unknown variant `{cmd_str}`"),
        });
    };
    for key in obj.keys() {
        // A malformed alias may reach this check before normalization. Keep
        // errors local to its command, without accepting it on other commands.
        if key != "cmd"
            && !allowed.contains(&key.as_str())
            && !mcp_aliases(canonical_cmd)
                .iter()
                .any(|(alias, _)| key == alias)
            && ![
                "read", "symbol", "json", "find", "sql", "log", "diff", "refs", "impact",
            ]
            .iter()
            .filter_map(|name| allowed_fields(name))
            .any(|(_, fields)| fields.contains(&key.as_str()))
        {
            let probe = serde_json::json!({ "cmd": canonical_cmd, key: 0 });
            return Err(match Request::deserialize(probe) {
                Err(error) => error.to_string(),
                Ok(_) => format!("unknown field `{key}`"),
            });
        }
    }
    Ok(canonical_cmd)
}

/// Only command-specific aliases. In particular diff.file and diff.paths have
/// different meanings. The published schema always teaches the canonical form.
pub(crate) fn mcp_aliases(cmd: &str) -> &'static [(&'static str, &'static str)] {
    match cmd {
        "read" => &[("file", "path")],
        "find" => &[
            ("fixed", "literal"),
            ("path", "paths"),
            ("root", "paths"),
            ("dir", "paths"),
        ],
        "json" => &[("path", "file")],
        "sql" => &[("path", "database")],
        "log" => &[("path", "paths"), ("pattern", "match")],
        _ => &[],
    }
}

/// Shared by direct and batched MCP calls, before any workspace checks.
/// Keep the common case borrowed, including large plans with no aliases.
pub(crate) fn normalize_fields<'a>(
    cmd: &str,
    fields: &'a Map<String, Value>,
) -> std::result::Result<Cow<'a, Map<String, Value>>, String> {
    let mut result = Cow::Borrowed(fields);
    // Wrap single-string `paths` or `glob` into a 1-element array before alias merging so
    // agents that pass `"paths": "src"` or `"glob": "*.rs"` do not trip schema errors.
    if matches!(cmd, "find" | "symbol" | "log" | "diff" | "refs" | "impact")
        && fields.get("paths").is_some_and(Value::is_string)
    {
        let map = result.to_mut();
        let single = map.remove("paths").expect("paths present");
        map.insert("paths".into(), Value::Array(vec![single]));
    }
    if matches!(cmd, "find" | "refs" | "impact") && fields.get("glob").is_some_and(Value::is_string)
    {
        let map = result.to_mut();
        let single = map.remove("glob").expect("glob present");
        map.insert("glob".into(), Value::Array(vec![single]));
    }
    // Only places and no pattern: a request for the file list.
    let places = |key: &String| {
        matches!(
            key.as_str(),
            "cmd" | "path" | "paths" | "root" | "dir" | "glob" | "page" | "full"
        )
    };
    if cmd == "find"
        && !fields.contains_key("pattern")
        && (fields.get("files").and_then(Value::as_bool) == Some(true) || fields.keys().all(places))
    {
        result
            .to_mut()
            .insert("pattern".into(), Value::String("*".into()));
    }
    for &(alias, canonical) in mcp_aliases(cmd) {
        if !fields.contains_key(alias) {
            continue;
        }
        let map = result.to_mut();
        let mut value = map.remove(alias).expect("alias present");
        if canonical == "literal" {
            if !value.is_boolean() {
                return Err(format!("Invalid argument: {alias} (expected a boolean)"));
            }
        } else if !value.is_string() {
            return Err(format!("Invalid argument: {alias} (expected a string)"));
        } else if matches!(alias, "root" | "dir")
            && value.as_str().is_some_and(|s| s.trim().is_empty())
        {
            return Err(format!(
                "Invalid argument: {alias} (expected a non-empty path)"
            ));
        }
        if canonical == "paths" {
            // Log has always supported a single file followed by additional files.
            if cmd == "log" {
                if let Some(paths) = map.get_mut("paths") {
                    let paths = paths.as_array_mut().ok_or("Invalid argument: paths")?;
                    if paths.as_slice() != std::slice::from_ref(&value) {
                        paths.insert(0, value);
                    }
                    continue;
                }
            }
            value = Value::Array(vec![value]);
        }
        if let Some(existing) = map.get(canonical) {
            if *existing != value {
                return Err(format!(
                    "Invalid argument: conflicting {canonical} and {alias} values"
                ));
            }
        } else {
            map.insert(canonical.to_owned(), value);
        }
    }
    Ok(result)
}

/// Accept the alternate calls envelope only for read-only batch commands.
/// Do not dispatch arbitrary MCP tools or copy options from outside args.
fn unwrap_call(item: &Value) -> std::result::Result<Value, String> {
    let (cmd, _) = item["tool"]
        .as_str()
        .and_then(|name| name.strip_prefix("bykit_"))
        .and_then(allowed_fields)
        .ok_or("expected a read-only Bykit specialist")?;
    let args = item
        .get("args")
        .or_else(|| item.get("arguments"))
        .and_then(Value::as_object)
        .filter(|fields| {
            !fields.contains_key("cmd") && item.as_object().is_some_and(|outer| outer.len() == 2)
        })
        .ok_or("expected only tool and args without cmd")?;
    let mut request = args.clone();
    request.insert("cmd".into(), Value::from(cmd));
    Ok(Value::Object(request))
}

/// Normalize the envelope once so changes_only and equal pairs compare the same
/// arguments. Invalid known arguments stay intact for per-item diagnostics.
pub(crate) fn normalize_plan(
    args: &Map<String, Value>,
    max: usize,
) -> std::result::Result<Cow<'_, Map<String, Value>>, String> {
    if !args.contains_key("requests") && !args.contains_key("calls") {
        if let Some(cmd) = args.get("cmd").and_then(Value::as_str) {
            if cmd == "inspect" || allowed_fields(cmd).is_some() {
                let mut item = Map::new();
                let mut outer = Map::new();
                for (key, value) in args {
                    if matches!(key.as_str(), "changes_only" | "page") {
                        outer.insert(key.clone(), value.clone());
                    } else {
                        item.insert(key.clone(), value.clone());
                    }
                }
                let normalized_item = match normalize_fields(cmd, &item) {
                    Ok(Cow::Owned(norm)) => norm,
                    _ => item,
                };
                outer.insert(
                    "requests".into(),
                    Value::Array(vec![Value::Object(normalized_item)]),
                );
                return Ok(Cow::Owned(outer));
            }
        }
    }
    let mut result = Cow::Borrowed(args);
    for key in ["requests", "calls"] {
        let Some(value) = args.get(key) else { continue };
        let items = value
            .as_array()
            .ok_or_else(|| format!("Invalid argument: {key} (expected an array)"))?;
        if items.len() > max {
            return Err(format!(
                "Invalid argument: {key} (expected 1 to {max} requests, got {})",
                items.len()
            ));
        }
        let mut plan = Cow::Borrowed(items);
        for (index, raw) in items.iter().enumerate() {
            if raw.get("tool").is_some() {
                plan.to_mut()[index] =
                    unwrap_call(raw).map_err(|e| format!("{key}[{}]: {e}", index + 1))?;
            }
            let item = &plan[index];
            if let (Some(cmd), Some(fields)) = (item["cmd"].as_str(), item.as_object()) {
                if let Ok(Cow::Owned(norm)) = normalize_fields(cmd, fields) {
                    plan.to_mut()[index] = Value::Object(norm);
                }
            }
        }
        if key == "calls" {
            if let Some(existing) = result.get("requests") {
                if existing.as_array() != Some(plan.as_ref()) {
                    return Err("Invalid argument: conflicting requests and calls values".into());
                }
            }
            result.to_mut().remove("calls");
        } else if matches!(plan, Cow::Borrowed(_)) {
            continue;
        }
        result
            .to_mut()
            .insert("requests".into(), Value::Array(plan.into_owned()));
    }
    Ok(result)
}
fn best_effort_target(cmd: &str, obj: &serde_json::Map<String, serde_json::Value>) -> String {
    let str_field = |k: &str| obj.get(k).and_then(serde_json::Value::as_str);
    let str_list = |k: &str| {
        obj.get(k)
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_str)
    };
    let path_display = |s: &str| crate::files::display(Path::new(s));
    match cmd {
        "read" => str_field("path").map(path_display).unwrap_or_default(),
        "symbol" => str_field("name").unwrap_or_default().to_owned(),
        "json" => str_field("file")
            .or_else(|| str_field("path"))
            .map(path_display)
            .unwrap_or_default(),
        "find" => str_field("pattern").unwrap_or_default().to_owned(),
        "sql" => str_field("database")
            .or_else(|| str_field("path"))
            .map(path_display)
            .unwrap_or_default(),
        "log" => str_field("path")
            .into_iter()
            .chain(str_list("paths"))
            .map(path_display)
            .collect::<Vec<_>>()
            .join(" "),
        "diff" => {
            let target = str_field("cwd")
                .into_iter()
                .chain(str_field("file"))
                .chain(str_list("paths"))
                .map(path_display)
                .collect::<Vec<_>>()
                .join(" ");
            if target.is_empty() {
                ".".into()
            } else {
                target
            }
        }
        "refs" => str_field("name").unwrap_or_default().to_owned(),
        "impact" => {
            if let Some(symbol) = str_field("symbol") {
                symbol.to_owned()
            } else {
                str_field("path")
                    .into_iter()
                    .chain(str_list("paths"))
                    .map(path_display)
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
        _ => String::new(),
    }
}

/// `inspect` is a CLI command that models send here too. It stands for another request: a folder
/// gives its file list, a file its outline, and a name what `impact` finds for that symbol.
fn inspect_as_request(item: &Value) -> Option<Value> {
    let mut fields = item.as_object()?.clone();
    if fields.get("cmd")? != "inspect" {
        return None;
    }
    if let Some(name) = fields.remove("name") {
        fields.entry("symbol").or_insert(name);
    }
    if fields.contains_key("symbol") {
        if !fields.contains_key("paths") {
            if let Some(path) = fields.remove("path") {
                fields.insert("paths".into(), path);
            }
        }
        fields.insert("cmd".into(), "impact".into());
        return Some(Value::Object(fields));
    }
    let single = match (fields.get("path"), fields.get("paths")) {
        (Some(Value::String(path)), None) | (None, Some(Value::String(path))) => Some(path.clone()),
        (None, Some(Value::Array(paths))) if paths.len() == 1 => {
            paths[0].as_str().map(str::to_owned)
        }
        _ => None,
    };
    match single {
        Some(file) if Path::new(&file).is_file() => {
            fields.remove("paths");
            fields.insert("cmd".into(), "read".into());
            fields.insert("path".into(), file.into());
            if !fields.contains_key("full") {
                fields.insert("outline".into(), true.into());
            }
        }
        _ => {
            fields.remove("outline");
            fields.insert("cmd".into(), "find".into());
            fields.insert("files".into(), true.into());
            fields.entry("pattern").or_insert_with(|| "*".into());
        }
    }
    Some(Value::Object(fields))
}

fn parse_mcp_item(item: &serde_json::Value) -> std::result::Result<Step, String> {
    // Normal plans need neither a cloned map nor a second field validation.
    if let Ok(request) = Request::deserialize(item) {
        return Ok(Step::Valid(request.with_range()));
    }
    if let Some(request) = inspect_as_request(item) {
        return parse_mcp_item(&request);
    }
    let cmd = validate_item_envelope(item)?;
    let obj = item.as_object().expect("validated object");
    let parsed = normalize_fields(cmd, obj).and_then(|map| {
        Request::deserialize(Value::Object(map.into_owned())).map_err(|err| {
            let message = err.to_string();
            if message.starts_with("unknown field") {
                let field = message.split(", expected").next().unwrap_or_default();
                let hint = match cmd {
                    "read" => "use path (string)",
                    "find" | "symbol" | "log" | "refs" => "use paths (array of strings)",
                    "impact" => "use path/paths or symbol",
                    "json" => "use file (string)",
                    "sql" => "use database (string)",
                    _ => "check command fields",
                };
                format!("{field}, {hint}")
            } else if message.starts_with("invalid type") {
                // Serde can quote the entire supplied string in a type error.
                let expected = message
                    .rsplit_once(", expected ")
                    .map_or("valid argument", |(_, t)| t);
                format!("invalid type, expected {expected}")
            } else {
                message
            }
        })
    });
    match parsed {
        Ok(request) => Ok(Step::Valid(request.with_range())),
        Err(error) => Ok(Step::Invalid {
            cmd,
            target: best_effort_target(cmd, obj),
            error,
        }),
    }
}

// CLI input is raw JSON. Preserve rejection of repeated keys before resolving
// distinct aliases, since decoding directly into Value would silently overwrite them.
struct PlanItem(Request);

impl<'de> Deserialize<'de> for PlanItem {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        struct Fields;
        impl<'de> serde::de::Visitor<'de> for Fields {
            type Value = PlanItem;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a batch request object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut fields: A,
            ) -> std::result::Result<PlanItem, A::Error> {
                use serde::de::Error;
                let mut map = serde_json::Map::new();
                while let Some(key) = fields.next_key::<String>()? {
                    if map.contains_key(&key) {
                        return Err(A::Error::custom(format!("duplicate field `{key}`")));
                    }
                    map.insert(key, fields.next_value()?);
                }
                let mut item = serde_json::Value::Object(map);
                let cmd = validate_item_envelope(&item).map_err(A::Error::custom)?;
                // CLI plans keep their strict schema. Only merge equivalent
                // pairs already supported by the serde request variants.
                let fields = item.as_object_mut().unwrap();
                for &(alias, canonical) in mcp_aliases(cmd) {
                    if canonical == "paths"
                        || cmd == "read"
                        || (cmd == "log" && alias == "pattern")
                        || !fields.contains_key(canonical)
                    {
                        continue;
                    }
                    if let Some(value) = fields.remove(alias) {
                        if value != fields[canonical] {
                            return Err(A::Error::custom(format!(
                                "Invalid argument: conflicting {canonical} and {alias} values"
                            )));
                        }
                    }
                }
                Request::deserialize(item)
                    .map(|request| PlanItem(request.with_range()))
                    .map_err(A::Error::custom)
            }
        }
        deserializer.deserialize_map(Fields)
    }
}

fn parse(plan: &str) -> std::result::Result<Vec<Request>, String> {
    let plan = plan.strip_prefix('\u{feff}').unwrap_or(plan);
    if plan.trim_start().starts_with('[') {
        let items: Vec<PlanItem> = serde_json::from_str(plan).map_err(|error| error.to_string())?;
        return Ok(items.into_iter().map(|item| item.0).collect());
    }
    plan.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            serde_json::from_str::<PlanItem>(line)
                .map(|item| item.0)
                .map_err(|error| format!("line {}: {error}", index + 1))
        })
        .collect()
}

#[cfg(test)]
pub(crate) fn parse_value(value: &serde_json::Value) -> std::result::Result<Vec<Request>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| "expected an array of requests".to_owned())?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            PlanItem::deserialize(item)
                .map(|item| item.0)
                .map_err(|error| format!("request {}: {error}", index + 1))
        })
        .collect()
}

/// Parses an MCP `bykit_batch` request array. Envelope errors, unknown commands, and unknown
/// fields fail the whole plan before anything runs; conflicting aliases and other invalid
/// arguments of known commands are isolated per item so valid siblings still run.
pub(crate) fn parse_mcp_value(value: &serde_json::Value) -> std::result::Result<Vec<Step>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| "expected an array of requests".to_owned())?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            parse_mcp_item(item).map_err(|error| format!("request {}: {error}", index + 1))
        })
        .collect()
}

/// A plan with no executable items is an MCP error. Show each distinct
/// correction once with all its 1-based request numbers.
pub(crate) fn invalid_plan_errors(steps: &[Step]) -> Option<String> {
    let mut groups: Vec<(&str, &str, String)> = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        let Step::Invalid { cmd, error, .. } = step else {
            return None;
        };
        if let Some((_, _, indices)) = groups.iter_mut().find(|(c, e, _)| c == cmd && *e == error) {
            indices.push_str(&format!(",{}", i + 1));
        } else {
            groups.push((cmd, error, (i + 1).to_string()));
        }
    }
    Some(
        groups
            .into_iter()
            .map(|(cmd, error, indices)| format!("requests[{indices}] {cmd}: {error}"))
            .collect::<Vec<_>>()
            .join("; "),
    )
}

impl Request {
    fn unscoped_read(&self) -> Option<&Path> {
        if let Self::Read {
            path,
            full: false,
            lines: None,
            symbol: None,
            at: None,
            outline: false,
            line_numbers: None,
        } = self
        {
            Some(path)
        } else {
            None
        }
    }

    fn heavy(&self) -> bool {
        matches!(
            self,
            Self::Symbol { .. } | Self::Find { .. } | Self::Refs { .. } | Self::Impact { .. }
        )
    }

    /// A diff or impact in another folder moves the process working directory, so it runs alone.
    fn exclusive(&self) -> bool {
        matches!(
            self,
            Self::Diff { cwd: Some(_), .. } | Self::Impact { cwd: Some(_), .. }
        )
    }

    fn label(&self) -> (&'static str, String) {
        match self {
            Self::Read { path, .. } => ("read", crate::files::display(path)),
            Self::Symbol { name, .. } => ("symbol", name.clone()),
            Self::Json { path, .. } => ("json", crate::files::display(path)),
            Self::Find { pattern, .. } => ("find", pattern.clone()),
            Self::Sql { database, .. } => ("sql", crate::files::display(database)),
            Self::Log { path, paths, .. } => (
                "log",
                path.iter()
                    .chain(paths)
                    .map(|path| crate::files::display(path))
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            Self::Diff {
                cwd, file, paths, ..
            } => {
                let target = cwd
                    .iter()
                    .chain(file)
                    .chain(paths)
                    .map(|path| crate::files::display(path))
                    .collect::<Vec<_>>()
                    .join(" ");
                (
                    "diff",
                    if target.is_empty() {
                        ".".into()
                    } else {
                        target
                    },
                )
            }
            Self::Refs { name, .. } => ("refs", name.clone()),
            Self::Impact {
                path,
                paths,
                symbol,
                cwd,
                ..
            } => {
                let target = if let Some(symbol) = symbol {
                    symbol.clone()
                } else {
                    let joined = path
                        .iter()
                        .chain(paths)
                        .map(|p| crate::files::display(p))
                        .collect::<Vec<_>>()
                        .join(" ");
                    if joined.is_empty() {
                        cwd.as_deref()
                            .map(crate::files::display)
                            .unwrap_or_default()
                    } else {
                        joined
                    }
                };
                ("impact", target)
            }
        }
    }

    /// True when this request depends on the process working directory (omitted paths/cwd or
    /// any relative path). Explicit absolute targets return `false`.
    pub(crate) fn uses_relative_path(&self) -> bool {
        match self {
            Self::Read { path, .. } | Self::Json { path, .. } => !path.is_absolute(),
            Self::Sql { database, .. } => !database.is_absolute(),
            Self::Find { paths, .. } | Self::Symbol { paths, .. } | Self::Refs { paths, .. } => {
                paths.is_empty() || paths.iter().any(|p| !p.is_absolute())
            }
            Self::Log { path, paths, .. } => {
                let mut any = false;
                for p in path.iter().chain(paths) {
                    any = true;
                    if !p.is_absolute() {
                        return true;
                    }
                }
                !any
            }
            Self::Diff { cwd, .. } => !cwd.as_deref().is_some_and(Path::is_absolute),
            Self::Impact {
                path,
                paths,
                symbol,
                cwd,
                ..
            } => {
                if let Some(dir) = cwd {
                    return !dir.is_absolute();
                }
                let mut count = 0usize;
                for p in path.iter().chain(paths) {
                    count += 1;
                    if !p.is_absolute() {
                        return true;
                    }
                }
                if symbol.is_some() {
                    count == 0
                } else {
                    count < 2
                }
            }
        }
    }

    fn resolve_against_roots(&self, roots: &[PathBuf]) -> std::result::Result<Self, String> {
        let mut resolved = self.clone();
        match &mut resolved {
            Self::Read { path, .. } | Self::Json { path, .. } => {
                if !path.is_absolute() {
                    *path = resolve_relative_in_roots(path, roots)?;
                }
            }
            Self::Sql { database, .. } => {
                if !database.is_absolute() {
                    *database = resolve_relative_in_roots(database, roots)?;
                }
            }
            Self::Find { paths, .. } | Self::Symbol { paths, .. } | Self::Refs { paths, .. } => {
                if paths.is_empty() {
                    return Err(multi_root_unresolved_error(roots.len()));
                }
                for p in paths.iter_mut() {
                    if !p.is_absolute() {
                        *p = resolve_relative_in_roots(p, roots)?;
                    }
                }
            }
            Self::Log { path, paths, .. } => {
                if path.is_none() && paths.is_empty() {
                    return Err(multi_root_unresolved_error(roots.len()));
                }
                if let Some(p) = path.as_mut() {
                    if !p.is_absolute() {
                        *p = resolve_relative_in_roots(p, roots)?;
                    }
                }
                for p in paths.iter_mut() {
                    if !p.is_absolute() {
                        *p = resolve_relative_in_roots(p, roots)?;
                    }
                }
            }
            Self::Diff {
                cwd, paths, file, ..
            } => {
                if let Some(dir) = cwd.as_mut() {
                    if !dir.is_absolute() {
                        *dir = resolve_relative_in_roots(dir, roots)?;
                    }
                } else {
                    *cwd = Some(resolve_common_root_for_paths(
                        file.as_deref(),
                        paths,
                        roots,
                    )?);
                }
            }
            Self::Impact {
                path, paths, cwd, ..
            } => {
                if let Some(dir) = cwd.as_mut() {
                    if !dir.is_absolute() {
                        *dir = resolve_relative_in_roots(dir, roots)?;
                    }
                } else {
                    *cwd = Some(resolve_common_root_for_paths(
                        path.as_deref(),
                        paths,
                        roots,
                    )?);
                }
            }
        }
        Ok(resolved)
    }

    /// `{"cmd":"read","path":"a.ts:10-20"}` is a read of these lines, as on the command line.
    fn with_range(mut self) -> Self {
        if let Self::Read {
            path,
            lines: lines @ None,
            symbol: None,
            at: None,
            full: false,
            outline: false,
            ..
        } = &mut self
        {
            (*path, *lines) = read::split_spec(path);
        }
        self
    }

    fn execute(&self, all: bool, compact_find: bool) -> Result<(Body, usize)> {
        match self {
            Self::Read {
                path,
                lines,
                symbol,
                at,
                line_numbers,
                full,
                outline,
            } => {
                if *full && (lines.is_some() || symbol.is_some() || at.is_some() || *outline) {
                    return Err(crate::input("full conflicts with a focused read"));
                }
                let modes = [lines.is_some(), symbol.is_some(), at.is_some(), *outline];
                if modes.into_iter().filter(|selected| *selected).count() > 1 {
                    return Err(crate::input(
                        "read lines, symbol, at and outline are mutually exclusive",
                    ));
                }
                let opts = Opts {
                    budget: usize::MAX,
                    json: false,
                    page: None,
                    all: true,
                    slack: 0,
                };
                read::read(
                    path,
                    lines.as_deref(),
                    false,
                    symbol.as_deref(),
                    *at,
                    *outline,
                    None,
                    None,
                    &opts,
                    *line_numbers,
                )
                .map(|body| (body, 0))
            }
            Self::Symbol { name, paths, body } => {
                read::symbol(paths, name, *body, (!all).then(scan_deadline)).map(|body| (body, 0))
            }
            Self::Json { path, query, keys } => {
                data::run(path, query.as_deref(), *keys, &[], &[], &[], None)
                    .map(|text| (Body::text(text), 0))
            }
            Self::Find {
                pattern,
                paths,
                glob,
                fixed,
                ignore_case,
                context,
                files,
                count,
                page,
                full,
            } => {
                if *files && *count {
                    return Err(crate::input("find files and count are mutually exclusive"));
                }
                if *context > 200 {
                    return Err(crate::input("find context must be between 0 and 200"));
                }
                let result = search::mcp_search(
                    &search::Query {
                        pattern,
                        paths,
                        globs: glob,
                        types: &[],
                        ignore_case: *ignore_case,
                        literal: *fixed,
                        files: *files,
                        count: *count,
                        chars: search::LINE_CHARS,
                        before: *context,
                        after: *context,
                        strict: false,
                        deadline: (!all).then(scan_deadline),
                        max: None,
                        scope: search::Scope::default(),
                    },
                    *page,
                    *full,
                    compact_find,
                    true,
                )?;
                Ok((result.body, result.saved))
            }
            Self::Sql {
                database,
                query,
                schema,
                inspect,
                profile,
                timeout,
            } => sql::run(
                database,
                query.as_deref(),
                *schema,
                *inspect,
                *profile,
                *timeout,
            )
            .map(|text| (Body::text(text), 0)),
            Self::Log {
                path,
                paths,
                pattern,
                query,
            } => {
                let paths: Vec<PathBuf> = path.iter().chain(paths).cloned().collect();
                if paths.is_empty() {
                    return Err(crate::input("log needs path or paths"));
                }
                process::log_evidence(&paths, pattern.as_deref(), query.as_deref(), false)
                    .map(|body| (body, 0))
            }
            Self::Diff {
                cwd,
                paths,
                file,
                staged,
                base,
            } => diff::run_in(
                cwd.as_deref(),
                paths,
                file.as_deref(),
                *staged,
                base.as_deref(),
            )
            .map(|body| (body, 0)),
            Self::Refs { name, paths, glob } => refs::run(name, paths, glob).map(|body| (body, 0)),
            Self::Impact {
                path,
                paths,
                symbol,
                glob,
                cwd,
                depth,
                imports,
            } => {
                let depth = depth.unwrap_or(4);
                if !(1..=32).contains(&depth) {
                    return Err(crate::input("impact depth must be between 1 and 32"));
                }
                let all_paths: Vec<PathBuf> = path.iter().chain(paths).cloned().collect();
                let args = impact::Args {
                    paths: all_paths,
                    symbol: symbol.clone(),
                    glob: glob.clone(),
                    depth,
                    max_files: None,
                    imports: *imports,
                };
                let opts = Opts {
                    budget: usize::MAX,
                    json: false,
                    page: None,
                    all,
                    slack: 0,
                };
                with_cwd(cwd.as_deref(), || {
                    impact::run(&args, &opts, (!all).then(scan_deadline))
                })
                .map(|body| (body, 0))
            }
        }
    }
}

fn with_cwd<T>(cwd: Option<&Path>, work: impl FnOnce() -> Result<T>) -> Result<T> {
    let Some(dir) = cwd else {
        return work();
    };
    let meta = std::fs::metadata(dir).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            crate::input(format!("cwd {}: directory not found", files::display(dir)))
        } else {
            crate::input(format!("cwd {}: {error}", files::display(dir)))
        }
    })?;
    if !meta.is_dir() {
        return Err(crate::input(format!(
            "cwd {}: not a directory",
            files::display(dir)
        )));
    }
    static CWD_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _lock = CWD_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    struct Back(PathBuf);
    impl Drop for Back {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.0);
        }
    }
    let _back = Back(std::env::current_dir()?);
    std::env::set_current_dir(dir)
        .map_err(|error| crate::input(format!("cwd {}: {error}", files::display(dir))))?;
    work()
}

#[derive(Serialize)]
pub(crate) struct Item {
    #[serde(skip)]
    status: Status,
    index: usize,
    cmd: &'static str,
    target: String,
    text: String,
    #[serde(skip)]
    unnumbered_source: bool,
    #[serde(skip)]
    saved: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

enum Status {
    Ok,
    Empty,
    Partial,
    Error,
}

impl Item {
    fn run(
        index: usize,
        request: &Request,
        all: bool,
        compact_find: bool,
        relative_block: Option<&str>,
    ) -> Self {
        if let Some(reason) = relative_block.filter(|_| request.uses_relative_path()) {
            let (cmd, target) = request.label();
            return Self {
                status: Status::Error,
                index,
                cmd,
                target,
                text: String::new(),
                unnumbered_source: false,
                saved: 0,
                summary: None,
                error: Some(reason.to_owned()),
            };
        }
        Self::from_result(index, request, request.execute(all, compact_find))
    }

    fn from_result(index: usize, request: &Request, result: Result<(Body, usize)>) -> Self {
        let (cmd, target) = request.label();
        let mut status = Status::Ok;
        let (text, summary, error, unnumbered_source, saved) = match result {
            Ok((body, saved)) => {
                let error = if body.partial.is_some() {
                    status = Status::Partial;
                    body.partial
                } else if matches!(request, Request::Find { .. } | Request::Symbol { .. })
                    && body.total == Some(0)
                {
                    status = Status::Empty;
                    Some("no matches".into())
                } else {
                    None
                };
                (
                    body.text,
                    body.summary,
                    error,
                    body.unnumbered_start.is_some(),
                    saved,
                )
            }
            Err(error) => {
                status = Status::Error;
                (String::new(), None, Some(error.message), false, 0)
            }
        };
        Self {
            status,
            index,
            cmd,
            target,
            text,
            unnumbered_source,
            saved,
            summary,
            error,
        }
    }

    fn print(&self, out: &mut impl Write) -> io::Result<()> {
        let target = self.target.replace(['\r', '\n'], " ");
        if target.is_empty() {
            writeln!(out, "=== [{}] {} ===", self.index, self.cmd)?;
        } else {
            writeln!(out, "=== [{}] {} {} ===", self.index, self.cmd, target)?;
        }
        // Plain source has a summary only as the `A:B` heading of a compact declaration.
        let heading = self.summary.as_deref().filter(|_| self.unnumbered_source);
        if let Some(heading) = heading {
            writeln!(out, "{heading}")?;
        }
        if self.unnumbered_source {
            writeln!(out, "{}", self.text)?;
        } else if !self.text.is_empty() {
            writeln!(out, "{}", self.text.trim_end_matches('\n'))?;
        }
        if let Some(summary) = self.summary.as_deref().filter(|_| heading.is_none()) {
            writeln!(out, "{summary}")?;
        }
        if let Some(error) = &self.error {
            writeln!(out, "error: {error}")?;
        }
        Ok(())
    }
}

/// Runs every request and returns the items in plan order.
pub(crate) fn run_plan(requests: &[Request], all: bool, workers: usize) -> Vec<Item> {
    run_indexed(
        requests.iter().enumerate().collect(),
        Vec::new(),
        all,
        workers,
        false,
        None,
    )
}

fn run_steps_with_find_paging(
    steps: &[Step],
    all: bool,
    workers: usize,
    compact_find: bool,
    root_policy: RootPolicy<'_>,
) -> Vec<Item> {
    let mut resolved: Vec<(usize, Cow<'_, Request>)> = Vec::new();
    let mut errors = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        match step {
            Step::Valid(request) => {
                if let RootPolicy::MultiRoot(roots) = root_policy {
                    if request.uses_relative_path() {
                        match request.resolve_against_roots(roots) {
                            Ok(req) => resolved.push((index, Cow::Owned(req))),
                            Err(error) => {
                                let (cmd, target) = request.label();
                                errors.push(Item {
                                    status: Status::Error,
                                    index: index + 1,
                                    cmd,
                                    target,
                                    text: String::new(),
                                    unnumbered_source: false,
                                    saved: 0,
                                    summary: None,
                                    error: Some(error),
                                });
                            }
                        }
                        continue;
                    }
                }
                resolved.push((index, Cow::Borrowed(request)));
            }
            Step::Invalid { cmd, target, error } => errors.push(Item {
                status: Status::Error,
                index: index + 1,
                cmd,
                target: target.clone(),
                text: String::new(),
                unnumbered_source: false,
                saved: 0,
                summary: None,
                error: Some(error.clone()),
            }),
        }
    }
    let jobs: Vec<Job<'_>> = resolved
        .iter()
        .map(|(index, req)| (*index, req.as_ref()))
        .collect();
    let relative_block = match root_policy {
        RootPolicy::Block(reason) => Some(reason),
        RootPolicy::Allow | RootPolicy::MultiRoot(_) => None,
    };
    run_indexed(jobs, errors, all, workers, compact_find, relative_block)
}

type Job<'a> = (usize, &'a Request);

/// Only default file patches with identical working directories share Git
/// calls. Keep the individual path for blocked roots and non-file requests.
fn file_diff(request: &Request) -> Option<(Option<&Path>, &Path)> {
    match request {
        Request::Diff {
            cwd,
            file: Some(file),
            paths,
            staged: false,
            base: None,
        } if paths.is_empty() => Some((cwd.as_deref(), file.as_path())),
        _ => None,
    }
}

fn run_indexed(
    jobs: Vec<Job<'_>>,
    mut items: Vec<Item>,
    all: bool,
    workers: usize,
    compact_find: bool,
    relative_block: Option<&str>,
) -> Vec<Item> {
    let run = |(index, request): Job<'_>| {
        Item::run(index + 1, request, all, compact_find, relative_block)
    };
    if workers <= 1 {
        items.extend(jobs.into_iter().map(run));
    } else {
        let (exclusive, shared): (Vec<_>, Vec<_>) = jobs
            .into_iter()
            .partition(|(_, request)| request.exclusive());
        let (heavy, light): (Vec<_>, Vec<_>) =
            shared.into_iter().partition(|(_, request)| request.heavy());

        let execute = |jobs: Vec<Job<'_>>, limit| {
            if jobs.len() < 2 || !jobs.iter().any(|(_, r)| file_diff(r).is_some()) {
                return files::in_parallel_up_to(limit, jobs, run);
            }
            let mut groups: Vec<Vec<Job<'_>>> = Vec::new();
            let mut by_dir = std::collections::HashMap::new();
            for job in jobs {
                if let Some((cwd, _)) = file_diff(job.1)
                    .filter(|_| relative_block.is_none() || !job.1.uses_relative_path())
                {
                    let slot = *by_dir
                        .entry(cwd.map(Path::as_os_str))
                        .or_insert(groups.len());
                    if slot < groups.len() {
                        groups[slot].push(job);
                        continue;
                    }
                }
                groups.push(vec![job]);
            }
            let mut results = Vec::new();
            let mut retry = Vec::new();
            for result in files::in_parallel_up_to(limit, groups, |group| {
                if group.len() == 1 {
                    return Ok(vec![run(group[0])]);
                }
                let (cwd, _) = file_diff(group[0].1).unwrap();
                let paths: Vec<_> = group.iter().map(|(_, r)| file_diff(r).unwrap().1).collect();
                let Some(patches) = diff::file_patches(cwd, &paths) else {
                    return Err(group);
                };
                Ok(group
                    .into_iter()
                    .zip(patches)
                    .map(|((i, request), text)| {
                        Item::from_result(i + 1, request, Ok((Body::text(text), 0)))
                    })
                    .collect())
            }) {
                match result {
                    Ok(items) => results.extend(items),
                    Err(group) => retry.extend(group),
                }
            }
            if !retry.is_empty() {
                results.extend(files::in_parallel_up_to(limit, retry, run));
            }
            results
        };
        // Heavy scans own a separate pool. A diff with cwd moves the process
        // working directory, so run those groups serially after all shared work.
        std::thread::scope(|scope| {
            let heavy = (!heavy.is_empty()).then(|| {
                scope.spawn(|| files::in_parallel_up_to(workers.min(HEAVY_WORKERS), heavy, run))
            });
            items.extend(execute(light, workers));
            if let Some(heavy) = heavy {
                items.extend(heavy.join().unwrap());
            }
        });
        items.extend(execute(exclusive, 1));
    }
    items.sort_unstable_by_key(|item| item.index);
    items
}

fn print_all(items: &[Item], out: &mut impl Write) -> io::Result<()> {
    items.iter().try_for_each(|item| item.print(out))
}

/// Applies a top-level MCP `page` when a budgetless `bykit_batch` wraps a single paged file list.
pub(crate) fn apply_top_level_page(steps: &mut [Step], page: usize) -> Result<bool> {
    if page <= 1 {
        return Ok(false);
    }
    if steps.len() == 1 {
        if let Step::Valid(Request::Find {
            files: true,
            page: item_page,
            full,
            ..
        }) = &mut steps[0]
        {
            if *full {
                return Err(crate::input("full conflicts with page"));
            }
            if item_page.is_some() {
                return Err(crate::input("page is already set on the find request"));
            }
            *item_page = Some(page);
            return Ok(true);
        }
    }
    if steps.len() > 1
        && steps
            .iter()
            .any(|step| matches!(step, Step::Valid(Request::Find { files: true, .. })))
    {
        return Err(crate::input(
            "Only page 1 is available without a budget (for a paged find item, set page on that request)",
        ));
    }
    Ok(false)
}

/// Preserve item outcomes before rendering. Source lines can themselves say "error:".
pub(crate) fn execute_to_body(
    steps: &[Step],
    metrics: &mut crate::stats::BatchMetrics,
    compact: bool,
    ends: &mut Vec<usize>,
    saved: &mut usize,
    diagnostic_hint: Option<&str>,
    root_policy: RootPolicy<'_>,
) -> Body {
    let mut items = run_steps_with_find_paging(steps, false, files::READERS, compact, root_policy);
    // A pair of lookups that fits in one ordinary source read should not need
    // a second round trip for the bodies. Keep larger fan-outs compact.
    let bulk_limit = if items.len() == 2 {
        read::RANGE_BUDGET
    } else {
        12_000
    };
    let bulk = compact
        && items.len() > 1
        && items
            .iter()
            .filter(|item| matches!(item.status, Status::Ok))
            .map(|item| item.text.chars().count())
            .sum::<usize>()
            > bulk_limit;
    let threshold = if bulk {
        read::RANGE_BUDGET / 4
    } else {
        read::RANGE_BUDGET
    };
    let mut labels = Vec::new();
    let mut schema_errors = std::collections::HashMap::new();
    for (item, step) in items.iter_mut().zip(steps) {
        if compact {
            if let Step::Invalid { cmd, error, .. } = step {
                let first = *schema_errors.entry((cmd, error)).or_insert(item.index);
                if first != item.index {
                    item.error = Some(format!("same error as [{first}]"));
                }
            }
        }
        *saved += item.saved;
        if let Some(hint) = diagnostic_hint {
            if let Some(err) = &mut item.error {
                if err.contains("; looked in ") && !err.contains(hint) {
                    err.push_str(hint);
                }
            }
        }
        if let Step::Valid(request) = step {
            if matches!(
                request,
                Request::Symbol { .. }
                    | Request::Refs { .. }
                    | Request::Read {
                        symbol: Some(_),
                        ..
                    }
            ) {
                metrics.symbol_items += 1;
            }
            if compact && matches!(item.status, Status::Ok) {
                if let Some(path) = request.unscoped_read() {
                    let before = item.text.len();
                    read::focus_source(path, &mut item.text, threshold);
                    metrics.auto_outlines += usize::from(item.text.len() < before);
                }
            }
        }
        let label = match item.status {
            Status::Ok => {
                metrics.ok += 1;
                "ok"
            }
            Status::Empty => {
                metrics.no_matches += 1;
                item.error = None;
                item.summary.get_or_insert_with(|| "no matches".into());
                "empty"
            }
            Status::Partial => {
                metrics.partial += 1;
                "partial"
            }
            Status::Error => {
                metrics.errors += 1;
                "error"
            }
        };
        labels.push(format!("[{}] {} {label}", item.index, item.cmd));
    }
    // The referenced text is in this very response. Never rely on a different
    // client, a prior turn or an earlier page still being in the context window.
    let mut out = Vec::new();
    let mut seen = std::collections::HashMap::new();
    for item in &items {
        if compact && items.len() > 1 && matches!(item.status, Status::Ok) && item.text.len() > 128
        {
            let key = (
                item.cmd,
                &item.target,
                &item.text,
                &item.summary,
                item.unnumbered_source,
            );
            let first = *seen.entry(key).or_insert(item.index);
            if first != item.index {
                writeln!(
                    out,
                    "=== [{}] {} {} ===\nIdentical output to [{first}] above.",
                    item.index,
                    item.cmd,
                    item.target.replace(['\r', '\n'], " ")
                )
                .unwrap();
                metrics.duplicates += 1;
                ends.push(out.len());
                continue;
            }
        }
        item.print(&mut out).expect("writing to memory");
        ends.push(out.len());
    }
    let mut body = Body::text(String::from_utf8(out).expect("items are UTF-8"));
    if items.len() > 1 {
        body.index = Some(Box::new(move |cap| {
            let index = labels.join(" · ");
            if index.chars().count() <= cap {
                index
            } else {
                format!("{} items", labels.len())
            }
        }));
    }
    body
}

/// What one `bykit batch` call printed, for its stats record.
pub struct Outcome {
    pub code: i32,
    pub chars: usize,
    pub reason: Option<&'static str>,
}

pub fn run(file: Option<&Path>, json: bool, all: bool) -> Outcome {
    let plan = match file {
        Some(path) => std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", crate::files::display(path))),
        None => {
            let mut plan = String::new();
            io::stdin()
                .read_to_string(&mut plan)
                .map(|_| plan)
                .map_err(|error| format!("stdin: {error}"))
        }
    };
    let requests = match plan.and_then(|plan| parse(&plan)) {
        Ok(requests) => requests,
        Err(error) => {
            let message = format!("invalid batch plan: {error}");
            let rendered = crate::paging::render_plain(&message, usize::MAX, json);
            output::print(&rendered.text, 2);
            return Outcome {
                code: 2,
                chars: rendered.chars,
                reason: Some(if message.contains("os error") {
                    "io"
                } else {
                    "schema"
                }),
            };
        }
    };
    let items = run_plan(&requests, all, files::READERS);
    let failed = items.iter().any(|item| item.error.is_some());
    let mut text = Vec::new();
    if json {
        if serde_json::to_writer(&mut text, &items).is_ok() {
            text.push(b'\n');
        }
    } else {
        let _ = print_all(&items, &mut text);
    }
    let _ = io::stdout().lock().write_all(&text);
    Outcome {
        code: i32::from(failed),
        chars: String::from_utf8_lossy(&text).chars().count(),
        reason: failed.then_some("partial"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_arrays_and_json_lines() {
        let read = r#"{"cmd":"read","path":"one.rs"}"#;
        let find = r#"{"cmd":"find","pattern":"two","fixed":true}"#;
        for plan in [
            format!("[{read},{find}]"),
            format!("\u{feff}{read}\r\n\r\n{find}\r\n"),
        ] {
            let requests = parse(&plan).unwrap();
            assert!(matches!(
                &requests[..],
                [Request::Read { .. }, Request::Find { fixed: true, .. }]
            ));
        }
    }

    #[test]
    fn parallel_plans_match_the_serial_order_byte_for_byte() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for n in 0..6 {
            std::fs::write(
                root.join(format!("f{n}.rs")),
                format!("fn item{n}() {{\n    // marker {n}\n}}\n"),
            )
            .unwrap();
        }
        std::fs::write(root.join("data.json"), r#"{"a":{"b":[1,2]},"c":"x"}"#).unwrap();
        let path = |name: &str| serde_json::Value::from(root.join(name).to_string_lossy());
        let mut plan = Vec::new();
        for n in 0..6 {
            plan.push(serde_json::json!({"cmd":"read","path":path(&format!("f{n}.rs"))}));
            plan.push(serde_json::json!({"cmd":"find","pattern":format!("marker {n}"),"paths":[path(".")],"fixed":true}));
            plan.push(
                serde_json::json!({"cmd":"symbol","name":format!("item{n}"),"paths":[path(".")]}),
            );
            plan.push(serde_json::json!({"cmd":"json","path":path("data.json"),"query":"a.b"}));
        }
        plan.push(serde_json::json!({"cmd":"read","path":path("missing.rs")}));
        plan.push(serde_json::json!({"cmd":"find","pattern":"absent","paths":[path(".")]}));
        let requests = parse_value(&serde_json::Value::Array(plan)).unwrap();
        let serial = serde_json::to_string(&run_plan(&requests, true, 1)).unwrap();
        for workers in [2, 4, 16] {
            let parallel = serde_json::to_string(&run_plan(&requests, true, workers)).unwrap();
            assert_eq!(serial, parallel, "{workers} workers");
        }
        let items = run_plan(&requests, true, 4);
        assert!(items
            .iter()
            .enumerate()
            .all(|(at, item)| item.index == at + 1));
        assert!(items[24].error.as_deref().unwrap().contains("missing.rs"));
        assert_eq!(items[25].error.as_deref(), Some("no matches"));
        assert!(items[..24].iter().all(|item| item.error.is_none()));
    }

    #[test]
    fn parsed_values_name_the_failing_request() {
        let value = serde_json::json!([{"cmd":"read","path":"a"},{"cmd":"read","path":"b","x":1}]);
        let error = parse_value(&value).err().unwrap();
        assert!(error.starts_with("request 2: unknown field `x`"), "{error}");
        assert!(parse_value(&serde_json::json!({"cmd":"read"})).is_err());
    }

    #[test]
    fn rejects_unknown_commands_and_options() {
        for cmd in ["edit", "replace", "run", "port", "batch"] {
            let error = parse(&format!(r#"{{"cmd":"{cmd}"}}"#)).err().unwrap();
            assert!(error.contains("unknown variant"));
        }
        assert!(parse(r#"{"cmd":"json","path":"a.json","set":"a=2"}"#).is_err());
        assert!(parse(r#"{"cmd":"sql","database":"a.db","apply":true}"#).is_err());
        assert!(parse(r#"{"cmd":"sql","query":"SELECT 1"}"#).is_err());
        assert!(parse(r#"{"cmd":"log","paths":["a.log"],"pattern":"x"}"#).is_err());
    }

    #[test]
    fn parses_sql_and_log_fields() {
        let requests = parse(concat!(
            r#"{"cmd":"sql","database":"a.db","query":"SELECT 1","schema":true}"#,
            "\n",
            r#"{"cmd":"sql","path":"b.csv"}"#,
            "\n",
            r#"{"cmd":"log","paths":["a.log","logs"],"match":"ERROR"}"#,
            "\n",
            r#"{"cmd":"log","path":"b.log"}"#,
        ))
        .unwrap();
        assert!(matches!(
            &requests[..],
            [
                Request::Sql { schema: true, .. },
                Request::Sql {
                    schema: false,
                    query: None,
                    ..
                },
                Request::Log {
                    pattern: Some(_),
                    ..
                },
                Request::Log { pattern: None, .. },
            ]
        ));
        assert_eq!(requests[1].label(), ("sql", "b.csv".to_owned()));
        assert_eq!(requests[2].label(), ("log", "a.log logs".to_owned()));
        let error = Request::Log {
            path: None,
            paths: Vec::new(),
            pattern: None,
            query: None,
        }
        .execute(true, false)
        .err()
        .unwrap();
        assert!(error.message.contains("path or paths"));
        let requests = parse(r#"{"cmd":"log","path":"a.log","query":"INV-7 timeout"}"#).unwrap();
        assert!(matches!(
            &requests[..],
            [Request::Log {
                pattern: None,
                query: Some(_),
                ..
            }]
        ));
        let error = Request::Log {
            path: Some("a.log".into()),
            paths: Vec::new(),
            pattern: Some("x".into()),
            query: Some("y".into()),
        }
        .execute(true, false)
        .err()
        .unwrap();
        assert!(error.message.contains("mutually exclusive"));
    }

    #[test]
    fn allowed_fields_match_request_variants() {
        let probe_cmds = Request::deserialize(serde_json::json!({"cmd": "__probe__"}))
            .err()
            .unwrap()
            .to_string();
        let cmds: Vec<String> = probe_cmds
            .split("expected one of ")
            .nth(1)
            .unwrap()
            .split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect();
        for cmd in cmds {
            let (canon, allowed) = allowed_fields(&cmd).unwrap();
            assert_eq!(canon, cmd);
            let probe_fields =
                Request::deserialize(serde_json::json!({"cmd": cmd, "__probe__": 0}))
                    .err()
                    .unwrap()
                    .to_string();
            let serde_fields: std::collections::BTreeSet<String> = probe_fields
                .split("expected one of ")
                .nth(1)
                .unwrap()
                .split('`')
                .skip(1)
                .step_by(2)
                .map(str::to_owned)
                .collect();
            let listed: std::collections::BTreeSet<String> =
                allowed.iter().map(|s| (*s).to_owned()).collect();
            assert_eq!(listed, serde_fields, "cmd={cmd}");
        }
    }

    #[test]
    fn canonicalizes_matching_aliases_and_rejects_conflicts() {
        // Single search roots are an MCP convenience, not a CLI plan field.
        assert!(parse(r#"{"cmd":"find","pattern":"x","root":"src"}"#).is_err());
        for plan in [
            r#"[{"cmd":"edit","cmd":"read","path":"a"}]"#,
            r#"{"cmd":"read","path":"a","path":"b"}"#,
        ] {
            let error = parse(plan).err().unwrap();
            assert!(error.contains("duplicate field"), "{error}");
        }
        let ok = parse_value(&serde_json::json!([
            {"cmd": "json", "file": "a.json", "path": "a.json"},
            {"cmd": "find", "pattern": "x", "literal": true, "fixed": true},
            {"cmd": "sql", "database": "a.db", "path": "a.db"}
        ]))
        .unwrap();
        assert!(matches!(
            &ok[..],
            [
                Request::Json { path, .. },
                Request::Find { fixed: true, .. },
                Request::Sql { database, .. }
            ] if path == Path::new("a.json") && database == Path::new("a.db")
        ));

        for (bad, needle) in [
            (
                serde_json::json!([{"cmd": "json", "file": "a.json", "path": "b.json"}]),
                "conflicting file and path",
            ),
            (
                serde_json::json!([{"cmd": "find", "pattern": "x", "literal": true, "fixed": false}]),
                "conflicting literal and fixed",
            ),
            (
                serde_json::json!([{"cmd": "sql", "database": "a.db", "path": "b.db"}]),
                "conflicting database and path",
            ),
        ] {
            let err = parse_value(&bad).err().unwrap();
            assert!(err.contains(needle), "{err}");
        }
    }

    #[test]
    fn mcp_parse_isolates_bad_args_and_alias_conflicts_while_rejecting_unknowns() {
        let steps = parse_mcp_value(&serde_json::json!([
            {"cmd": "read", "path": "ok.rs"},
            {"cmd": "json", "file": "a.json", "path": "b.json"},
            {"cmd": "find", "pattern": "x", "literal": true, "fixed": false},
            {"cmd": "find", "pattern": "y", "context": -1},
            {"cmd": "read", "path": "ok.rs", "at": "bad"},
            {"cmd": "sql", "query": "SELECT 1"},
            {"cmd": "json", "file": "a.json", "path": "a.json"}
        ]))
        .unwrap();
        assert_eq!(steps.len(), 7);
        assert!(matches!(steps[0], Step::Valid(Request::Read { .. })));
        assert!(matches!(steps[1], Step::Invalid { cmd: "json", .. }));
        assert!(matches!(steps[2], Step::Invalid { cmd: "find", .. }));
        assert!(matches!(steps[3], Step::Invalid { cmd: "find", .. }));
        assert!(matches!(steps[4], Step::Invalid { cmd: "read", .. }));
        assert!(matches!(steps[5], Step::Invalid { cmd: "sql", .. }));
        assert!(matches!(steps[6], Step::Valid(Request::Json { .. })));

        // Unknown fields, unknown commands, and invalid envelopes still fail the whole plan.
        for (bad, needle) in [
            (
                serde_json::json!([
                    {"cmd": "read", "path": "ok.rs"},
                    {"cmd": "json", "file": "a.json", "path": "b.json", "extra": 1}
                ]),
                "request 2: unknown field `extra`",
            ),
            (
                serde_json::json!([
                    {"cmd": "read", "path": "ok.rs"},
                    {"cmd": "edit", "path": "ok.rs"}
                ]),
                "request 2: unknown variant `edit`",
            ),
            (
                serde_json::json!([{"path": "ok.rs"}]),
                "request 1: missing field `cmd`",
            ),
            (serde_json::json!([123]), "request 1:"),
        ] {
            let err = parse_mcp_value(&bad).err().unwrap();
            assert!(err.contains(needle), "{err}");
        }
    }

    #[test]
    fn parses_refs_and_impact_and_validates_multi_root_resolution() {
        let dir = tempfile::tempdir().unwrap();
        let root_a = dir.path().join("a");
        let root_b = dir.path().join("b");
        std::fs::create_dir_all(&root_a).unwrap();
        std::fs::create_dir_all(&root_b).unwrap();
        std::fs::write(root_a.join("only_a.rs"), "pub fn helper() {}\n").unwrap();
        std::fs::write(root_a.join("shared.rs"), "fn a() {}\n").unwrap();
        std::fs::write(root_b.join("shared.rs"), "fn b() {}\n").unwrap();

        let roots = [root_a.clone(), root_b.clone()];
        assert_eq!(
            resolve_relative_in_roots(Path::new("only_a.rs"), &roots).unwrap(),
            root_a.join("only_a.rs")
        );
        let ambig = resolve_relative_in_roots(Path::new("shared.rs"), &roots).unwrap_err();
        assert!(
            ambig.contains("matches 2 of 2 workspace roots") && ambig.contains("--cwd"),
            "{ambig}"
        );
        let missing = resolve_relative_in_roots(Path::new("absent.rs"), &roots).unwrap_err();
        assert!(
            missing.contains("client reported 2 workspace roots"),
            "{missing}"
        );

        let requests = parse(concat!(
            r#"{"cmd":"refs","name":"helper","paths":["src"],"glob":["*.rs"]}"#,
            "\n",
            r#"{"cmd":"impact","path":"src/lib.rs","depth":2,"imports":true}"#,
            "\n",
            r#"{"cmd":"impact","symbol":"helper","paths":["src"],"cwd":"repo"}"#,
        ))
        .unwrap();
        assert!(matches!(
            &requests[..],
            [
                Request::Refs { name, .. },
                Request::Impact {
                    depth: Some(2),
                    imports: true,
                    ..
                },
                Request::Impact {
                    symbol: Some(_),
                    cwd: Some(_),
                    ..
                },
            ] if name == "helper"
        ));
        assert_eq!(requests[0].label(), ("refs", "helper".to_owned()));
        assert_eq!(requests[1].label(), ("impact", "src/lib.rs".to_owned()));
        assert_eq!(requests[2].label(), ("impact", "helper".to_owned()));
        assert!(requests[0].heavy());
        assert!(requests[1].heavy());
        assert!(!requests[1].exclusive());
        assert!(requests[2].exclusive());

        let bad_depth = Request::Impact {
            path: Some(root_a.join("only_a.rs")),
            paths: Vec::new(),
            symbol: None,
            glob: Vec::new(),
            cwd: None,
            depth: Some(0),
            imports: false,
        }
        .execute(false, false)
        .err()
        .unwrap();
        assert!(
            bad_depth.message.contains("between 1 and 32"),
            "{}",
            bad_depth.message
        );
    }
}
