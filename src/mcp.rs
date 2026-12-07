use crate::{data, diff, input, paging::Body, paging::Opts, process, read, search, sql};
use serde_json::{json, Map, Value};
use std::{
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
};

const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub fn serve(budget: usize) -> io::Result<()> {
    match serve_stream(io::stdin().lock(), io::stdout().lock(), budget) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

fn serve_stream(mut reader: impl BufRead, mut writer: impl Write, budget: usize) -> io::Result<()> {
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? != 0 {
        if let Some(response) = handle(&line, budget) {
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

fn handle(line: &[u8], budget: usize) -> Option<Value> {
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

    let result = match method? {
        "initialize" => {
            let version = request["params"]["protocolVersion"]
                .as_str()
                .filter(|version| PROTOCOL_VERSIONS.contains(version))
                .unwrap_or(PROTOCOL_VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "bykit", "version": env!("CARGO_PKG_VERSION")}
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": TOOLS.iter().map(Tool::describe).collect::<Vec<_>>()}),
        "tools/call" => {
            let Some(name) = request["params"]["name"].as_str() else {
                return Some(rpc_error(id, -32602, "Expected a tool name"));
            };
            let Some(tool) = TOOLS.iter().find(|tool| tool.name == name) else {
                return Some(rpc_error(id, -32602, "Unknown tool"));
            };
            tool.call(request["params"].get("arguments"), budget)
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
}

impl Kind {
    fn schema(self) -> Value {
        match self {
            Self::String => json!({"type": "string"}),
            Self::Bool => json!({"type": "boolean"}),
            Self::Strings => json!({"type": "array", "items": {"type": "string"}}),
            Self::Integer(min, max) => json!({"type": "integer", "minimum": min, "maximum": max}),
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
        }
    }
}

struct Tool {
    name: &'static str,
    description: &'static str,
    fields: &'static [(&'static str, Kind)],
    required: &'static [&'static str],
}

use Kind::{Bool, Integer, String as Text, Strings};

const TOOLS: &[Tool] = &[
    Tool {
        name: "bykit_find",
        description: "Search paths (default current directory) for a regex or literal text.",
        fields: &[
            ("pattern", Text),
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
        description: "Read a file, 1-based line range (A:B), symbol, or declaration outline.",
        fields: &[
            ("path", Text),
            ("lines", Text),
            ("symbol", Text),
            ("outline", Bool),
        ],
        required: &["path"],
    },
    Tool {
        name: "bykit_symbol",
        description: "Find named declarations across paths (default current directory).",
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
        description: "Query a SQLite database read-only, list tables, or inspect schema.",
        fields: &[("database", Text), ("query", Text), ("schema", Bool)],
        required: &["database"],
    },
    Tool {
        name: "bykit_diff",
        description: "Summarize Git changes or show a unified diff for one file.",
        fields: &[
            ("paths", Strings),
            ("file", Text),
            ("staged", Bool),
            ("base", Text),
        ],
        required: &[],
    },
    Tool {
        name: "bykit_log",
        description: "Extract diagnostic lines from log files or directories, optionally by regex.",
        fields: &[("paths", Strings), ("match", Text)],
        required: &["paths"],
    },
];

impl Tool {
    fn describe(&self) -> Value {
        let mut properties: Map<_, _> = self
            .fields
            .iter()
            .map(|(name, kind)| (name.to_string(), kind.schema()))
            .collect();
        properties.insert(
            "page".into(),
            json!({"type": "integer", "minimum": 1, "description": "Result page, starting at 1. Request the page named in the footer for more."}),
        );
        json!({
            "name": self.name,
            "description": self.description,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": self.required,
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true}
        })
    }

    fn call(&self, arguments: Option<&Value>, budget: usize) -> Value {
        let empty = Map::new();
        let result = match arguments {
            Some(value) => value
                .as_object()
                .ok_or_else(|| input("Expected an arguments object")),
            None => Ok(&empty),
        }
        .and_then(|args| {
            let page = match args.get("page") {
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
            let body = self.run(args, budget)?;
            if page.is_some()
                || (body.text.contains('\n')
                    && body.text.chars().take(budget.saturating_add(1)).count() > budget)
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
                Ok(rendered.text)
            } else {
                let text = match body.partial {
                    Some(note) => format!("({note})\n{}", body.text),
                    None => body.text,
                };
                Ok(clip(text, budget))
            }
        });
        let (text, is_error) = match result {
            Ok(text) => (text, false),
            Err(error) => (clip(error.message, budget), true),
        };
        json!({"content": [{"type": "text", "text": text}], "isError": is_error})
    }

    fn run(&self, args: &Map<String, Value>, budget: usize) -> crate::Result<Body> {
        for name in self.required {
            if !args.contains_key(*name) {
                return Err(input(format!("Missing argument: {name}")));
            }
        }
        for (name, value) in args {
            if name == "page" {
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
                    pattern: string("pattern").unwrap_or_default(),
                    paths: &paths(),
                    globs: &strings("glob").map(str::to_owned).collect::<Vec<_>>(),
                    types: &[],
                    ignore_case: flag("ignore_case"),
                    literal: flag("literal"),
                    files: false,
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
                if usize::from(lines.is_some())
                    + usize::from(symbol.is_some())
                    + usize::from(outline)
                    > 1
                {
                    return Err(input("Choose one of lines, symbol, or outline"));
                }
                read::read(
                    path("path").expect("required path"),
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
                )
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
            "bykit_diff" => diff::run(&paths(), path("file"), flag("staged"), string("base")),
            "bykit_log" => process::log_evidence(&paths(), string("match"), false),
            _ => unreachable!("tool must come from TOOLS"),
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
            4000
        )
        .is_none());
    }

    #[test]
    fn negotiates_only_supported_versions() {
        for (requested, expected) in [("2024-11-05", "2024-11-05"), ("unknown", "2025-11-25")] {
            let message = json!({"jsonrpc":"2.0", "id":1, "method":"initialize", "params":{"protocolVersion":requested}});
            let response = handle(message.to_string().as_bytes(), 4000).unwrap();
            assert_eq!(response["result"]["protocolVersion"], expected);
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
                handle(message.as_bytes(), 4000).unwrap()["error"]["code"],
                code
            );
        }
    }

    #[test]
    fn clips_without_splitting_unicode() {
        assert_eq!(clip("é🙂a".into(), 2), "é…");
        assert_eq!(clip("é🙂".into(), 2), "é🙂");
        assert_eq!(clip("é".into(), 0), "");
    }
}
