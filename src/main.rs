mod capture;
mod config;
mod data;
mod diff;
mod files;
mod output;
mod page;
mod paging;
mod patch;
mod port;
mod process;
mod read;
mod runners;
mod search;
mod serve;
mod session;
mod shot;
mod sql;
mod stats;

use clap::{Parser, Subcommand};
use paging::{Body, Opts};
use std::{
    io::Read,
    path::PathBuf,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Error>;
#[derive(Debug)]
struct Error {
    message: String,
    code: i32,
}
fn input(message: impl Into<String>) -> Error {
    Error {
        message: message.into(),
        code: 2,
    }
}
fn failed(message: impl Into<String>) -> Error {
    Error {
        message: message.into(),
        code: 1,
    }
}
impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        failed(value.to_string())
    }
}
impl From<serde_json::Error> for Error {
    fn from(value: serde_json::Error) -> Self {
        input(value.to_string())
    }
}

const EDIT_HELP: &str = r#"Apply edits from stdin or --file: a raw patch (no escaping) or, if the input starts with `{`, a JSON plan.

Raw patch:
  *** src/a.ts
  @@                       (optional; also `@@ -8,3 +8,3 @@`; starts the next hunk)
   context line            (leading space)
  -removed line
  +added line              (a bare `+` is a blank added line)
  @@ old                   (fragment: exact text, may start/end mid-line; `@@ old all` = every match)
  text to find
  @@ new
  replacement
  @@ end
  *** append src/a.ts      (text added at the end of the file)
  *** create src/new.ts    (new file; content verbatim until the next `*** ` line)
A hunk's old text (context + `-`) as whole lines must occur exactly once: add context to make
it unique. An empty line in a hunk is a blank context line. Fragment text has no trailing
newline (add an empty line before the marker for one); only exact marker lines count inside.
Consecutive fragments need only one closing `@@ end`: an `@@ old` after `@@ new` starts the next.

JSON plan:
  {"edits": [
    {"path": "src/a.ts", "old": "exact text", "new": "replacement", "all": false},
    {"path": "src/a.ts", "from": "fn start(", "to": "\n}\n", "new": "whole block"},
    {"path": "src/a.ts", "lines": "67:104", "new": "text"},
    {"path": "src/b.ts", "changes": [{"old": "a", "new": "b"}, {"old": "c", "new": "d"}]},
    {"path": "src/a.ts", "append": "text"},
    {"path": "src/new.ts", "create": "content"}
  ]}
`old` must match once (unless "all"); `from`/`to` replace from the start of `from` to the
end of `to`; `lines` are 1-based as in `bykit read --lines`. "\n" in code is "\\n" in JSON.

Nothing is written unless every edit applies; all failures are listed at once ("edit N")
with the closest line. Line endings, BOM and encoding are kept.
  bash:        bykit edit <<'EOF'        PowerShell:  @'...'@ | bykit edit
  any shell:   bykit edit --file plan.json"#;

#[derive(Parser)]
#[command(version, about = "Compact, safe file work for coding agents")]
struct Cli {
    /// Page size in characters
    #[arg(long, global = true)]
    budget: Option<usize>,
    /// Show page N (1-based) of a long result
    #[arg(long, global = true, value_name = "N", conflicts_with = "all")]
    page: Option<usize>,
    /// Print everything: no budget, no paging
    #[arg(long, global = true)]
    all: bool,
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Summarize Git changes or show one unified diff
    Diff {
        paths: Vec<PathBuf>,
        #[arg(long)]
        file: Option<PathBuf>,
        #[arg(long)]
        staged: bool,
    },
    /// Query or edit structured data
    #[command(
        after_help = "Examples:\n  bykit json package.json scripts\n  bykit json en.json --missing-in de.json\n  bykit json src/locales --has \"Save\" --has \"Copy link\"   # which locale files hold each key\n  bykit json de.json --set '{\"Copy\": \"Kopieren\", \"Save\": \"Speichern\"}'
  bykit json src/locales --set-each '{\"de.json\": {\"Save\": \"Speichern\"}, \"fr.json\": {\"Save\": \"Enregistrer\"}}'   # one key, many files\n  bykit json config.json --set server.port=8080 --set debug=true"
    )]
    Json {
        file: PathBuf,
        query: Option<String>,
        #[arg(long)]
        keys: bool,
        /// `path=value` (repeatable), or a JSON object of root keys to add or replace
        #[arg(long, conflicts_with_all = ["delete", "missing_in", "query", "keys"])]
        set: Vec<String>,
        #[arg(long, conflicts_with_all = ["missing_in", "query", "keys"])]
        delete: Option<String>,
        #[arg(long, conflicts_with_all = ["query", "keys"])]
        missing_in: Option<PathBuf>,
        /// List leaf keys no file under these paths holds as a quoted literal (repeatable)
        #[arg(long, num_args = 1.., conflicts_with_all = ["set", "delete", "missing_in", "query", "keys", "has", "set_each"])]
        unused_in: Vec<PathBuf>,
        /// Report which files hold each key (repeatable); FILE may be a directory
        #[arg(long, conflicts_with_all = ["set", "delete", "missing_in", "query", "keys", "set_each"])]
        has: Vec<String>,
        /// Set root keys in many files at once: FILE is a directory and the value is
        /// `{"de.json": {"Key": "text"}, ...}` (`-` reads it from stdin); all or nothing
        #[arg(long, conflicts_with_all = ["set", "delete", "missing_in", "query", "keys", "has"])]
        set_each: Option<String>,
    },
    /// Read a live page: text, HTML, a script result or console output, after clicks
    #[command(
        after_help = "Examples:\n  bykit page http://127.0.0.1:5173/                     # title and visible text\n  bykit page http://127.0.0.1:5173/ --console           # console messages, exceptions, failed loads\n  bykit page URL --click '#settings' --wait-for '.panel' --text .panel\n  bykit page URL --eval 'document.querySelectorAll(\"li\").length'\n  bykit page URL --html 'main > header' --theme dark --size 800x900\n  bykit page --session dev URL                          # keep the browser and tab for later calls\n  bykit page --session dev --click '#next' --text main  # same tab, no reload\n  bykit page --session dev --close\n\nOrder: load, clicks (each waits for its element), --wait-for, --wait, then output. Uses the same browser as `shot` (override: BYKIT_BROWSER). A session closes after 15 idle minutes."
    )]
    Page {
        /// http(s) or file URL (optional with --session: stay on the current page)
        #[arg(required_unless_present = "session")]
        url: Option<String>,
        /// Keep one headless browser and tab running under NAME between calls
        #[arg(long, value_name = "NAME")]
        session: Option<String>,
        /// Close the session's browser and remove its state
        #[arg(long, requires = "session", conflicts_with_all = ["url", "text", "html", "eval", "console", "click", "fill", "press", "size", "theme", "wait", "wait_for", "timeout"])]
        close: bool,
        /// innerText of the first match, or of the whole body without a selector
        #[arg(long, num_args = 0..=1, default_missing_value = "")]
        text: Option<String>,
        /// outerHTML of the first element matching this selector
        #[arg(long)]
        html: Option<String>,
        /// JavaScript expression to evaluate (promises are awaited); prints the result
        #[arg(long)]
        eval: Option<String>,
        /// Collect console messages, uncaught exceptions and browser log entries
        #[arg(long)]
        console: bool,
        /// Click the first element matching this selector (repeatable, in order)
        #[arg(long)]
        click: Vec<String>,
        /// Fill the first matching field: CSS=TEXT
        #[arg(long)]
        fill: Vec<String>,
        /// Press a key on the focused element
        #[arg(long)]
        press: Vec<String>,
        /// Viewport WIDTHxHEIGHT
        #[arg(long, default_value = "1280x900")]
        size: String,
        /// prefers-color-scheme: light or dark
        #[arg(long)]
        theme: Option<String>,
        /// Extra milliseconds to wait before reading
        #[arg(long, default_value_t = 0)]
        wait: u64,
        /// Wait until a CSS selector matches (after the clicks)
        #[arg(long)]
        wait_for: Option<String>,
        /// Seconds before the browser is killed
        #[arg(long, default_value_t = 30)]
        timeout: u64,
    },
    /// Show the process listening on a TCP port; --kill stops it and its children
    #[command(
        after_help = "Examples:\n  bykit port 5173\n  bykit port 5173 --kill     # kill the listener's process tree, then confirm the port is free"
    )]
    Port {
        port: u16,
        #[arg(long)]
        kill: bool,
    },
    /// Serve a directory over HTTP on 127.0.0.1 (prints the URL first; runs until stopped)
    #[command(
        after_help = "Examples:\n  bykit serve temp/fixture                 # free port; URL on the first line\n  bykit serve dist --port 4173\n  bykit serve temp/fixture --for 60        # stop after 60 seconds\n\nGET and HEAD only, index.html for directories, no caching, nothing outside DIR."
    )]
    Serve {
        dir: PathBuf,
        /// Port to listen on; 0 picks a free one
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Stop after this many seconds
        #[arg(long = "for", value_name = "SECONDS")]
        seconds: Option<u64>,
    },
    /// Run a configured check (default: changed)
    Check {
        name: Option<String>,
        #[arg(long, default_value_t = 300)]
        timeout: u64,
    },
    /// Run a command, saving full output to a log
    Run {
        #[arg(long, default_value_t = 300)]
        timeout: u64,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Apply exact edits from stdin or --file: a raw patch, or a JSON plan
    #[command(after_help = EDIT_HELP)]
    Edit {
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Preview replacements; writes only with --apply
    #[command(
        after_help = "Examples:\n  bykit replace oldName newName src            # literal, dry run\n  bykit replace '\\boldName\\b' newName --regex --apply\n  bykit replace 'v(\\d+)' 'version $1' docs --regex --apply"
    )]
    Replace {
        pattern: String,
        replacement: String,
        paths: Vec<PathBuf>,
        #[arg(long)]
        regex: bool,
        #[arg(long)]
        apply: bool,
        #[arg(long, default_value_t = 2000)]
        max: usize,
    },
    /// Search regular expressions, respecting ignore files
    #[command(
        after_help = "Examples:\n  bykit find 'parseCommand|noteCard' host/engine.ts\n  bykit find useMemo src --glob '*.tsx' --glob '!*.test.*'\n  bykit find TODO --files          # matching files only\n  bykit find useMemo src --page 2  # next page; --all for everything"
    )]
    Find {
        #[arg(required_unless_present = "pattern_flag")]
        pattern: Option<String>,
        paths: Vec<PathBuf>,
        /// rg/grep habit: `-e PATTERN`; every positional is then a path.
        #[arg(short = 'e', long = "pattern", hide = true)]
        pattern_flag: Option<String>,
        /// rg habit: `--path DIR`, same as a positional path.
        #[arg(long = "path", hide = true)]
        path_flag: Vec<PathBuf>,
        #[arg(long)]
        glob: Vec<String>,
        #[arg(long = "type")]
        types: Vec<String>,
        #[arg(short = 'i', long)]
        ignore_case: bool,
        #[arg(long, conflicts_with = "literal")]
        regex: bool,
        #[arg(short = 'F', long)]
        literal: bool,
        #[arg(long, conflicts_with = "count")]
        files: bool,
        #[arg(long)]
        count: bool,
        /// Characters shown per matching line; long lines show a window around the match
        #[arg(long, default_value_t = search::LINE_CHARS)]
        chars: usize,
    },
    /// Query an SQLite database read-only (no query: tables with row counts)
    #[command(after_help = "Examples:
  bykit sql host.db                       # tables and views with row counts
  bykit sql host.db --schema sessions     # CREATE statement(s)
  bykit sql host.db 'select id, title from sessions order by rowid desc limit 5'")]
    Sql {
        /// SQLite database file (opened read-only)
        database: PathBuf,
        /// One read-only SQL statement; with --schema, a table name (optional)
        query: Option<String>,
        /// Print CREATE statements: all, or the table named as QUERY
        #[arg(long)]
        schema: bool,
    },
    /// Inspect, compare or crop a PNG screenshot, or capture a URL with an installed browser
    #[command(
        after_help = "Examples:\n  bykit shot before.png                              # size, main colors, blank check\n  bykit shot before.png --compare after.png --out diff.png\n  bykit shot page.png --crop 0,0,400,300 --out header.png\n  bykit shot http://127.0.0.1:1468/app.html --out app.png --size 1280x900,800x900 --theme light,dark --selector '#panel' --reduced-motion\n\nURL capture (http, https or file) uses Edge, Chrome or Chromium (override: BYKIT_BROWSER), headless with a temp profile. Several --size/--theme values write one file per combination: app-light-1280.png, app-light-800.png, app-dark-1280.png, ..."
    )]
    Shot {
        /// PNG file to inspect, or an http(s)/file URL to capture (needs --out)
        #[arg(required_unless_present = "session")]
        image: Option<PathBuf>,
        /// Capture the current page in a named browser session
        #[arg(long)]
        session: Option<String>,
        /// Capture: WIDTHxHEIGHT list, e.g. 1280x900,800x900 (a bare width keeps height 900)
        #[arg(long, default_value = "1280x900")]
        size: String,
        /// Capture: prefers-color-scheme list, light and/or dark (default: browser default)
        #[arg(long)]
        theme: Option<String>,
        /// Capture only the first element matching this CSS selector
        #[arg(long)]
        selector: Option<String>,
        /// Capture: extra milliseconds to wait after load
        #[arg(long, default_value_t = 0)]
        wait: u64,
        /// Capture: wait until a CSS selector matches
        #[arg(long)]
        wait_for: Option<String>,
        /// Capture the whole scrollable page
        #[arg(long)]
        full_page: bool,
        /// Capture with prefers-reduced-motion: reduce
        #[arg(long)]
        reduced_motion: bool,
        /// Capture: seconds before the browser is killed
        #[arg(long, default_value_t = 30)]
        timeout: u64,
        #[arg(long, conflicts_with = "crop")]
        compare: Option<PathBuf>,
        /// x,y,width,height in pixels (not x1,y1,x2,y2), e.g. 560,400,120,36
        #[arg(long)]
        crop: Option<String>,
        /// Where --crop writes, or where --compare writes the diff image
        #[arg(long)]
        out: Option<PathBuf>,
        /// Per-channel difference ignored by --compare (0-255)
        #[arg(long, default_value_t = 8)]
        tolerance: u8,
    },
    /// Read source, a line range, an outline or a declaration
    #[command(
        after_help = "Examples:\n  bykit read host/engine.ts --outline\n  bykit read host/engine.ts --symbol parseCommand\n  bykit read host/engine.ts --lines 200:270\n  bykit read host/engine.ts --page 3\n  bykit read dist/chunk.js --around 'tn=e=>' --chars 200   # minified or very long lines"
    )]
    Read {
        path: PathBuf,
        #[arg(long, conflicts_with_all = ["symbol", "outline"])]
        lines: Option<String>,
        #[arg(long, conflicts_with = "outline")]
        symbol: Option<String>,
        #[arg(long)]
        outline: bool,
        /// Show the text around each occurrence (for minified or very long lines)
        #[arg(long, conflicts_with_all = ["lines", "symbol", "outline"])]
        around: Option<String>,
        /// Characters shown on each side of an --around match
        #[arg(long, default_value_t = 300, requires = "around")]
        chars: usize,
    },
    /// Add starter configuration and instructions, idempotently
    Init,
    /// Internal: the idle watcher a `page --session` browser is started with
    #[command(name = "__session-watch", hide = true)]
    SessionWatch {
        name: String,
        pid: u32,
        started: u64,
    },
    /// Summarize local invocation statistics
    Stats {
        #[arg(long)]
        since: Option<String>,
    },
}
impl Command {
    fn name(&self) -> &'static str {
        match self {
            Self::Diff { .. } => "diff",
            Self::Json { .. } => "json",
            Self::Page { .. } => "page",
            Self::SessionWatch { .. } => "session-watch",
            Self::Port { .. } => "port",
            Self::Serve { .. } => "serve",
            Self::Check { .. } => "check",
            Self::Run { .. } => "run",
            Self::Edit { .. } => "edit",
            Self::Replace { .. } => "replace",
            Self::Find { .. } => "find",
            Self::Read { .. } => "read",
            Self::Init => "init",
            Self::Stats { .. } => "stats",
            Self::Sql { .. } => "sql",
            Self::Shot { .. } => "shot",
        }
    }
}

const SCAN_DEADLINE: Duration = Duration::from_secs(2);

// Tests shorten the find scan deadline through this variable; it is not a user setting.
fn scan_deadline() -> Duration {
    std::env::var("BYKIT_SCAN_DEADLINE_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(Duration::from_millis)
        .unwrap_or(SCAN_DEADLINE)
}

fn run(cli: &Cli, config: &config::Config, opts: &Opts) -> Result<Body> {
    let budget = opts.budget;
    if cli.page.is_some() && matches!(cli.command, Command::Run { .. } | Command::Check { .. }) {
        return Err(input(
            "run/check output is not paged; use --all for the full output",
        ));
    }
    match &cli.command {
        Command::Diff {
            paths,
            file,
            staged,
        } => diff::run(paths, file.as_deref(), *staged).map(|text| {
            let changed = text.lines().count().saturating_sub(1);
            let mut body = Body::text(text);
            if file.is_none() {
                body.summary = Some(format!("{changed} changed files"));
            }
            body
        }),
        Command::Json {
            file,
            query,
            keys,
            set,
            delete,
            missing_in,
            has,
            ..
        } if !has.is_empty() => data::has(file, has).map(Body::text),
        Command::Json {
            file, unused_in, ..
        } if !unused_in.is_empty() => data::unused(file, unused_in).map(Body::text),
        Command::Json {
            file,
            set_each: Some(plan),
            ..
        } => data::set_each(file, plan).map(Body::text),
        Command::Json {
            file,
            query,
            keys,
            set,
            delete,
            missing_in,
            ..
        } => data::run(
            file,
            query.as_deref(),
            *keys,
            set,
            delete.as_deref(),
            missing_in.as_deref(),
        )
        .map(Body::text),
        Command::Page {
            url,
            session,
            close,
            text,
            html,
            eval,
            console,
            click: _,
            fill: _,
            press: _,
            size,
            theme,
            wait,
            wait_for,
            timeout,
        } => {
            if let Some(name) = session {
                session::check_name(name)?;
            }
            if *timeout == 0 {
                return Err(input("--timeout must be positive seconds"));
            }
            if let (Some(name), true) = (session, close) {
                return session::close(name, Duration::from_secs(*timeout)).map(Body::text);
            }
            if url.as_deref().is_some_and(|url| !capture::is_url(url)) {
                return Err(input("page needs an http(s) or file URL"));
            }
            let sizes = capture::parse_sizes(size)?;
            let [size] = sizes.as_slice() else {
                return Err(input("page takes one --size"));
            };
            let themes = theme
                .as_deref()
                .map(capture::parse_themes)
                .transpose()?
                .unwrap_or_default();
            if themes.len() > 1 {
                return Err(input("page takes one --theme"));
            }
            let options = page::Options {
                url: url.as_deref(),
                size: *size,
                theme: themes.first().copied(),
                text: text.as_deref().map(|s| Some(s).filter(|s| !s.is_empty())),
                html: html.as_deref(),
                eval: eval.as_deref(),
                console: *console,
                actions: &page::actions_from_args(std::env::args().skip(1))?,
                wait_ms: *wait,
                wait_for: wait_for.as_deref(),
                timeout: Duration::from_secs(*timeout),
            };
            match session {
                Some(name) => session::run(name, &options),
                None => page::run(&options),
            }
            .map(Body::text)
        }
        Command::SessionWatch { .. } => Ok(Body::text("")),
        Command::Port { port, kill } => port::run(*port, *kill).map(Body::text),
        Command::Serve { dir, port, seconds } => serve::run(dir, *port, *seconds).map(Body::text),
        Command::Check { name, timeout } => {
            let name = name.as_deref().unwrap_or("changed");
            let command = config
                .checks
                .get(name)
                .ok_or_else(|| input(format!("unknown check: {name}")))?;
            process::run(command, *timeout, budget, cli.all).map(Body::text)
        }
        Command::Run { command, timeout } => {
            process::run(command, *timeout, budget, cli.all).map(Body::text)
        }
        Command::Edit { file } => {
            let plan = if let Some(path) = file {
                std::fs::read_to_string(path)?
            } else {
                let mut plan = String::new();
                std::io::stdin().read_to_string(&mut plan)?;
                plan
            };
            files::edit(&plan, config).map(Body::text)
        }
        Command::Replace {
            pattern,
            replacement,
            paths,
            regex,
            apply,
            max,
        } => search::replace(pattern, replacement, paths, *regex, *apply, *max),
        Command::Find {
            pattern,
            paths,
            pattern_flag,
            path_flag,
            glob,
            types,
            ignore_case,
            literal,
            files,
            count,
            chars,
            ..
        } => {
            let (pattern, mut paths) = match pattern_flag {
                Some(flag) => {
                    let mut all: Vec<PathBuf> = pattern.iter().map(PathBuf::from).collect();
                    all.extend(paths.iter().cloned());
                    (flag.as_str(), all)
                }
                None => (pattern.as_deref().unwrap_or_default(), paths.clone()),
            };
            paths.extend(path_flag.iter().cloned());
            search::find(
                pattern,
                &paths,
                glob,
                types,
                *ignore_case,
                *literal,
                *files,
                *count,
                *chars,
                (!cli.all).then(scan_deadline),
            )
        }
        Command::Read {
            path,
            around: Some(needle),
            chars,
            ..
        } => read::around(path, needle, *chars).map(Body::text),
        Command::Read {
            path,
            lines,
            symbol,
            outline,
            ..
        } => read::read(path, lines.as_deref(), symbol.as_deref(), *outline, opts),
        Command::Init => config::init().map(Body::text),
        Command::Sql {
            database,
            query,
            schema,
        } => sql::run(database, query.as_deref(), *schema).map(Body::text),
        Command::Shot {
            image,
            session,
            size,
            theme,
            selector,
            wait,
            wait_for,
            full_page,
            reduced_motion,
            timeout,
            compare,
            crop,
            out,
            tolerance,
        } if session.is_some()
            || image
                .as_ref()
                .is_some_and(|image| capture::is_url(&image.to_string_lossy())) =>
        {
            if compare.is_some() || crop.is_some() {
                return Err(input("--compare and --crop work on PNG files, not URLs"));
            }
            let out = out
                .as_deref()
                .ok_or_else(|| input("capturing a URL needs --out <file.png>"))?;
            if *timeout == 0 {
                return Err(input("--timeout must be positive seconds"));
            }
            if let Some(name) = session {
                session::check_name(name)?;
            }
            let url = image.as_ref().map(|image| image.to_string_lossy());
            if url.as_deref().is_some_and(|url| !capture::is_url(url)) {
                return Err(input("shot needs an http(s) or file URL with --session"));
            }
            let options = capture::Options {
                url: url.as_deref(),
                out,
                sizes: capture::parse_sizes(size)?,
                themes: theme
                    .as_deref()
                    .map(capture::parse_themes)
                    .transpose()?
                    .unwrap_or_default(),
                selector: selector.as_deref(),
                wait_ms: *wait,
                wait_for: wait_for.as_deref(),
                full_page: *full_page,
                reduced_motion: *reduced_motion,
                timeout: Duration::from_secs(*timeout),
            };
            match session {
                Some(name) => session::with_tab(name, options.url, options.timeout, |tab, new| {
                    let result = capture::capture(tab, &options, true)?;
                    Ok(format!(
                        "{result}\nsession {name}{}",
                        if new { " (new)" } else { "" }
                    ))
                }),
                None => capture::run(&options),
            }
            .map(Body::text)
        }
        Command::Shot {
            image,
            compare,
            crop,
            out,
            tolerance,
            ..
        } => shot::run(
            image
                .as_deref()
                .ok_or_else(|| input("shot needs an image"))?,
            compare.as_deref(),
            crop.as_deref(),
            out.as_deref(),
            *tolerance,
        )
        .map(Body::text),
        Command::Stats { since } => stats::summary(since.as_deref(), cli.json).map(Body::text),
    }
}

fn main() {
    let start = Instant::now();
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            let code = if error.use_stderr() { 2 } else { 0 };
            let args: Vec<String> = std::env::args().collect();
            let json = args.iter().any(|arg| arg == "--json");
            let config = config::load().unwrap_or(config::Config {
                budget: 4000,
                stats_enabled: true,
                ..Default::default()
            });
            let budget = args
                .iter()
                .position(|arg| arg == "--budget")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse().ok())
                .or_else(|| {
                    args.iter()
                        .find_map(|arg| arg.strip_prefix("--budget=").and_then(|s| s.parse().ok()))
                })
                .unwrap_or(config.budget);
            let rendered = paging::render_plain(&error.to_string(), budget, json);
            output::print(&rendered.text, code);
            std::process::exit(code);
        }
    };
    // The detached watcher prints nothing, reads no config and logs no stats.
    if let Command::SessionWatch { name, pid, started } = &cli.command {
        session::watch(name, *pid, *started);
        std::process::exit(0);
    }
    let loaded = config::load();
    let (budget, enabled) = loaded
        .as_ref()
        .map(|c| (cli.budget.unwrap_or(c.budget), c.stats_enabled))
        .unwrap_or((cli.budget.unwrap_or(4000), true));
    let opts = Opts {
        budget,
        json: cli.json,
        page: cli.page,
        all: cli.all,
    };
    let result = loaded.and_then(|c| {
        let mut body = match run(&cli, &c, &opts) {
            Ok(body) if body.text.is_empty() => match &cli.command {
                Command::Find { .. } => Body::text("no matches"),
                Command::Json {
                    missing_in: Some(_),
                    ..
                } => Body::text("0 missing"),
                Command::Json { keys: true, .. } => Body::text("0 keys"),
                Command::Diff { .. } => Body::text("no changes"),
                Command::Edit { .. } => Body::text("0 files"),
                Command::Read { outline: true, .. } => Body::text("0 declarations"),
                Command::Read { .. } => Body::text("0 lines"),
                _ => body,
            },
            Ok(body) => body,
            Err(mut error) => {
                if !c.warning.is_empty() {
                    error.message = format!("{}\n{}", c.warning, error.message);
                }
                return Err(error);
            }
        };
        if !c.warning.is_empty() {
            body.text = format!("{}\n{}", c.warning, body.text);
        }
        Ok(body)
    });
    let command_output = matches!(cli.command, Command::Run { .. } | Command::Check { .. });
    let mut reason = None;
    let (body, code, failed) = match result {
        Ok(body) => {
            let code = i32::from(
                matches!(cli.command, Command::Find { .. })
                    && body.text.lines().last() == Some("no matches"),
            );
            (body, code, false)
        }
        Err(e) => {
            reason = stats::reason(cli.command.name(), &e.message);
            (
                Body::text(if command_output {
                    e.message
                } else {
                    format!("error: {}", e.message)
                }),
                e.code,
                true,
            )
        }
    };
    let everything = if cli.all { usize::MAX } else { budget };
    let rendered = if command_output {
        let text = if cli.all && !cli.json {
            format!(
                "{}\n{}",
                paging::approx_chars(body.text.chars().count()),
                body.text
            )
        } else {
            body.text
        };
        output::render_command(&text, everything, cli.json)
    } else if failed {
        paging::render_plain(&body.text, everything, cli.json)
    } else {
        match paging::render(&body, &opts) {
            Ok(rendered) => rendered,
            Err(message) => {
                output::print(&format!("error: {message}"), 2);
                stats::log(
                    cli.command.name(),
                    2,
                    message.chars().count() + 8,
                    0,
                    start.elapsed(),
                    enabled,
                    page_log(&cli),
                    None,
                );
                std::process::exit(2);
            }
        }
    };
    output::print(&rendered.text, code);
    stats::log(
        cli.command.name(),
        code,
        rendered.chars,
        rendered.saved,
        start.elapsed(),
        enabled,
        page_log(&cli),
        reason,
    );
    std::process::exit(code);
}

// Which page an agent asked for; null for commands whose output never pages.
fn page_log(cli: &Cli) -> Option<serde_json::Value> {
    match cli.command {
        Command::Run { .. } | Command::Check { .. } | Command::Serve { .. } => None,
        _ if cli.all => Some("all".into()),
        _ => Some(cli.page.unwrap_or(1).into()),
    }
}
