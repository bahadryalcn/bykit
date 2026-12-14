use crate::{
    batch, cache, data, diff, input, paging::Body, paging::Opts, process, read, search, sql, stats,
};
use serde_json::{json, Map, Value};
use std::{
    collections::VecDeque,
    hash::{BuildHasher, RandomState},
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    time::Instant,
};

const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

mod browser;

use browser::Sessions;

const INSTRUCTIONS: &str = "bykit_batch: parallel cached reads. Prefer bykit_symbol body:true or bykit_read lines over bulk full:true. Recheck with changes_only:true. bykit_find files:true pattern:* lists paths. bykit_json bykit_log bykit_diff bykit_sql (SQLite/CSV/JSONL: SELECT ... FROM data).";

/// Most requests one `bykit_batch` call runs.
const MAX_BATCH: usize = 32;

/// Added to the instructions by `--browser`.
const BROWSER_INSTRUCTIONS: &str = " bykit_page drives an isolated headless browser: http(s) url, ordered actions, waits and expects; output changes returns @refs, then only what changed.";

/// Validates `dir` as an existing directory and binds the process working directory to it.
pub fn bind_cwd(dir: &Path) -> crate::Result<()> {
    let meta = std::fs::metadata(dir).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            input(format!("--cwd {}: directory not found", dir.display()))
        } else {
            input(format!("--cwd {}: {error}", dir.display()))
        }
    })?;
    if !meta.is_dir() {
        return Err(input(format!("--cwd {}: not a directory", dir.display())));
    }
    std::env::set_current_dir(dir)
        .map_err(|error| input(format!("--cwd {}: {error}", dir.display())))
}

/// Serves until stdin closes. `stats` is the config's stats setting: each `tools/call` logs
/// one record named `mcp.<tool>`. The server keeps unchanged files in memory between calls
/// (see `cache`) unless `BYKIT_NO_CACHE` is set. `browser` adds `bykit_page`; the browser
/// sessions it opens are closed when this returns, however it ends.
pub fn serve(budget: usize, stats: bool, batch_only: bool, browser: bool) -> io::Result<()> {
    if batch_only && browser {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--browser cannot be combined with --batch-only",
        ));
    }
    cache::enable();
    let mut sessions = browser.then(Sessions::new);
    let result = match serve_stream(
        io::stdin().lock(),
        io::stdout().lock(),
        budget,
        stats,
        batch_only,
        sessions.as_mut(),
    ) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    };
    if let Some(sessions) = sessions.as_mut() {
        sessions.close_all();
    }
    result
}

fn serve_stream(
    mut reader: impl BufRead,
    mut writer: impl Write,
    budget: usize,
    stats: bool,
    batch_only: bool,
    mut sessions: Option<&mut Sessions>,
) -> io::Result<()> {
    let mut connection = Connection::default();
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? != 0 {
        let browser = sessions.as_deref_mut();
        if let Some(response) =
            handle_request(&line, budget, stats, batch_only, browser, &mut connection)
        {
            serde_json::to_writer(&mut writer, &response)?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
        line.clear();
    }
    Ok(())
}

fn rpc_error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

#[cfg(test)]
fn handle(line: &[u8], budget: usize, stats: bool) -> Option<Value> {
    handle_request(line, budget, stats, false, None, &mut Connection::default())
}

#[derive(Default)]
struct Connection {
    client: Option<&'static str>,
    hashes: RandomState,
    recent: VecDeque<(Instant, u64, Vec<u64>)>,
}

fn client_name(name: &str) -> Option<&'static str> {
    match name.trim().to_ascii_lowercase().as_str() {
        "codex-mcp-client" | "codex_cli_rs" | "codex-cli" | "codex_app_server" => Some("codex"),
        "claude-code" | "claude code" | "claude-ai" | "claude-desktop" => Some("claude"),
        "gemini-cli" => Some("gemini"),
        "cursor-vscode" => Some("cursor"),
        "agy" | "antigravity-ide" | "antigravity-cli" => Some("antigravity"),
        "opencode-cli" => Some("opencode"),
        other => stats::known_agent(other),
    }
}

impl Connection {
    // Compare fresh results. Keep only connection-local fingerprints, never files or arguments.
    fn observe(
        &mut self,
        args: &Value,
        text: &mut String,
        ends: &[usize],
        metrics: &mut stats::BatchMetrics,
    ) {
        let now = Instant::now();
        let key = self.hashes.hash_one(&args["requests"]);
        // Use renderer boundaries, never delimiters found in untrusted file text.
        // An explicitly budgeted response can have additional paging metadata.
        let whole = [text.len()];
        let ends = if ends.last() == Some(&text.len()) {
            ends
        } else {
            &whole
        };
        let ranges = || {
            std::iter::once(0)
                .chain(ends.iter().copied())
                .zip(ends.iter().copied())
        };
        let output: Vec<_> = ranges()
            .map(|(start, end)| self.hashes.hash_one(&text[start..end]))
            .collect();
        self.recent
            .retain(|(at, _, _)| now.duration_since(*at).as_secs() < 60);
        if let Some(pos) = self.recent.iter().position(|(_, k, _)| *k == key) {
            let (_, _, previous) = self.recent.remove(pos).unwrap();
            let same = previous == output;
            metrics.unchanged = usize::from(same);
            metrics.changed = usize::from(!same);
            if args["changes_only"] == true {
                const NOTE: &str = "Unchanged since the previous identical batch. Omit changes_only for full output.";
                if same && text.chars().count() > NOTE.len() {
                    *text = NOTE.to_owned();
                    metrics.suppressed = 1;
                } else if !same
                    && metrics.duplicates == 0
                    && previous.len() == output.len()
                    && previous.iter().zip(&output).any(|(a, b)| a == b)
                {
                    let mut reduced = String::new();
                    for (i, (start, end)) in ranges().enumerate() {
                        let item = &text[start..end];
                        if previous[i] == output[i] && item.chars().nth(128).is_some() {
                            reduced.push_str(&format!(
                                "=== [{}] Unchanged (omit changes_only for full output) ===\n",
                                i + 1
                            ));
                            metrics.suppressed = 1;
                        } else {
                            reduced.push_str(item);
                        }
                    }
                    if metrics.suppressed != 0 {
                        *text = reduced;
                    }
                }
            }
        }
        if self.recent.len() >= 128 {
            self.recent.pop_front();
        }
        self.recent.push_back((now, key, output));
    }
}

/// `sessions` is set only with `--browser`, and only then is `bykit_page` listed.
fn handle_request(
    line: &[u8],
    budget: usize,
    stats: bool,
    batch_only: bool,
    sessions: Option<&mut Sessions>,
    connection: &mut Connection,
) -> Option<Value> {
    let Ok(request) = serde_json::from_slice::<Value>(line) else {
        return Some(rpc_error(&Value::Null, -32700, "Parse error"));
    };
    let id = request.get("id");
    let method = request["method"].as_str();
    if request["jsonrpc"] != "2.0"
        || method.is_none()
        || id.is_some_and(|id| !(id.is_string() || id.is_i64() || id.is_u64()))
    {
        return Some(rpc_error(&Value::Null, -32600, "Invalid Request"));
    }
    // Notifications have no response. This server has no client-side state to update.
    let id = id?;
    let params = request.get("params");
    if params.is_some_and(|params| !params.is_object()) {
        return Some(rpc_error(id, -32602, "Expected an object for params"));
    }

    let browser = sessions.is_some();
    let mut tools = TOOLS
        .iter()
        .chain(std::iter::once(&BROWSER).filter(|_| browser))
        .filter(|tool| !batch_only || tool.name == "bykit_batch");
    let result = match method? {
        "initialize" => {
            connection.client = request["params"]["clientInfo"]["name"]
                .as_str()
                .and_then(client_name);
            connection.recent.clear();
            let version = request["params"]["protocolVersion"]
                .as_str()
                .filter(|version| PROTOCOL_VERSIONS.contains(version))
                .unwrap_or(PROTOCOL_VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "bykit", "version": env!("CARGO_PKG_VERSION")},
                "instructions": if batch_only {
                    "Use bykit_batch for cached parallel read, find, symbol, json, sql, log or diff. Prefer {cmd:symbol,name,body:true} or lines over bulk full:true. Recheck prior batches with top-level changes_only:true.".to_owned()
                } else if browser {
                    format!("{INSTRUCTIONS}{BROWSER_INSTRUCTIONS}")
                } else { INSTRUCTIONS.to_owned() }
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools.map(Tool::describe).collect::<Vec<_>>()}),
        "tools/call" => {
            let Some(name) = request["params"]["name"].as_str() else {
                return Some(rpc_error(id, -32602, "Expected a tool name"));
            };
            let Some(tool) = tools.find(|tool| tool.name == name) else {
                return Some(rpc_error(id, -32602, "Unknown tool"));
            };
            let start = Instant::now();
            let arguments = request["params"].get("arguments");
            let (result, call) = tool.call(arguments, budget, sessions, connection);
            let page = arguments
                .and_then(|args| args.get("page"))
                .and_then(Value::as_u64)
                .unwrap_or(1);
            stats::log(
                &format!("mcp.{}", tool.short_name()),
                i32::from(call.reason.is_some()),
                call.chars,
                call.saved,
                start.elapsed(),
                stats,
                Some(page.into()),
                call.reason,
                None,
                Some(stats::Measurement::Mcp(connection.client, call.batch)),
            );
            result
        }
        _ => return Some(rpc_error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

#[derive(Clone, Copy)]
enum Kind {
    String,
    Bool,
    Strings,
    Integer(usize, usize),
    /// The request list of `bykit_batch`; `batch::parse_value` checks each item.
    Requests,
    /// The steps of `bykit_page`: objects with one string each; `page::actions_from_flow`
    /// checks them.
    Steps,
    /// One of these strings.
    Choice(&'static [&'static str]),
}

impl Kind {
    fn schema(self) -> Value {
        match self {
            Self::String => json!({"type": "string"}),
            Self::Bool => json!({"type": "boolean"}),
            Self::Strings => json!({"type": "array", "items": {"type": "string"}}),
            Self::Integer(min, max) => json!({"type": "integer", "minimum": min, "maximum": max}),
            // Flat on purpose: one object type whose fields `cmd` selects; no `oneOf`, which
            // several MCP clients reject. The fields are those of `batch::Request`.
            Self::Requests => json!({
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["cmd"],
                    "properties": {
                        "cmd": {"type": "string", "enum": ["read", "symbol", "json", "find", "sql", "log", "diff"]},
                        "path": {"type": "string"},
                        "paths": {"type": "array", "items": {"type": "string"}},
                        "lines": {"type": "string"},
                        "symbol": {"type": "string"},
                        "at": {"type": "integer", "minimum": 1},
                        "outline": {"type": "boolean"},
                        "full": {"type":"boolean"},
                        "line_numbers": {"type": "boolean"},
                        "name": {"type": "string"},
                        "body": {"type": "boolean"},
                        "query": {"type": "string"},
                        "keys": {"type": "boolean"},
                        "pattern": {"type": "string"},
                        "glob": {"type": "array", "items": {"type": "string"}},
                        "fixed": {"type": "boolean"},
                        "files": {"type": "boolean"},
                        "count": {"type": "boolean"},
                        "database": {"type": "string"},
                        "schema": {"type": "boolean"},
                        "match": {"type": "string"},
                        "cwd": {"type": "string"},
                        "file": {"type": "string"},
                        "staged": {"type": "boolean"},
                        "base": {"type": "string"}
                    }
                }
            }),
            Self::Steps => json!({
                "type": "array",
                "maxItems": browser::MAX_STEPS,
                "items": {
                    "type": "object",
                    "minProperties": 1,
                    "maxProperties": 1,
                    "additionalProperties": {"type": "string"}
                }
            }),
            Self::Choice(values) => json!({"type": "string", "enum": values}),
        }
    }

    fn accepts(self, value: &Value) -> bool {
        match self {
            Self::String => value.is_string(),
            Self::Bool => value.is_boolean(),
            Self::Strings => value
                .as_array()
                .is_some_and(|items| items.iter().all(Value::is_string)),
            Self::Integer(min, max) => value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .is_some_and(|n| (min..=max).contains(&n)),
            Self::Requests => value.is_array(),
            Self::Steps => value.as_array().is_some_and(|steps| {
                steps.len() <= browser::MAX_STEPS
                    && steps.iter().all(|step| {
                        step.as_object().is_some_and(|step| {
                            step.len() == 1 && step.values().all(Value::is_string)
                        })
                    })
            }),
            Self::Choice(values) => value.as_str().is_some_and(|text| values.contains(&text)),
        }
    }
}

/// What a `tools/call` returned, for its stats record.
struct Call {
    batch: Option<stats::BatchMetrics>,
    chars: usize,
    saved: usize,
    /// Set when the result is an error.
    reason: Option<&'static str>,
}

struct Tool {
    name: &'static str,
    description: &'static str,
    fields: &'static [(&'static str, Kind)],
    required: &'static [&'static str],
}

use Kind::{Bool, Choice, Integer, Requests, Steps, String as Text, Strings};

/// Listed only with `--browser`; not read-only, and never paged (a second page would run
/// the actions again).
const BROWSER: Tool = Tool {
    name: "bykit_page",
    description: "Drive an isolated headless browser session kept between calls. url: http(s) page \
        to open; omit to stay on the current page. actions: ordered one-key steps, e.g. \
        [{\"fill\":\"#q=abc\"},{\"click\":\"#go\"},{\"wait_text\":\"Done\"},{\"expect\":\"text=Done\"}]; \
        *_ref steps take @N refs from earlier output. output: changes (default: interactive \
        @refs, later only what changed), interactive, summary or text; scope: CSS limiting it. \
        wait_for: CSS. close: end the session. No scripts or local files.",
    fields: &[
        ("session", Text),
        ("url", Text),
        ("actions", Steps),
        ("output", Choice(browser::OUTPUTS)),
        ("scope", Text),
        ("wait_for", Text),
        ("wait_ms", Integer(0, 10_000)),
        ("console", Bool),
        ("timeout", Integer(1, 60)),
        ("close", Bool),
    ],
    required: &[],
};

const TOOLS: &[Tool] = &[
    Tool {
        name: "bykit_find",
        description: "Regex or literal search. files:true with pattern:* lists paths.",
        fields: &[
            ("pattern", Text),
            ("files", Bool),
            ("paths", Strings),
            ("glob", Strings),
            ("ignore_case", Bool),
            ("literal", Bool),
            ("context", Integer(0, 20)),
        ],
        required: &["pattern"],
    },
    Tool {
        name: "bykit_read",
        description: "Read lines A:B, symbol or outline. Large code may return an outline. Set full:true for all source.",
        fields: &[
            ("path", Text),
            ("lines", Text),
            ("symbol", Text),
            ("outline", Bool),
            ("full", Bool),
            ("line_numbers", Bool),
        ],
        required: &["path"],
    },
    Tool {
        name: "bykit_symbol",
        description: "Find a declaration by name. body:true reads its definition.",
        fields: &[("name", Text), ("paths", Strings), ("body", Bool)],
        required: &["name"],
    },
    Tool {
        name: "bykit_json",
        description: "Query a JSON, YAML, or TOML file or list its keys.",
        fields: &[("file", Text), ("query", Text), ("keys", Bool)],
        required: &["file"],
    },
    Tool {
        name: "bykit_sql",
        description: "Query a SQLite database, `.csv`, or `.jsonl` file read-only (for CSV/JSONL, query \
            table `data`, e.g. `SELECT ... FROM data`), list tables, or inspect schema. Use instead \
            of sqlite3, python, or awk.",
        fields: &[("database", Text), ("query", Text), ("schema", Bool)],
        required: &["database"],
    },
    Tool {
        name: "bykit_diff",
        description: "Summarize Git changes or show a unified diff for one file. Use instead of `git diff` \
            for inspecting changes; cwd runs it in another repository.",
        fields: &[
            ("cwd", Text),
            ("paths", Strings),
            ("file", Text),
            ("staged", Bool),
            ("base", Text),
        ],
        required: &[],
    },
    Tool {
        name: "bykit_log",
        description: "Extract diagnostic lines from log files or directories, optionally by regex \
            match, or rank lines by query keywords (rare first) with context.",
        fields: &[("paths", Strings), ("match", Text), ("query", Text)],
        required: &["paths"],
    },
    Tool {
        name: "bykit_batch",
        description: "Run 1-32 parallel requests in order. Each needs cmd. \
            read: path, optional line_numbers, one of lines (A:B), symbol, at (line), outline, full:true (avoid bulk full reads). \
            symbol: name, paths, body:true for a known function. \
            Recheck with top-level changes_only:true within 60s. \
            json: path, query, keys. \
            find: pattern, paths, glob, fixed (literal), files or count (* + files lists paths). \
            sql: database (or path; SQLite, or .csv/.jsonl as table `data`), query, schema. \
            log: paths (or path), one of match (regex), query (keywords). \
            diff: cwd (repository folder), paths, file (unified diff), staged, base (REV).",
        fields: &[("requests", Requests), ("changes_only", Bool)],
        required: &["requests"],
    },
];

impl Tool {
    /// The name without its `bykit_` prefix, as stats records it.
    fn short_name(&self) -> &'static str {
        self.name.strip_prefix("bykit_").unwrap_or(self.name)
    }

    /// Whether a long result is paged; read-only tools only.
    fn pages(&self) -> bool {
        self.name != BROWSER.name
    }

    fn describe(&self) -> Value {
        let mut properties: Map<_, _> = self
            .fields
            .iter()
            .map(|(name, kind)| (name.to_string(), kind.schema()))
            .collect();
        if self.pages() {
            properties.insert(
                "page".into(),
                json!({"type": "integer", "minimum": 1, "description": "1-based page. See footer for next page."}),
            );
        }
        let annotations = if self.pages() {
            json!({"readOnlyHint": true})
        } else {
            json!({"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true})
        };
        json!({
            "name": self.name,
            "description": self.description,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": self.required,
                "additionalProperties": false
            },
            "annotations": annotations
        })
    }

    fn call(
        &self,
        arguments: Option<&Value>,
        budget: usize,
        sessions: Option<&mut Sessions>,
        connection: &mut Connection,
    ) -> (Value, Call) {
        let mut saved = 0;
        let mut batch = None;
        let mut ends = Vec::new();
        let empty = Map::new();
        let result = match arguments {
            Some(value) => value
                .as_object()
                .ok_or_else(|| input("Expected an arguments object")),
            None => Ok(&empty),
        }
        .and_then(|args| {
            let page = match args.get("page").filter(|_| self.pages()) {
                Some(value) => Some(
                    value
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .filter(|&n| n > 0)
                        .ok_or_else(|| {
                            input("Invalid argument: page (expected a positive integer)")
                        })?,
                ),
                None => None,
            };
            if budget == usize::MAX && page.is_some_and(|n| n > 1) {
                return Err(input("Only page 1 is available without a budget"));
            }
            let body = self.run(args, budget, sessions, &mut batch, &mut ends)?;
            if self.pages()
                && budget != usize::MAX
                && (page.is_some()
                    || (body.text.contains('\n')
                        && body.text.chars().take(budget.saturating_add(1)).count() > budget))
            {
                let rendered = crate::paging::render(
                    &body,
                    &Opts {
                        budget,
                        all: false,
                        json: false,
                        page,
                        slack: 0,
                    },
                )
                .map_err(input)?;
                if rendered.text.chars().take(budget.saturating_add(1)).count() > budget {
                    return Err(input("Raise --budget to fit a result page"));
                }
                saved = rendered.saved;
                Ok(rendered.text)
            } else {
                let text = match body.partial {
                    Some(note) => format!("({note})\n{}", body.text),
                    None => body.text,
                };
                if text.len() <= budget {
                    return Ok(text);
                }
                let whole = text.chars().count();
                let text = clip(text, budget);
                saved = whole.saturating_sub(text.chars().count());
                Ok(text)
            }
        });
        let (text, reason) = match result {
            Ok(mut text) => {
                if let Some(metrics) = &mut batch {
                    let args = arguments.expect("validated batch");
                    if saved == 0
                        && metrics.errors == 0
                        && metrics.partial == 0
                        && metrics.auto_outlines == 0
                        && args["page"].as_u64().unwrap_or(1) == 1
                    {
                        connection.observe(args, &mut text, &ends, metrics);
                    }
                }
                (text, None)
            }
            Err(error) => {
                let reason = crate::failure_reason(&format!("mcp.{}", self.short_name()), &error);
                (clip(error.message, budget), Some(reason.unwrap_or("other")))
            }
        };
        let call = Call {
            batch,
            chars: text.chars().count(),
            saved,
            reason,
        };
        let value =
            json!({"content": [{"type": "text", "text": text}], "isError": reason.is_some()});
        (value, call)
    }

    fn run(
        &self,
        args: &Map<String, Value>,
        budget: usize,
        sessions: Option<&mut Sessions>,
        batch: &mut Option<stats::BatchMetrics>,
        ends: &mut Vec<usize>,
    ) -> crate::Result<Body> {
        for name in self.required {
            if !args.contains_key(*name) {
                return Err(input(format!("Missing argument: {name}")));
            }
        }
        for (name, value) in args {
            if name == "page" && self.pages() {
                continue;
            }
            match self.fields.iter().find(|(field, _)| *field == name) {
                Some((_, kind)) if kind.accepts(value) => {}
                Some(_) => return Err(input(format!("Invalid argument: {name}"))),
                None => return Err(input(format!("Unknown argument: {name}"))),
            }
        }
        let string = |key| args.get(key).and_then(Value::as_str);
        let flag = |key| args.get(key).and_then(Value::as_bool).unwrap_or(false);
        let strings = |key| {
            args.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
        };
        let paths = || strings("paths").map(PathBuf::from).collect::<Vec<_>>();
        let path = |key| string(key).map(Path::new);
        match self.name {
            "bykit_find" => {
                let context = args.get("context").and_then(Value::as_u64).unwrap_or(0) as usize;
                search::search(&search::Query {
                    pattern: search::mcp_pattern(
                        string("pattern").unwrap_or_default(),
                        flag("files"),
                        flag("literal"),
                    ),
                    paths: &paths(),
                    globs: &strings("glob").map(str::to_owned).collect::<Vec<_>>(),
                    types: &[],
                    ignore_case: flag("ignore_case"),
                    literal: flag("literal"),
                    files: flag("files"),
                    count: false,
                    chars: search::LINE_CHARS,
                    before: context,
                    after: context,
                    strict: false,
                    deadline: Some(crate::scan_deadline()),
                    max: None,
                })
            }
            "bykit_read" => {
                let lines = string("lines");
                let symbol = string("symbol");
                let outline = flag("outline");
                if flag("full") && (lines.is_some() || symbol.is_some() || outline) {
                    return Err(input("full conflicts with a focused read"));
                }
                if usize::from(lines.is_some())
                    + usize::from(symbol.is_some())
                    + usize::from(outline)
                    > 1
                {
                    return Err(input("Choose one of lines, symbol, or outline"));
                }
                let file = path("path").expect("required path");
                let mut result = read::read(
                    file,
                    lines,
                    false,
                    symbol,
                    None,
                    outline,
                    None,
                    None,
                    &Opts {
                        budget,
                        all: true,
                        json: false,
                        page: None,
                        slack: 0,
                    },
                    args.get("line_numbers").and_then(Value::as_bool),
                )?;
                if budget == usize::MAX
                    && lines.is_none()
                    && symbol.is_none()
                    && !outline
                    && !flag("full")
                    && !args.contains_key("line_numbers")
                {
                    read::focus_source(file, &mut result.text, read::RANGE_BUDGET);
                }
                Ok(result)
            }
            "bykit_symbol" => read::symbol(
                &paths(),
                string("name").unwrap_or_default(),
                flag("body"),
                Some(crate::scan_deadline()),
            ),
            "bykit_json" => data::run(
                path("file").expect("required file"),
                string("query"),
                flag("keys"),
                &[],
                &[],
                &[],
                None,
            )
            .map(Body::text),
            "bykit_sql" => sql::run(
                path("database").expect("required database"),
                string("query"),
                flag("schema"),
            )
            .map(Body::text),
            "bykit_diff" => diff::run_in(
                path("cwd"),
                &paths(),
                path("file"),
                flag("staged"),
                string("base"),
            ),
            "bykit_log" => process::log_evidence(&paths(), string("match"), string("query"), false),
            "bykit_batch" => {
                let count = args["requests"].as_array().map_or(0, Vec::len);
                if !(1..=MAX_BATCH).contains(&count) {
                    return Err(input(format!(
                        "Invalid argument: requests (expected 1 to {MAX_BATCH} requests, got {count})"
                    )));
                }
                let requests = batch::parse_value(&args["requests"])
                    .map_err(|error| input(format!("invalid batch plan: {error}")))?;
                Ok(batch::execute_to_body(
                    &requests,
                    batch.insert(stats::BatchMetrics::default()),
                    budget == usize::MAX,
                    ends,
                ))
            }
            "bykit_page" => match sessions {
                Some(sessions) => browser::run(args, sessions, budget).map(Body::text),
                None => Err(input("bykit_page needs bykit mcp --browser")),
            },
            _ => unreachable!("tool must come from TOOLS or BROWSER"),
        }
    }
}

fn clip(mut text: String, budget: usize) -> String {
    if text.chars().nth(budget).is_some() {
        if budget == 0 {
            return String::new();
        }
        let end = text.char_indices().nth(budget - 1).map_or(0, |(i, _)| i);
        text.truncate(end);
        text.push('…');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notifications_have_no_response() {
        assert!(handle(
            br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            4000,
            false
        )
        .is_none());
    }

    #[test]
    fn negotiates_only_supported_versions() {
        for (requested, expected) in [("2024-11-05", "2024-11-05"), ("unknown", "2025-11-25")] {
            let message = json!({"jsonrpc":"2.0", "id":1, "method":"initialize", "params":{"protocolVersion":requested}});
            let response = handle(message.to_string().as_bytes(), 4000, false).unwrap();
            assert_eq!(response["result"]["protocolVersion"], expected);
            let instructions = response["result"]["instructions"].as_str().unwrap();
            assert!(!instructions.is_empty());
            assert!(
                instructions.chars().count() <= 280,
                "instructions too long ({} chars): {instructions}",
                instructions.chars().count()
            );
            assert!(instructions.contains("bykit_batch"));
            assert_eq!(TOOLS.len(), 8);
            for tool in TOOLS {
                assert!(
                    instructions.contains(tool.name),
                    "{} missing: {instructions}",
                    tool.name
                );
            }
        }
    }

    #[test]
    fn invalid_messages_use_rpc_error_codes() {
        for (message, code) in [
            ("{", -32700),
            ("[]", -32600),
            (r#"{"jsonrpc":"2.0","id":1,"method":"missing"}"#, -32601),
            (
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}}"#,
                -32602,
            ),
        ] {
            assert_eq!(
                handle(message.as_bytes(), 4000, false).unwrap()["error"]["code"],
                code
            );
        }
    }

    const FORBIDDEN: &[&str] = &[
        "anyOf",
        "oneOf",
        "allOf",
        "not",
        "$ref",
        "$defs",
        "if",
        "then",
        "else",
        "const",
        "patternProperties",
        "nullable",
    ];

    /// Checks one schema and those inside it; returns how deep arrays and objects nest
    /// below it (a string leaf is 0, an array of strings 1).
    fn check_schema(schema: &Value, at: &str) -> usize {
        let schema = schema
            .as_object()
            .unwrap_or_else(|| panic!("{at}: not an object"));
        for key in schema.keys() {
            assert!(!FORBIDDEN.contains(&key.as_str()), "{at}: {key}");
        }
        let kind = schema["type"]
            .as_str()
            .unwrap_or_else(|| panic!("{at}: type must be one string"));
        if let Some(values) = schema.get("enum") {
            let values = values.as_array().unwrap();
            assert!(
                !values.is_empty() && values.iter().all(Value::is_string),
                "{at}"
            );
        }
        match kind {
            "object" => {
                let properties = schema["properties"]
                    .as_object()
                    .unwrap_or_else(|| panic!("{at}: object without properties"));
                assert_eq!(schema["additionalProperties"], false, "{at}");
                for name in schema["required"].as_array().into_iter().flatten() {
                    assert!(
                        properties.contains_key(name.as_str().unwrap()),
                        "{at}: {name}"
                    );
                }
                1 + properties
                    .iter()
                    .map(|(name, inner)| check_schema(inner, &format!("{at}.{name}")))
                    .max()
                    .unwrap_or(0)
            }
            "array" => {
                let items = schema
                    .get("items")
                    .unwrap_or_else(|| panic!("{at}: array without items"));
                1 + check_schema(items, &format!("{at}[]"))
            }
            "string" | "integer" | "boolean" | "number" => 0,
            other => panic!("{at}: type {other}"),
        }
    }

    #[test]
    fn tool_schemas_stay_flat_and_strict() {
        let name = regex::Regex::new("^[a-zA-Z0-9_-]{1,64}$").unwrap();
        for tool in TOOLS {
            let described = tool.describe();
            let keys: Vec<_> = described.as_object().unwrap().keys().collect();
            assert_eq!(keys.len(), 4, "{}", tool.name);
            assert!(name.is_match(described["name"].as_str().unwrap()));
            assert!(!described["description"].as_str().unwrap().is_empty());
            assert_eq!(described["annotations"], json!({"readOnlyHint": true}));
            let schema = &described["inputSchema"];
            assert_eq!(schema["type"], "object");
            // Below the arguments object: `requests` (array), its item (object), `paths`
            // (array of strings).
            let depth = check_schema(schema, tool.name) - 1;
            assert!(depth <= 3, "{}: depth {depth}", tool.name);
        }
    }

    #[test]
    fn tools_list_stays_compact() {
        let response = handle(
            br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
            4000,
            false,
        )
        .unwrap();
        let size = response["result"].to_string().len();
        // 4,664 bytes when this bound was set: every tool's schema is sent with each
        // session, so growth needs a reason.
        assert!(size <= 5_500, "tools/list is {size} bytes");
    }

    /// The field names serde lists in "expected one of `a`, `b`" errors.
    fn listed(error: &str) -> Vec<String> {
        let list = error
            .split("expected one of ")
            .nth(1)
            .unwrap_or_else(|| panic!("{error}"));
        list.split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn batch_schema_matches_batch_requests() {
        let schema = Requests.schema();
        let item = &schema["items"];
        let commands: Vec<String> = item["properties"]["cmd"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_owned())
            .collect();
        let probe = batch::parse_value(&json!([{"cmd": "__probe__"}]))
            .err()
            .unwrap();
        assert_eq!(listed(&probe), commands);
        let tool = TOOLS
            .iter()
            .find(|tool| tool.name == "bykit_batch")
            .unwrap();
        let mut fields = std::collections::BTreeSet::from(["cmd".to_owned()]);
        for cmd in &commands {
            let probe = batch::parse_value(&json!([{"cmd": cmd, "__probe__": 0}]))
                .err()
                .unwrap();
            let own = listed(&probe);
            // The description lists each command with its fields.
            let line = tool
                .description
                .split(". ")
                .find(|part| part.trim_start().starts_with(&format!("{cmd}: ")))
                .unwrap_or_else(|| panic!("{cmd} missing in the description"));
            for field in &own {
                assert!(line.contains(field.as_str()), "{cmd}: {field}");
            }
            fields.extend(own);
        }
        let properties: std::collections::BTreeSet<_> = item["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(fields, properties);
    }

    #[test]
    fn batch_calls_check_the_plan_and_report_item_errors_inline() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "alpha\n").unwrap();
        let file = file.to_string_lossy().into_owned();
        let call = |requests: Value| {
            let message = json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":"bykit_batch","arguments":{"requests":requests}}});
            let response = handle(message.to_string().as_bytes(), 4000, false).unwrap();
            let result = &response["result"];
            (
                result["isError"].as_bool().unwrap(),
                result["content"][0]["text"].as_str().unwrap().to_owned(),
            )
        };
        let (error, text) = call(json!([
            {"cmd":"read","path":file},
            {"cmd":"read","path":"missing.txt"}
        ]));
        assert!(!error, "{text}");
        assert!(text.starts_with("=== [1] read "), "{text}");
        assert!(
            text.contains("1: alpha") || text.contains("alpha"),
            "{text}"
        );
        assert!(
            text.contains("=== [2] read missing.txt ===\nerror: "),
            "{text}"
        );
        for (requests, message) in [
            (json!([]), "expected 1 to 32"),
            (json!(vec![json!({"cmd":"read","path":file}); 33]), "got 33"),
            (
                json!([{"cmd":"read","path":file,"extra":true}]),
                "unknown field `extra`",
            ),
            (
                json!([{"cmd":"edit","path":file}]),
                "unknown variant `edit`",
            ),
            (json!({"cmd":"read"}), "Invalid argument: requests"),
        ] {
            let (error, text) = call(requests);
            assert!(error, "{text}");
            assert!(text.contains(message), "{text}");
        }
    }

    #[test]
    fn browser_tool_is_opt_in_compact_and_never_paged() {
        let list = br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        let names = |response: &Value| -> Vec<String> {
            response["result"]["tools"]
                .as_array()
                .unwrap()
                .iter()
                .map(|tool| tool["name"].as_str().unwrap().to_owned())
                .collect()
        };
        let plain = handle(list, 4000, false).unwrap();
        assert!(!names(&plain).contains(&"bykit_page".to_owned()));
        let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"bykit_page","arguments":{"url":"http://127.0.0.1/"}}});
        let refused = handle(call.to_string().as_bytes(), 4000, false).unwrap();
        assert_eq!(refused["error"]["code"], -32602);

        let mut sessions = Sessions::with_prefix("mcpunit-".into());
        let listed = handle_request(
            list,
            4000,
            false,
            false,
            Some(&mut sessions),
            &mut Connection::default(),
        )
        .unwrap();
        let tools = listed["result"]["tools"].as_array().unwrap();
        assert_eq!(names(&listed).len(), TOOLS.len() + 1);
        let page = tools
            .iter()
            .find(|tool| tool["name"] == "bykit_page")
            .unwrap();
        assert_eq!(page["annotations"]["readOnlyHint"], false);
        let properties = page["inputSchema"]["properties"].as_object().unwrap();
        assert!(!properties.contains_key("page"));
        assert_eq!(page["inputSchema"]["additionalProperties"], false);
        assert_eq!(properties["output"]["enum"], json!(browser::OUTPUTS));
        assert!(
            page.to_string().len() <= 2_000,
            "bykit_page is {} bytes",
            page.to_string().len()
        );
        // The read-only tools stay exactly as without --browser.
        let plain_tools = plain["result"]["tools"].as_array().unwrap();
        assert_eq!(&tools[..TOOLS.len()], plain_tools.as_slice());

        let init = br#"{"jsonrpc":"2.0","id":3,"method":"initialize","params":{}}"#;
        let instructions = handle_request(
            init,
            4000,
            false,
            false,
            Some(&mut sessions),
            &mut Connection::default(),
        )
        .unwrap()["result"]["instructions"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(instructions.starts_with(INSTRUCTIONS) && instructions.contains("bykit_page"));

        // Wrong input is a tool error, not a protocol error, and starts no browser.
        for (arguments, message) in [
            (json!({"url": "file:///etc/hosts"}), "http(s)"),
            (
                json!({"url": "http://h/", "page": 2}),
                "Unknown argument: page",
            ),
            (
                json!({"url": "http://h/", "timeout": 0}),
                "Invalid argument: timeout",
            ),
            (
                json!({"url": "http://h/", "output": "eval"}),
                "Invalid argument: output",
            ),
            (
                json!({"url": "http://h/", "actions": {"click": "#a"}}),
                "Invalid argument: actions",
            ),
            (
                json!({"url": "http://h/", "actions": [{"click": "#a", "press": "Enter"}]}),
                "Invalid argument: actions",
            ),
            (
                json!({"url": "http://h/", "actions": [{"eval": "1"}]}),
                "not available",
            ),
            (
                json!({"url": "http://h/", "eval": "1"}),
                "Unknown argument: eval",
            ),
        ] {
            let call = json!({"jsonrpc":"2.0","id":4,"method":"tools/call",
                "params":{"name":"bykit_page","arguments":arguments}});
            let response = handle_request(
                call.to_string().as_bytes(),
                4000,
                false,
                false,
                Some(&mut sessions),
                &mut Connection::default(),
            )
            .unwrap();
            let result = &response["result"];
            let text = result["content"][0]["text"].as_str().unwrap();
            assert_eq!(result["isError"], true, "{arguments}: {text}");
            assert!(text.contains(message), "{arguments}: {text}");
        }
    }

    #[test]
    fn browser_and_batch_only_exclude_each_other() {
        let error = serve(4000, false, true, true).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn clips_without_splitting_unicode() {
        assert_eq!(clip("é🙂a".into(), 2), "é…");
        assert_eq!(clip("é🙂".into(), 2), "é🙂");
        assert_eq!(clip("é".into(), 0), "");
    }
}
