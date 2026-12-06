use crate::{
    data, output,
    paging::{Body, Opts},
    read, scan_deadline, search, Result,
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    Read {
        path: PathBuf,
        lines: Option<String>,
        symbol: Option<String>,
        at: Option<usize>,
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
        fixed: bool,
        #[serde(default)]
        files: bool,
        #[serde(default)]
        count: bool,
    },
}

fn parse(plan: &str) -> std::result::Result<Vec<Request>, String> {
    let plan = plan.strip_prefix('\u{feff}').unwrap_or(plan);
    if plan.trim_start().starts_with('[') {
        return serde_json::from_str(plan).map_err(|error| error.to_string());
    }
    plan.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            serde_json::from_str(line).map_err(|error| format!("line {}: {error}", index + 1))
        })
        .collect()
}

impl Request {
    fn label(&self) -> (&'static str, String) {
        match self {
            Self::Read { path, .. } => ("read", crate::files::display(path)),
            Self::Symbol { name, .. } => ("symbol", name.clone()),
            Self::Json { path, .. } => ("json", crate::files::display(path)),
            Self::Find { pattern, .. } => ("find", pattern.clone()),
        }
    }

    fn execute(&self, all: bool) -> Result<Body> {
        match self {
            Self::Read {
                path,
                lines,
                symbol,
                at,
                outline,
            } => {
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
                )
            }
            Self::Symbol { name, paths, body } => {
                read::symbol(paths, name, *body, (!all).then(scan_deadline))
            }
            Self::Json { path, query, keys } => {
                data::run(path, query.as_deref(), *keys, &[], &[], &[], None).map(Body::text)
            }
            Self::Find {
                pattern,
                paths,
                fixed,
                files,
                count,
            } => {
                if *files && *count {
                    return Err(crate::input("find files and count are mutually exclusive"));
                }
                search::search(&search::Query {
                    pattern,
                    paths,
                    globs: &[],
                    types: &[],
                    ignore_case: false,
                    literal: *fixed,
                    files: *files,
                    count: *count,
                    chars: search::LINE_CHARS,
                    before: 0,
                    after: 0,
                    strict: false,
                    deadline: (!all).then(scan_deadline),
                    max: None,
                })
            }
        }
    }
}

#[derive(Serialize)]
struct Item {
    index: usize,
    cmd: &'static str,
    target: String,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl Item {
    fn run(index: usize, request: &Request, all: bool) -> Self {
        let (cmd, target) = request.label();
        let (text, summary, error) = match request.execute(all) {
            Ok(body) => {
                let error = body.partial.or_else(|| {
                    (matches!(request, Request::Find { .. } | Request::Symbol { .. })
                        && body.total == Some(0))
                    .then(|| "no matches".into())
                });
                (body.text, body.summary, error)
            }
            Err(error) => (String::new(), None, Some(error.message)),
        };
        Self {
            index,
            cmd,
            target,
            text,
            summary,
            error,
        }
    }

    fn print(&self, out: &mut impl Write) -> io::Result<()> {
        let target = self.target.replace(['\r', '\n'], " ");
        writeln!(out, "=== [{}] {} {} ===", self.index, self.cmd, target)?;
        if !self.text.is_empty() {
            writeln!(out, "{}", self.text.trim_end_matches('\n'))?;
        }
        if let Some(summary) = &self.summary {
            writeln!(out, "{summary}")?;
        }
        if let Some(error) = &self.error {
            writeln!(out, "error: {error}")?;
        }
        Ok(())
    }
}

pub fn run(file: Option<&Path>, json: bool, all: bool) -> i32 {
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
            return 2;
        }
    };
    let mut out = io::stdout().lock();
    let mut failed = false;
    let items = requests.iter().enumerate().map(|(index, request)| {
        let item = Item::run(index + 1, request, all);
        failed |= item.error.is_some();
        item
    });
    if json {
        let items: Vec<_> = items.collect();
        if serde_json::to_writer(&mut out, &items).is_ok() {
            let _ = writeln!(out);
        }
    } else {
        for item in items {
            let _ = item.print(&mut out);
        }
    }
    i32::from(failed)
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
    fn rejects_unknown_commands_and_options() {
        for cmd in ["edit", "replace", "run", "port", "batch"] {
            let error = parse(&format!(r#"{{"cmd":"{cmd}"}}"#)).err().unwrap();
            assert!(error.contains("unknown variant"));
        }
        assert!(parse(r#"{"cmd":"json","path":"a.json","set":"a=2"}"#).is_err());
    }
}
