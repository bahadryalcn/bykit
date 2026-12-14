use crate::{
    data, diff, files, output,
    paging::{Body, Opts},
    process, read, scan_deadline, search, sql, Result,
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

/// Requests that scan directory trees, each already on up to 16 threads of its own.
const HEAVY_WORKERS: usize = 2;

#[derive(Deserialize)]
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
        #[serde(default)]
        fixed: bool,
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

/// The requests of an already parsed JSON array, as the `bykit_batch` MCP tool receives them.
pub(crate) fn parse_value(value: &serde_json::Value) -> std::result::Result<Vec<Request>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| "expected an array of requests".to_owned())?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            Request::deserialize(item).map_err(|error| format!("request {}: {error}", index + 1))
        })
        .collect()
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
        matches!(self, Self::Symbol { .. } | Self::Find { .. })
    }

    /// A diff in another folder moves the process working directory, so it runs alone.
    fn exclusive(&self) -> bool {
        matches!(self, Self::Diff { cwd: Some(_), .. })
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
        }
    }

    /// True when this request depends on the process working directory (omitted paths/cwd or
    /// any relative path). Explicit absolute targets return `false`.
    pub(crate) fn uses_relative_path(&self) -> bool {
        match self {
            Self::Read { path, .. } | Self::Json { path, .. } => !path.is_absolute(),
            Self::Sql { database, .. } => !database.is_absolute(),
            Self::Find { paths, .. } | Self::Symbol { paths, .. } => {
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
        }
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
                files,
                count,
                page,
                full,
            } => {
                if *files && *count {
                    return Err(crate::input("find files and count are mutually exclusive"));
                }
                let result = search::mcp_search(
                    &search::Query {
                        pattern,
                        paths,
                        globs: glob,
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
            } => sql::run(database, query.as_deref(), *schema).map(|text| (Body::text(text), 0)),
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
        }
    }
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
        let (cmd, target) = request.label();
        if let Some(reason) = relative_block.filter(|_| request.uses_relative_path()) {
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
        let mut status = Status::Ok;
        let (text, summary, error, unnumbered_source, saved) =
            match request.execute(all, compact_find) {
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
        writeln!(out, "=== [{}] {} {} ===", self.index, self.cmd, target)?;
        if self.unnumbered_source {
            writeln!(out, "{}", self.text)?;
        } else if !self.text.is_empty() {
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

/// Runs every request and returns the items in plan order. Reads, JSON, SQL and log queries share
/// up to `workers` threads; `find` and `symbol` run on at most `HEAVY_WORKERS` of their own,
/// since each one already scans on several threads. A `diff` with a `cwd` moves the working
/// directory, so those run one at a time after the rest. One worker runs the plan in order.
pub(crate) fn run_plan(requests: &[Request], all: bool, workers: usize) -> Vec<Item> {
    run_plan_with_find_paging(requests, all, workers, false, None)
}

fn run_plan_with_find_paging(
    requests: &[Request],
    all: bool,
    workers: usize,
    compact_find: bool,
    relative_block: Option<&str>,
) -> Vec<Item> {
    let run = |(index, request): (usize, &Request)| {
        (
            index,
            Item::run(index + 1, request, all, compact_find, relative_block),
        )
    };
    if workers <= 1 {
        return requests
            .iter()
            .enumerate()
            .map(run)
            .map(|(_, item)| item)
            .collect();
    }
    let (exclusive, shared): (Vec<_>, Vec<_>) = requests
        .iter()
        .enumerate()
        .partition(|(_, request)| request.exclusive());
    let (heavy, light): (Vec<_>, Vec<_>) =
        shared.into_iter().partition(|(_, request)| request.heavy());
    let mut items = std::thread::scope(|scope| {
        let heavy = (!heavy.is_empty()).then(|| {
            scope.spawn(|| files::in_parallel_up_to(workers.min(HEAVY_WORKERS), heavy, run))
        });
        let mut items = files::in_parallel_up_to(workers, light, run);
        if let Some(heavy) = heavy {
            items.extend(heavy.join().unwrap());
        }
        items
    });
    items.extend(exclusive.into_iter().map(run));
    items.sort_unstable_by_key(|(index, _)| *index);
    items.into_iter().map(|(_, item)| item).collect()
}

fn print_all(items: &[Item], out: &mut impl Write) -> io::Result<()> {
    items.iter().try_for_each(|item| item.print(out))
}

/// Applies a top-level MCP `page` when a budgetless `bykit_batch` wraps a single paged file list.
pub(crate) fn apply_top_level_page(requests: &mut [Request], page: usize) -> Result<bool> {
    if page <= 1 {
        return Ok(false);
    }
    if requests.len() == 1 {
        if let Request::Find {
            files: true,
            page: item_page,
            full,
            ..
        } = &mut requests[0]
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
    if requests.len() > 1
        && requests
            .iter()
            .any(|req| matches!(req, Request::Find { files: true, .. }))
    {
        return Err(crate::input(
            "Only page 1 is available without a budget (for a paged find item, set page on that request)",
        ));
    }
    Ok(false)
}

/// Preserve item outcomes before rendering. Source lines can themselves say "error:".
pub(crate) fn execute_to_body(
    requests: &[Request],
    metrics: &mut crate::stats::BatchMetrics,
    compact: bool,
    ends: &mut Vec<usize>,
    saved: &mut usize,
    diagnostic_hint: Option<&str>,
    relative_block: Option<&str>,
) -> Body {
    let mut items =
        run_plan_with_find_paging(requests, false, files::READERS, compact, relative_block);
    // Several medium files can overflow a client's tool-result window even
    // when none is individually large. Never clip or change an explicit view.
    let bulk = compact
        && items.len() > 1
        && items
            .iter()
            .filter(|item| matches!(item.status, Status::Ok))
            .map(|item| item.text.chars().count())
            .sum::<usize>()
            > 12_000;
    let threshold = if bulk {
        read::RANGE_BUDGET / 4
    } else {
        read::RANGE_BUDGET
    };
    let mut labels = Vec::new();
    for (item, request) in items.iter_mut().zip(requests) {
        *saved += item.saved;
        if let Some(hint) = diagnostic_hint {
            if let Some(err) = &mut item.error {
                if err.contains("; looked in ") && !err.contains(hint) {
                    err.push_str(hint);
                }
            }
        }
        if matches!(
            request,
            Request::Symbol { .. }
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
}
