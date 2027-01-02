#![recursion_limit = "256"] // Flat bykit_batch schema expands through serde_json::json!.

mod ask;
mod batch;
mod cache;
mod capture;
mod checks;
mod compact;
mod config;
mod context;
#[cfg(feature = "daemon")]
mod daemon;
mod dashboard;
mod data;
mod data_json;
mod data_toml;
mod data_yaml;
mod deps;
mod diagnose;
mod diff;
mod edit_report;
mod enclosing;
mod env_check;
mod files;
mod governance;
mod help;
mod history;
mod hook;
mod http;
mod impact;
mod inspect;
mod jobs;
mod log_query;
mod map;
mod mcp;
mod mv;
mod names;
mod output;
mod page;
mod paging;
mod patch;
mod port;
mod prints;
mod process;
mod read;
mod refs;
mod runners;
mod search;
mod serve;
mod session;
mod setup;
mod sha256;
mod shot;
mod signals;
mod sql;
mod stats;
mod steps;
mod update;
mod wait;

use clap::{Args, CommandFactory, Parser, Subcommand};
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
    /// A stats category fixed by the code that failed; `None` lets `stats::reason` match
    /// the message text.
    reason: Option<&'static str>,
    /// The browser operation in progress. Recorded only for timeouts.
    phase: Option<&'static str>,
}
impl Error {
    fn in_phase(mut self, phase: &'static str) -> Self {
        self.phase.get_or_insert(phase);
        self
    }

    fn with_reason(mut self, reason: &'static str) -> Self {
        self.reason = Some(reason);
        self
    }

    fn timeout_phase(&self) -> Option<&'static str> {
        match self.reason {
            Some("timeout") => self.phase,
            None if self.message.starts_with("timed out after ") => self.phase,
            _ => None,
        }
    }
}
fn input(message: impl Into<String>) -> Error {
    Error {
        message: message.into(),
        code: 2,
        reason: None,
        phase: None,
    }
}
fn failed(message: impl Into<String>) -> Error {
    Error {
        message: message.into(),
        code: 1,
        reason: None,
        phase: None,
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

macro_rules! guide_text {
    () => {
        "\
Which command:
  bykit map (--depth 2)                          repo overview
  bykit context 'task' [PATH...]                 compact ranked code context
  bykit find 'a|b' src -g '*.ts' --max N         search (-F, -C 3, --files, --count)
  bykit symbol NAME src (--body)                 find declaration
  bykit inspect NAME src                         body, imports, callers and impact
  bykit refs NAME src / bykit deps FILE          symbol uses / imports
  bykit read FILE --outline | --symbol NAME      or --lines 40:90, a.ts:40-90 b.ts:10-30
  bykit edit <<'EOF' | bykit replace A B --apply exact patch or literal/regex replace
  bykit run -- CMD | bykit check lint test       errors first + saved log (real exit code)
  bykit log FILE (--match REGEX)                 diagnostics in saved log
  bykit diff (--file PATH) | bykit history FILE  git diff / compact history & --blame
  bykit json FILE a.b (--keys, --set, --delete)  JSON, YAML, TOML, locale keys
  bykit sql app.db 'select ...'                  read-only SQLite/CSV/JSONL
  bykit page URL --console | bykit shot URL      live browser & screenshots
  bykit http :5173/api | serve | wait | port     local HTTP & server helpers
  bykit mv OLD NEW --refs | bykit env .env       move file / check .env keys
  bykit batch --file plan.json | bykit mcp       batch reads / MCP stdio server

Output is short and paged (do not pipe to head/tail/grep; use --page N). Examples: bykit COMMAND --help"
    };
}

const fn command_guide() -> &'static str {
    #[cfg(feature = "daemon")]
    {
        concat!(
            guide_text!(),
            "\n\nPersistent read-only requests: bykit daemon --stdio (see bykit daemon --help)"
        )
    }
    #[cfg(not(feature = "daemon"))]
    guide_text!()
}

const EDIT_HELP: &str = r#"Apply edits from stdin or --file: a raw patch (no escaping) or, if the input starts with `{`, a JSON plan.

  bykit edit <<'EOF'
  *** src/a.ts
   context line
  -removed line
  +added line
  EOF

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
  @@ end                   (needed before the next `*** ` line)
  *** append src/a.ts      (text added at the end of the file)
  *** create src/new.ts    (new file; content verbatim until the next `*** ` line)
  *** delete src/old.ts    (remove an existing file; no body lines)
A hunk's old text (context + `-`) must occur exactly once: add context to make it unique.
Copy whole lines, also the last one: a `-` line that is cut off does not match. An empty line in a hunk is a blank context line. Fragment text has no trailing
newline (add an empty line before the marker for one); only exact marker lines count inside.
Consecutive fragments need only one closing `@@ end`: an `@@ old` after `@@ new` starts the next.

Framed patch: `*** Begin Patch`, then `*** Add File: PATH` with '+'-prefixed
content, `*** Update File: PATH` with exact hunks, or `*** Delete File: PATH`,
then `*** End Patch`. Moves and `*** End of File` are unsupported.

JSON plan:
  {"edits": [
    {"path": "src/a.ts", "old": "exact text", "new": "replacement", "all": false},
    {"path": "src/a.ts", "from": "fn start(", "to": "\n}\n", "new": "whole block"},
    {"path": "src/a.ts", "lines": "67:104", "new": "text"},
    {"path": "src/b.ts", "changes": [{"old": "a", "new": "b"}, {"old": "c", "new": "d"}]},
    {"path": "src/a.ts", "append": "text"},
    {"path": "src/new.ts", "create": "content"},
    {"path": "src/old.ts", "delete": true}
  ]}
`old` must match once (unless "all"); `from`/`to` replace from the start of `from` to the
end of `to`; `lines` are 1-based as in `bykit read --lines`. "\n" in code is "\\n" in JSON.
Optional "tag" on a lines edit checks the range against the original file using
the value from `bykit read --lines A:B --tag`.

Nothing is written unless every edit applies; all failures are listed at once ("edit N")
with the closest line. Line endings, BOM and encoding are kept.
  bash:        bykit edit <<'EOF'        PowerShell:  @'...'@ | bykit edit
  any shell:   bykit edit --file plan.json"#;

#[derive(Parser)]
#[command(
    version,
    about = "Compact, safe file work for coding agents",
    after_help = command_guide()
)]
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
    /// Print the result as JSON
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

impl Cli {
    /// The parsed command line. `hook install --all` means every agent, but Clap keeps one
    /// value for each argument name, so that flag arrives here as the global `--all` too.
    /// For `hook` it is only the agent choice: no size line, and nothing logged as `all`.
    fn read<I, T>(args: I) -> std::result::Result<Self, clap::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        let args: Vec<std::ffi::OsString> = args.into_iter().map(Into::into).collect();
        let mut cli = match Self::try_parse_from(&args) {
            Ok(cli) => cli,
            Err(error) => dashed_pattern(&args)
                .or_else(|| counted_query(&args))
                .and_then(|args| Self::try_parse_from(args).ok())
                .ok_or(error)?,
        };
        if let Command::Setup(ref mut args) = cli.command {
            if cli.all {
                args.all = true;
                cli.all = false;
            }
        } else if matches!(cli.command, Command::Hook { .. }) {
            cli.all = false;
        } else if let Command::Page(ref mut page) = cli.command {
            page.argv = args
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
        }
        Ok(cli)
    }
}

/// `find '--a|b'`: an argument that starts with `--` and holds a character that no flag has
/// is the pattern. Only tried when the call does not parse as it is.
fn dashed_pattern(args: &[std::ffi::OsString]) -> Option<Vec<std::ffi::OsString>> {
    let find = args.iter().position(|arg| arg == "find")?;
    let end = args
        .iter()
        .position(|arg| arg == "--")
        .unwrap_or(args.len());
    let at = (find + 1..end).find(|&at| {
        let Some(flag) = args[at].to_str().and_then(|arg| arg.strip_prefix("--")) else {
            return false;
        };
        let name = flag.split_once('=').map_or(flag, |(name, _)| name);
        let flag_like = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        !name.chars().all(flag_like) && args[at - 1] != "-e" && args[at - 1] != "--pattern"
    })?;
    let mut args = args.to_vec();
    args.insert(at, "-e".into());
    Some(args)
}

/// `sql DB 1 'SELECT …'`: guidance of 0.4.35 and earlier said `or 1 SQL` for one statement, and
/// agents typed the number. Only tried when the call does not parse as it is.
fn counted_query(args: &[std::ffi::OsString]) -> Option<Vec<std::ffi::OsString>> {
    let sql = args.iter().position(|arg| arg == "sql")?;
    let at = (sql + 2..args.len().checked_sub(1)?).find(|&at| args[at] == "1")?;
    // A number after a flag, such as `--timeout 1`, belongs to it.
    let after_flag = args[at - 1].to_string_lossy().starts_with("--");
    let after = args[at + 1..].iter();
    let statement = after
        .map(|arg| arg.to_string_lossy())
        .any(|arg| arg.trim().contains(char::is_whitespace));
    (!after_flag && statement).then(|| {
        let mut args = args.to_vec();
        args.remove(at);
        args
    })
}

/// For a `find` pattern that is no regular expression: it was searched as text.
fn literal_note(command: &Command) -> Option<String> {
    const NOTE: &str = "note: not a regular expression, searched literally";
    let Command::Find(args) = command else {
        return None;
    };
    if args.literal {
        return None;
    }
    // `find --files DIR` takes a folder, not a pattern.
    let folder = args.files && !args.count && args.paths.is_empty() && args.path_flag.is_empty();
    let patterns: Vec<&String> = if args.pattern_flag.is_empty() {
        let pattern = args.pattern.iter();
        pattern
            .filter(|pattern| !(folder && std::path::Path::new(pattern).is_dir()))
            .collect()
    } else {
        args.pattern_flag.iter().collect()
    };
    let broken: Vec<&str> = patterns
        .iter()
        .filter(|pattern| search::not_a_regex(pattern) || search::broken_choice(pattern).is_some())
        .map(|pattern| pattern.as_str())
        .collect();
    match broken.as_slice() {
        [] => None,
        _ if patterns.len() == 1 => Some(NOTE.into()),
        // Several: say which.
        _ => Some(format!("{NOTE}: {}", broken.join("  "))),
    }
}

#[derive(Subcommand)]
// Builds only the arguments of the chosen subcommand: building all of them was about half
// a millisecond of every call. Names and descriptions stay eager, for the top-level help.
#[command(defer = true)]
#[allow(clippy::large_enum_variant)] // there is only one, parsed once per call
enum Command {
    /// Run a JSON or JSONL plan of read-only queries in order
    Batch {
        /// Read the plan from this file instead of stdin
        #[arg(long, value_name = "PLAN.json")]
        file: Option<PathBuf>,
    },
    /// Serve read-only tools over MCP stdio (full results unless a budget is set)
    Mcp {
        /// Expose only bykit_batch, with all seven read-only request types
        #[arg(long)]
        batch_only: bool,
        /// Also expose bykit_page: isolated headless browser sessions (http(s) only)
        #[arg(long, conflicts_with = "batch_only")]
        browser: bool,
        /// Working directory for the MCP server (default: current directory)
        #[arg(long, value_name = "PATH")]
        cwd: Option<PathBuf>,
        /// Opt-in absolute path to a trusted JSON refresh manifest for authenticated binary updates
        #[arg(long, value_name = "PATH")]
        refresh_manifest: Option<PathBuf>,
    },
    /// Check the installation and active governance policy
    Doctor,
    /// Update a standalone bykit to the latest release and refresh its global guides
    Update(update::Args),
    /// Print the machine-readable capability manifest
    Capabilities,
    /// Summarize Git changes or show one unified diff
    Diff(DiffArgs),
    /// Query or edit structured data
    #[command(
        after_help = "Examples:\n  bykit json package.json scripts\n  bykit json en.json --missing-in de.json\n  bykit json src/locales --has \"Save\" --has \"Copy link\"   # which locale files hold each key\n  bykit json en.json --delete 'Copy link' --delete 'A whole sentence.'   # a root key as it is\n  bykit json de.json --set '{\"Copy\": \"Kopieren\", \"Save\": \"Speichern\"}'
  bykit json src/locales --set-each '{\"de.json\": {\"Save\": \"Speichern\"}, \"fr.json\": {\"Save\": \"Enregistrer\"}}'   # one key, many files\n  bykit json config.json --set server.port=8080 --set debug=true
  bykit json de.json --expect Save=Sichern --set Save=Speichern   # only if Save is still Sichern
  bykit json src/locales --set-each '{\"de.json\": {\"Save\": \"Speichern\"}}' --expect-each '{\"de.json\": {\"Save\": \"Sichern\"}}'"
    )]
    Json(JsonArgs),
    /// Inspect a live page (text, HTML, console, a11y, network)
    #[command(
        after_help = "Examples:\n  bykit page http://127.0.0.1:5173/                     # title and visible text\n  bykit page http://127.0.0.1:5173/ --console           # console messages, exceptions, failed loads\n  bykit page URL --click '#settings' --wait-for '.panel' --text .panel\n  bykit page URL --eval 'document.querySelectorAll(\"li\").length'\n  bykit page URL --html 'main > header' --theme dark --size 800x900\n  bykit page --session dev URL                          # keep the browser and tab for later calls\n  bykit page --session dev --click '#next' --text main  # same tab, no reload\n  bykit page --session dev --tab admin URL              # a second, named tab\n  bykit page --session dev --tabs                       # list the tabs (no URL)\n  bykit page --session dev --close-tab admin\n  bykit page --session dev --close\n  bykit page URL --drag '#card' '#done' --text '#done'\n  bykit page URL --hover '#menu' --real-click '#save'    # real mouse input\n  bykit page URL --select '#lang=de' --dialog accept    # accept confirm() and other dialogs\n  bykit page URL --a11y                                 # accessibility tree of the page\n  bykit page URL --click-role 'button=Save'             # role and name as --a11y prints them\n  bykit page URL --a11y='#menu' --network               # `=` is required: --a11y CSS reads CSS as the URL\n\nOrder: load, actions in command-line order (each waits for its element), --wait-for, --wait, then output. Uses the same browser as `shot` (override: BYKIT_BROWSER). A session closes after 15 idle minutes."
    )]
    Page(Box<PageArgs>), // Keep Page's many flags out of the shared clap value.
    /// Show or --kill the process listening on a TCP port
    #[command(
        after_help = "Examples:\n  bykit port 5173\n  bykit port 5173 --kill     # kill the listener's process tree, then confirm the port is free"
    )]
    Port {
        port: u16,
        /// Stop the process and its children
        #[arg(long)]
        kill: bool,
    },
    /// Serve a directory over HTTP on 127.0.0.1
    #[command(
        after_help = "Examples:\n  bykit serve temp/fixture                 # free port; URL on the first line\n  bykit serve dist --port 4173\n  bykit serve temp/fixture --for 60        # stop after 60 seconds\n  bykit serve dist --spa                   # single-page app: unknown routes get index.html\n\nGET and HEAD only, index.html for directories, no caching, nothing outside DIR."
    )]
    Serve {
        dir: PathBuf,
        /// Port to listen on; 0 picks a free one
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Stop after this many seconds
        #[arg(long = "for", value_name = "SECONDS")]
        seconds: Option<u64>,
        /// Single-page app: missing pages (no extension, Accept: text/html) get DIR/index.html
        #[arg(long)]
        spa: bool,
    },
    /// Wait until ports, URLs, files or PIDs are ready
    #[command(
        after_help = "Examples:\n  bykit wait 5173                                  # TCP port on 127.0.0.1 or [::1], tried at once\n  bykit wait http://127.0.0.1:5173/ --timeout 60   # an HTTP GET answers below 500\n  bykit wait :8080 dist/index.html                 # every target must be ready\n  bykit wait server.log --match \"Listening on\"     # a line of the file matches the regex\n  bykit wait pid:12345 --timeout 600               # the process has ended\n\nTargets: PORT or :PORT (TCP connect), http://URL (GET; any status below 500 is ready), https://URL (TCP connect to host:port only, no TLS or status check), pid:N (process N has ended or was not running), anything else is a path that must exist (with --match: and hold a line matching REGEX). Prints one `ready:` line per target (exit 0); on timeout lists each target still not ready with its last error (exit 1)."
    )]
    Wait {
        /// PORT, :PORT, http(s)://URL, pid:N or a file path
        targets: Vec<String>,
        /// Wait until this log file exists and contains --contains TEXT
        #[arg(long, value_name = "FILE", requires = "contains")]
        log: Option<PathBuf>,
        /// Exact text that --log FILE must contain
        #[arg(long, value_name = "TEXT", requires = "log")]
        contains: Option<String>,
        /// File targets are ready once they hold a line matching REGEX (shown when ready)
        #[arg(long = "match", value_name = "REGEX")]
        pattern: Option<String>,
        /// Show the last 1 to 100 log lines on a match or timeout
        #[arg(long, value_name = "N", requires = "pattern")]
        tail: Option<usize>,
        /// Seconds before giving up
        #[arg(long, default_value_t = 30.0, allow_negative_numbers = true)]
        timeout: f64,
    },
    /// Send a local HTTP request (loopback only, secrets redacted)
    #[command(after_help = "Examples:
  bykit http http://127.0.0.1:5173/api/health
  bykit http :5173/api/items                        # http://127.0.0.1:5173/api/items
  bykit http POST :5173/api/items --json-body '{\"name\":\"a\"}'
  bykit http DELETE :5173/api/items/1 -H \"Authorization: Bearer $TOKEN\"
  bykit http :5173/ --all-headers --timeout 3

Only http:// to 127.0.0.1, localhost or [::1] (any other host exits 2), so no secret leaves this machine. Authorization, Cookie, Set-Cookie and token-like headers, URL credentials, and secret-looking JSON keys are redacted in the output. METHOD defaults to GET, or POST with a body. Exit 0 for any complete answer, whatever its status; 1 if nothing usable came back.")]
    Http(HttpArgs),
    /// Run configured checks (default: changed), several one after another
    #[command(
        after_help = "Examples:\n  bykit check                          # the check `changed`\n  bykit check lint test                # in this order; stops at the first failure\n  bykit check lint test --keep-going   # runs all, one result and log each\n  bykit check --changed                # checks whose paths match git changes\n  bykit check --affected               # also covers dependents and related tests\n\nSeveral names: unknown or repeated names exit 2 before any check starts. The exit code is that of the first failed check. --timeout and --grace apply to each check.\n\n--changed: a check may be {\"command\": [...], \"paths\": [\"src/**\", \"tests/**\"]}; paths are globs relative to bykit.json. Changed files are staged, unstaged and untracked (not ignored) files from git. Without names, all configured checks are considered; checks whose paths match no changed file are reported as skipped.\n\n--affected: extends --changed by expanding changed files through conservative transitive reverse dependencies and related tests. Checks without `paths` run when files changed, and deleted/manifest/unsupported/incomplete paths fall back safely to running all candidate checks."
    )]
    Check {
        /// Names from `checks` in bykit.json
        #[arg(value_name = "NAME")]
        names: Vec<String>,
        /// Seconds before a check is stopped
        #[arg(long, default_value_t = 300)]
        timeout: u64,
        /// Unix only. Seconds to wait between SIGTERM and SIGKILL (1–60).
        #[arg(long, value_name = "SECONDS")]
        grace: Option<u64>,
        /// With several names: do not stop at the first failed check
        #[arg(long)]
        keep_going: bool,
        /// Run only the checks whose `paths` match a file changed in git (all named or
        /// configured checks when none sets `paths`)
        #[arg(long, conflicts_with = "affected")]
        changed: bool,
        /// Run checks whose `paths` match changed files or their conservative transitive
        /// dependents and related tests (falls back safely when impact is uncertain)
        #[arg(long, conflicts_with = "changed")]
        affected: bool,
    },
    /// Run a command, saving full output to a log
    #[command(
        after_help = "Examples:\n  bykit run -- npm test\n  bykit run --timeout 900 -- cargo test\n  bykit run -- bash -c 'npm run lint && npm test'   # shell syntax needs a shell\n\nShows the errors, the exit code of the command and a log: path. Use bykit log on that saved log to locate diagnostics, or bykit read --lines for context. Use --all when you need the whole output. A pipe such as | head, | tail or | grep can hide the exit code; use --grep REGEX, --head N or --tail N instead: they keep the exit code and the full log.\n  bykit run --grep 'error|warning' -- cargo build   # matching lines, numbered as in the log\n  bykit run --head 20 -- npm test                   # the first 20 lines\n  bykit run --tail 20 -- npm test                   # the last 20 lines\n  bykit run --grep FAIL --tail 5 -- npm test        # the last 5 matching lines"
    )]
    Run(Box<jobs::RunArgs>),
    /// Apply exact edits from stdin or --file: a raw patch, or a JSON plan
    #[command(after_help = EDIT_HELP)]
    Edit {
        /// Read the patch or plan from this file (default: stdin)
        #[arg(long)]
        file: Option<PathBuf>,
        /// After the write, print every changed place with 3 lines around it (as bykit read
        /// prints them); small edits show 1 line around by default
        #[arg(long, conflicts_with = "no_show")]
        show: bool,
        /// Print only where each file changed, also for a small edit
        #[arg(long)]
        no_show: bool,
        /// Check every edit and print what would change, but write nothing
        #[arg(long, visible_alias = "dry-run")]
        check: bool,
        /// `bykit replace` habit: edits are always written.
        #[arg(long, hide = true, conflicts_with = "check")]
        apply: bool,
    },
    /// Move or rename a file or directory
    #[command(
        after_help = "Examples:\n  bykit mv src/old.ts src/new.ts\n  bykit mv src/old.ts src/new.ts --refs   # also list files that still mention src/old.ts"
    )]
    Mv {
        src: PathBuf,
        dst: PathBuf,
        /// List the files that still mention the old path
        #[arg(long)]
        refs: bool,
    },
    /// Ask the decision command set as ask.command in the user config
    #[command(
        after_help = "Examples:\n  bykit ask --file request.json\n  bykit ask --timeout 30 < request.json                  # bash\n  Get-Content -Raw request.json | bykit ask --timeout 30   # PowerShell\n\nThe command comes only from the user config (%APPDATA%/bykit/bykit.json or ~/.config/bykit/bykit.json), e.g. {\"ask\": {\"command\": [\"node\", \"C:/tools/ask.mjs\"]}}; a project bykit.json cannot set it. Output is not paged."
    )]
    Ask {
        /// Request file (default: stdin)
        #[arg(long, value_name = "REQ.json")]
        file: Option<PathBuf>,
        /// Seconds before the command is stopped
        #[arg(long, value_name = "SECONDS", default_value_t = 120)]
        timeout: u64,
    },
    /// Preview replacements; writes only with --apply
    #[command(
        after_help = "Examples:\n  bykit replace oldName newName src            # literal, dry run\n  bykit replace '\\boldName\\b' newName --regex --apply\n  bykit replace 'v(\\d+)' 'version $1' docs --regex --apply\n  bykit replace '- old item' '- new item' README.md --apply\n  bykit replace --apply -- --old-flag --new-flag docs   # text that looks like an option"
    )]
    Replace {
        /// Text to find, or a regular expression with --regex
        #[arg(allow_hyphen_values = true)]
        pattern: String,
        /// New text; with --regex, $1 is the first group
        #[arg(allow_hyphen_values = true)]
        replacement: String,
        /// Files, directories or globs (default: everything here)
        paths: Vec<PathBuf>,
        /// Read PATTERN as a regular expression
        #[arg(long)]
        regex: bool,
        /// Write changes. Show totals only above three files unless --all is set
        #[arg(long)]
        apply: bool,
        /// Benchmark fixtures only. Overwrite files without staging, sync or rollback
        #[cfg(bykit_bench)]
        #[arg(long, requires = "apply")]
        bench_in_place: bool,
        /// Report only totals after writing. Errors and warnings are still shown
        #[arg(long, requires = "apply", conflicts_with = "all")]
        quiet: bool,
        /// Write nothing if there are more matches than this
        #[arg(long, default_value_t = 2000)]
        max: usize,
        /// Write nothing unless there are exactly N matches in all (also checked without --apply)
        #[arg(long, value_name = "N")]
        expect: Option<usize>,
        /// Skip matches inside string literals and comments for recognised source languages
        #[arg(long)]
        code_only: bool,
    },
    /// Search regular expressions, respecting ignore files
    #[command(
        visible_alias = "rg",
        after_help = "Examples:\n  bykit find 'parseCommand|noteCard' host/engine.ts\n  bykit find useMemo src --glob '*.tsx' --glob '!*.test.*'\n  bykit find TODO --files          # matching files only\n  bykit find useMemo src --page 2  # next page; --all for everything\n  bykit find useMemo src -C 3      # with 3 lines before and after each match (-B 3: before, -A 3: after)\n  bykit find -e '- item' docs      # a pattern that starts with -\n  bykit find TODO src --max 20     # only the first 20 matches, no | head\n\nResults are short and paged: use a path, --glob '!*.test.*' or --files instead of a pipe."
    )]
    Find(FindArgs),
    /// Find exact source declarations across a project
    Symbol {
        /// Declaration name, or Owner.name
        name: String,
        /// Files or directories to search (defaults to current directory)
        paths: Vec<PathBuf>,
        /// Show the body if exactly one declaration is found
        #[arg(long)]
        body: bool,
    },
    /// Declarations and references of a symbol, grouped by file
    #[command(after_help = "Examples:
  bykit refs parseCommand src
  bykit refs Engine.run --glob '*.ts' --glob '!*.test.*'")]
    Refs {
        /// Symbol name, or Owner.name
        name: String,
        /// Files or directories to search (defaults to current directory)
        paths: Vec<PathBuf>,
        /// Only paths or file names that match; with ! in front, all others (repeatable)
        #[arg(short = 'g', long)]
        glob: Vec<String>,
    },
    /// List direct file imports and importers
    Deps {
        /// Source file to inspect
        file: PathBuf,
        /// Directory to scan for importers
        #[arg(default_value = ".")]
        root: PathBuf,
    },
    /// Conservative transitive reverse dependencies for a path, or symbol declarations and call sites
    #[command(after_help = impact::HELP)]
    Impact(impact::Args),
    /// Show declaration bodies, imports, likely callers, references and impact
    #[command(after_help = inspect::HELP)]
    Inspect(inspect::Args),
    /// Gather compact, ranked code context for a task description
    #[command(after_help = context::HELP)]
    Context(context::Args),
    /// Compact Git history or grouped blame
    #[command(after_help = "Examples:
  bykit history                               # latest repository commits
  bykit history -S registerRoutes             # commits that added or removed this text
  bykit history src/main.rs                   # latest commits, renames followed
  bykit history src/main.rs --lines 40:90     # commits that touched these lines
  bykit history src/main.rs --blame --lines 40:90
  bykit history src/main.rs --limit 50

History rows: hash · date · author · subject · +added/-removed (in the range with --lines).
Blame rows: L10-L24  hash  date  author  subject, one per run of lines from one commit.")]
    History(HistoryArgs),
    /// Locate diagnostics in saved log files or stdin (`-`)
    #[command(
        after_help = "Repeated diagnostics are grouped per file. Use --all or --match REGEX for individual hits (up to 2,000)."
    )]
    Log {
        /// Explicit log files, directories containing .log files, or `-` for stdin
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// Keep diagnostic lines matching this regular expression
        #[arg(long, value_name = "REGEX")]
        r#match: Option<String>,
        /// Rank lines by these keywords (rare terms weigh most) and show the best with context
        #[arg(long, value_name = "TERMS", conflicts_with = "match")]
        query: Option<String>,
    },
    /// Connect failures in a saved log to short local source excerpts
    Diagnose {
        /// Saved test or build log (a regular file)
        log: PathBuf,
        /// Source checkout used to resolve paths in the log
        #[arg(long, default_value = ".", value_name = "DIR")]
        root: PathBuf,
    },
    /// Query SQLite, CSV or JSONL read-only
    #[command(
        after_help = "For totals, aggregate directly in SQL. Skip row previews and --all.
  bykit sql app.db 'SELECT category, COUNT(*), SUM(amount) FROM orders GROUP BY category'

Examples:
  bykit sql host.db                       # tables and views with row counts
  bykit sql host.db --schema sessions     # CREATE statement(s)
  bykit sql host.db --discover sessions   # columns and short category labels
  bykit sql host.db --profile sessions    # observed types and date formats
  bykit sql host.db --inspect sessions    # counts by type and distinct values
  bykit sql host.db 'select id, title from sessions order by rowid desc limit 5'"
    )]
    Sql {
        /// SQLite database file (opened read-only)
        database: PathBuf,
        /// One read-only SQL statement, or a table name with --schema, --discover, --profile or --inspect
        query: Option<String>,
        /// Print CREATE statements: all, or the table named as QUERY
        #[arg(long)]
        schema: bool,
        /// List SQLite columns and sample short status, state, type, kind or category values
        #[arg(long, conflicts_with_all = ["schema", "inspect", "profile", "timeout"])]
        discover: bool,
        /// Count types, nulls and distinct values. Add --schema for definitions
        #[arg(long)]
        inspect: bool,
        /// Show observed types and date shapes without values (up to 512 rows)
        #[arg(long, conflicts_with_all = ["schema", "inspect"])]
        profile: bool,
        /// Query execution deadline in seconds (default 30, 0 disables the deadline). Lock waits stay capped at 5s.
        #[arg(long, requires = "query", conflicts_with_all = ["schema", "inspect", "profile"])]
        timeout: Option<u64>,
    },
    /// Capture, inspect, compare or crop a PNG screenshot
    #[command(
        after_help = "Examples:\n  bykit shot before.png                              # size, main colors, blank check\n  bykit shot before.png --compare after.png --out diff.png\n  bykit shot before.png --compare after.png --ignore 0,0,200,40\n  bykit shot page.png --crop 0,0,400,300 --out header.png\n  bykit shot http://127.0.0.1:1468/app.html --out app.png --size 1280x900,800x900 --theme light,dark --selector '#panel' --reduced-motion\n\nURL capture (http, https or file) uses Edge, Chrome or Chromium (override: BYKIT_BROWSER), headless with a temp profile. Several --size/--theme values write one file per combination: app-light-1280.png, app-light-800.png, app-dark-1280.png, ..."
    )]
    Shot(ShotArgs),
    /// Read source, a line range, an outline or a declaration
    #[command(
        after_help = "Examples:\n  bykit read host/engine.ts --outline\n  bykit read host/engine.ts --symbol parseCommand\n  bykit read host/engine.ts --at 240\n  bykit read host/engine.ts --lines 200:270\n  bykit read host/engine.ts:200-270 host/cli.ts:10-40   # several ranges in one call\n  bykit read host/engine.ts host/cli.ts --outline\n  bykit read host/engine.ts --page 3\n  bykit read dist/chunk.js --around 'tn=e=>' --chars 200   # minified or very long lines\n\nA line range without --budget pages at 16,000 characters or more."
    )]
    Read(ReadArgs),
    /// Add starter configuration and instructions, idempotently
    #[command(
        after_help = "Creates bykit.json in the root of the Git repository if it is missing. Adds short\ninstructions for agents to AGENTS.md and CLAUDE.md if they exist, and updates instructions\nthat an earlier version added if nobody changed them. With --skill, also installs or updates\nthe bundled bykit Agent Skill under .agents/skills/bykit/SKILL.md (and .claude/skills/bykit/SKILL.md\nwhen Claude Code files exist)."
    )]
    Init {
        /// Also install or update the bundled bykit Agent Skill
        #[arg(long)]
        skill: bool,
    },
    /// Install/remove agent Bash hooks
    Hook {
        #[command(subcommand)]
        action: hook::Action,
    },
    /// Configure project-scope or user-global MCP servers, Bash hooks, and agent instructions
    #[command(
        after_help = "Examples:\n  bykit setup                                    # project-only: auto-detect agents in this repo\n  bykit setup --agent claude --agent codex       # project-only: configure specific agents\n  bykit setup --agent claude --mcp               # also register the MCP server for Claude\n  bykit setup --global                           # user-global: configure detected agents under ~\n  bykit setup --global --dry-run                 # preview global changes without writing\n  bykit setup --global --no-instructions         # global MCP + hooks without touching CLAUDE.md/AGENTS.md\n  bykit setup --uninstall                        # remove Bykit entries and marked instruction block (project)\n  bykit setup --global --uninstall               # remove global MCP, hooks, and marked instruction block\n  bykit setup --print --agent windsurf           # print ready-to-paste MCP snippet\n\nWithout --global, writes only project-scope files inside the Git repository. With --global, updates user-global agent configs under your home directory. Pre-existing files are backed up to Bykit's local state directory before modification."
    )]
    Setup(setup::Args),
    /// Internal: the idle watcher a `page --session` browser is started with
    #[command(name = "__session-watch", hide = true)]
    SessionWatch {
        name: String,
        pid: u32,
        started: u64,
    },
    /// Check a .env file: key names and status, never values
    #[command(after_help = "Examples:
  bykit env
  bykit env .env.local --compare .env.example

Rows read `KEY  SET (N chars)`, `KEY  EMPTY`, and with --compare also `KEY  MISSING` (only in
OTHER) and `KEY  EXTRA` (only in FILE). Warnings name a line: missing `=`, invalid key,
duplicate key, spaces around `=`, unquoted spaces, unclosed quote. Values are never printed.")]
    Env {
        /// The env file
        #[arg(default_value = ".env")]
        file: PathBuf,
        /// Compare keys with OTHER, such as .env.example
        #[arg(long, value_name = "OTHER")]
        compare: Option<PathBuf>,
    },
    /// Compact overview of a repository: file types, manifests, entry points and a folded tree
    #[command(
        after_help = "Respects .gitignore and other ignore files and skips .git. Manifests (Cargo.toml,
package.json, pyproject.toml, go.mod, Makefile, ...) and entry points count up to --depth
directories down. Dense directories show counts instead of file names.

  bykit map
  bykit map packages/web --depth 2"
    )]
    Map {
        /// Directory to describe
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Directory levels to expand
        #[arg(
            short = 'L',
            short_alias = 'd',
            long,
            alias = "max-depth",
            value_name = "N",
            default_value_t = 3
        )]
        depth: usize,
        /// List file sizes in bytes, folding directories beyond --depth
        #[arg(long)]
        sizes: bool,
    },
    /// Summarize local invocation statistics or launch the local web dashboard
    Stats {
        /// Print the opt-in local session audit as JSON
        #[arg(long, requires = "json", conflicts_with_all = ["ui", "since", "port", "no_open", "seconds", "page", "savings"])]
        audit: bool,
        /// Summarize estimated byte/token savings by agent and command
        #[arg(long, conflicts_with_all = ["ui", "audit", "port", "no_open", "seconds"])]
        savings: bool,
        /// Only the time since then, such as 7d
        #[arg(long)]
        since: Option<String>,
        /// Launch the read-only local web dashboard on 127.0.0.1
        #[arg(long)]
        ui: bool,
        /// Port to listen on for --ui; 0 picks a free port
        #[arg(long, value_name = "PORT")]
        port: Option<u16>,
        /// Do not open the system browser when starting --ui
        #[arg(long)]
        no_open: bool,
        /// Stop the --ui server after this many seconds
        #[arg(long = "for", value_name = "SECONDS")]
        seconds: Option<u64>,
    },
}
// Derive the larger argument groups separately to limit Clap's debug stack frames.
#[derive(Args)]
struct DiffArgs {
    /// Optional commit range (A..B or A...B), followed by any paths to filter
    #[arg(value_name = "RANGE|PATH")]
    paths: Vec<PathBuf>,
    /// Show the whole diff of this file, or list only its conflicts
    #[arg(short = 'f', long)]
    file: Option<PathBuf>,
    /// Compare the index with HEAD
    #[arg(long, alias = "cached", conflicts_with = "conflicts")]
    staged: bool,
    /// Changes since the merge base of REV and HEAD, up to the working tree (with --staged: up to the index)
    #[arg(long, value_name = "REV", conflicts_with = "conflicts")]
    base: Option<String>,
    /// List unmerged files and conflict marker line ranges
    #[arg(long)]
    conflicts: bool,
    /// Show branch and worktree status counts by folder in one Git query
    #[arg(long, conflicts_with_all = ["file", "staged", "base", "conflicts"])]
    status: bool,
    /// List only tracked paths with unstaged changes (with --staged, staged changes)
    #[arg(long, conflicts_with_all = ["file", "base", "conflicts", "status"])]
    name_only: bool,
    /// Like --name-only, folding shared directories when the tree fits on one page
    #[arg(long, conflicts_with_all = ["file", "base", "conflicts", "status", "semantic"])]
    tree: bool,
    /// Per changed file, the declarations added (+), removed (-), with a changed signature
    /// line (~) or edited (*), found with the --outline rules; works with paths, a range,
    /// --staged and --base
    #[arg(long, conflicts_with_all = ["file", "conflicts", "status", "name_only"])]
    semantic: bool,
}

#[derive(Args)]
struct HistoryArgs {
    /// Limit history to a file
    path: Option<PathBuf>,
    /// Only lines A:B (1-based, inclusive)
    #[arg(long, value_name = "A:B", requires = "path")]
    lines: Option<String>,
    /// Most commits to list (history only)
    #[arg(long, value_name = "N", default_value_t = history::DEFAULT_LIMIT)]
    limit: usize,
    /// Group the current lines by the commit that last changed them
    #[arg(long, requires = "path")]
    blame: bool,
    /// Find commits that changed the number of occurrences of literal text
    #[arg(short = 'S', long, value_name = "TEXT", conflicts_with_all = ["lines", "blame"], allow_hyphen_values = true)]
    search: Option<String>,
}

#[derive(Args)]
struct JsonArgs {
    /// JSON, JSONC, YAML or TOML file
    file: PathBuf,
    /// Path such as a.b[0].c, a literal root key, or the second file with --check
    query: Option<String>,
    /// Additional files to validate with --check
    #[arg(value_name = "FILE", requires = "check")]
    check_files: Vec<PathBuf>,
    /// Validate one or more files without printing their values
    #[arg(long, conflicts_with_all = ["keys", "set", "delete", "missing_in", "unused_in", "has", "set_each", "expect", "expect_each"])]
    check: bool,
    /// List the keys of the object, or the indices of the array
    #[arg(long)]
    keys: bool,
    /// `path=value` (repeatable), or a JSON object of root keys to add or replace
    #[arg(long, conflicts_with_all = ["delete", "missing_in", "query", "keys"])]
    set: Vec<String>,
    /// Remove the value at this path or root key (repeatable, in order); all or nothing
    #[arg(long, value_name = "PATH", conflicts_with_all = ["missing_in", "query", "keys"])]
    delete: Vec<String>,
    /// List the keys of FILE that this file does not have
    #[arg(long, conflicts_with_all = ["query", "keys"])]
    missing_in: Option<PathBuf>,
    /// List leaf keys no file under these paths holds as a quoted literal (repeatable);
    /// exit 1 when something could not be read, as keys may be used there
    #[arg(long, num_args = 1.., conflicts_with_all = ["set", "delete", "missing_in", "query", "keys", "has", "set_each"])]
    unused_in: Vec<PathBuf>,
    /// Report which files hold each key (repeatable); FILE may be a directory
    #[arg(long, conflicts_with_all = ["set", "delete", "missing_in", "query", "keys", "set_each"])]
    has: Vec<String>,
    /// Set root keys in many files at once: FILE is a directory and the value is
    /// `{"de.json": {"Key": "text"}, ...}` (`-` reads it from stdin); all or nothing
    #[arg(long, conflicts_with_all = ["set", "delete", "missing_in", "query", "keys", "has"])]
    set_each: Option<String>,
    /// `path=value` (repeatable), or a JSON object of root keys, that FILE must hold
    /// before --set or --delete changes it; alone, it only checks. A value that
    /// differs: exit 1, nothing written
    #[arg(long, value_name = "PATH=VALUE", conflicts_with_all = ["missing_in", "query", "keys", "has", "unused_in", "set_each"])]
    expect: Vec<String>,
    /// `{"de.json": {"Key": "old text"}, ...}` that the files must hold before
    /// --set-each writes (`-` reads it from stdin). A value that differs: exit 1,
    /// nothing written
    #[arg(long, value_name = "JSON", requires = "set_each")]
    expect_each: Option<String>,
}

#[derive(Args)]
struct HttpArgs {
    /// [METHOD] URL; URL is http://127.0.0.1|localhost|[::1][:PORT]/PATH or :PORT/PATH
    #[arg(value_name = "[METHOD] URL", required = true, num_args = 1..=2)]
    target: Vec<String>,
    /// JSON request body (checked; sets Content-Type: application/json)
    #[arg(long = "json-body", value_name = "JSON", conflicts_with = "body")]
    json_body: Option<String>,
    /// Text request body (Content-Type: text/plain unless --header sets one)
    #[arg(long, value_name = "TEXT")]
    body: Option<String>,
    /// Request header, repeatable
    #[arg(long = "header", short = 'H', value_name = "KEY:VALUE")]
    headers: Vec<String>,
    /// Show every response header (secrets still redacted), not only the key ones
    #[arg(long)]
    all_headers: bool,
    /// Seconds for the whole exchange
    #[arg(long, default_value_t = 10.0, allow_negative_numbers = true)]
    timeout: f64,
}

#[derive(Args)]
struct ReadArgs {
    /// Read one or more files together. FILE:A-B (or FILE:A:B) reads only those lines.
    /// Use --outline for a directory
    #[arg(required = true, value_name = "FILE[:A-B]")]
    paths: Vec<PathBuf>,
    /// Read the file at a Git revision
    #[arg(long, value_name = "REV")]
    rev: Option<String>,
    /// Only lines A:B (1-based, inclusive)
    #[arg(short = 'L', long, alias = "range", value_name = "A:B", conflicts_with_all = ["symbol", "at", "outline", "start", "end"])]
    lines: Option<String>,
    /// First line, as in --lines A:B (alone: on to the end)
    #[arg(long, value_name = "A", conflicts_with_all = ["symbol", "at", "outline", "around"])]
    start: Option<usize>,
    /// Last line, as in --lines A:B (alone: from line 1)
    #[arg(long, value_name = "B", conflicts_with_all = ["symbol", "at", "outline", "around"])]
    end: Option<usize>,
    /// Print a tag for the exact bytes of the selected lines (needs a line range)
    #[arg(long)]
    tag: bool,
    /// Only the declaration with this name
    #[arg(short = 's', long, value_name = "NAME", conflicts_with_all = ["at", "outline"])]
    symbol: Vec<String>,
    /// Show source line numbers, including for whole files and declarations
    #[arg(long)]
    line_numbers: bool,
    /// Omit source line numbers, including for ranges and declarations
    #[arg(long, conflicts_with = "line_numbers")]
    no_line_numbers: bool,
    /// With --symbol or --at, show the declaration's A:B range once above plain source (their default)
    #[arg(short = 'c', long, conflicts_with_all = ["line_numbers", "no_line_numbers", "changes"])]
    compact: bool,
    /// Only the declaration enclosing 1-based line LINE
    #[arg(long, value_name = "LINE", conflicts_with_all = ["lines", "symbol", "outline", "around"])]
    at: Option<usize>,
    /// List the declarations with their line numbers (also accepts a directory)
    #[arg(short = 'o', long)]
    outline: bool,
    /// Only --outline declarations matching this regular expression
    #[arg(long = "match", value_name = "PATTERN", requires = "outline")]
    pattern: Option<String>,
    /// Show the text around each occurrence (for minified or very long lines)
    #[arg(long, conflicts_with_all = ["lines", "symbol", "at", "outline"])]
    around: Option<String>,
    /// Clip each line to N characters, marking how many were cut (default 2000; 0: never).
    /// With --around: the characters shown on each side of a match (default 300)
    #[arg(long, value_name = "N")]
    chars: Option<usize>,
    /// Only the lines changed since this file's last --changes read, numbered; the first
    /// read prints it all. Keeps keyed line digests, never the text, in bykit's state folder
    #[arg(long, conflicts_with_all = ["rev", "lines", "start", "end", "tag", "symbol", "at", "outline", "pattern", "around", "no_line_numbers"])]
    changes: bool,
    /// With --changes: start a new baseline and print the whole file again
    #[arg(long, requires = "changes")]
    changes_reset: bool,
    /// With --changes: keep a separate baseline under NAME (default: `default`)
    #[arg(long, value_name = "NAME", requires = "changes")]
    changes_scope: Option<String>,
}

#[derive(Args)]
struct PageArgs {
    /// http(s) or file URL (optional with --session: stay on the current page)
    #[arg(required_unless_present = "session")]
    url: Option<String>,
    /// Keep one headless browser and its tabs running under NAME between calls
    #[arg(long, value_name = "NAME")]
    session: Option<String>,
    /// Close the session's browser and remove its state
    #[arg(long, requires = "session", conflicts_with_all = ["url", "text", "html", "eval", "console", "click", "click_role", "fill", "press", "size", "theme", "wait", "wait_for", "timeout", "tab", "tabs", "close_tab", "drag", "a11y", "a11y_changes", "axe", "network", "real_click", "hover", "select", "dialog"])]
    close: bool,
    /// Use the session's tab NAME
    #[arg(long, value_name = "NAME", requires = "session")]
    tab: Option<String>,
    /// List the session's tabs
    #[arg(long, requires = "session", conflicts_with_all = ["url", "text", "html", "eval", "console", "click", "click_role", "fill", "press", "size", "theme", "wait", "wait_for", "tab", "close_tab", "drag", "a11y", "a11y_changes", "axe", "network", "real_click", "hover", "select", "dialog"])]
    tabs: bool,
    /// Close the session's tab NAME
    #[arg(long, value_name = "NAME", requires = "session", conflicts_with_all = ["url", "text", "html", "eval", "console", "click", "click_role", "fill", "press", "size", "theme", "wait", "wait_for", "tab", "drag", "a11y", "a11y_changes", "axe", "network", "real_click", "hover", "select", "dialog"])]
    close_tab: Option<String>,
    /// innerText of the first match, or of the whole body without a selector
    #[arg(long, num_args = 0..=1, default_missing_value = "")]
    text: Option<String>,
    /// outerHTML of the first element matching this selector
    #[arg(long)]
    html: Option<String>,
    /// Extract one HTML table or list matched by CSS as structured JSON
    #[arg(long, value_name = "CSS", conflicts_with_all = ["close", "tabs", "close_tab"])]
    extract: Option<String>,
    /// Save a viewport PNG labeled with the session's compact control references
    #[arg(long, value_name = "PNG", requires = "session", conflicts_with_all = ["close", "tabs", "close_tab", "a11y", "changes", "evidence", "flow"])]
    annotate: Option<PathBuf>,
    /// JavaScript expression to evaluate (promises are awaited); prints the result
    #[arg(long)]
    eval: Option<String>,
    /// Collect console messages, uncaught exceptions and browser log entries
    #[arg(long)]
    console: bool,
    /// Click the first element matching this selector (repeatable, in order)
    #[arg(long)]
    click: Vec<String>,
    /// Click like --click, but the only element with this role and whole name of --a11y
    #[arg(long, value_name = "ROLE=NAME")]
    click_role: Vec<String>,
    /// Click a reference from this session's --interactive or --a11y snapshot
    #[arg(long, value_name = "REF", requires = "session", conflicts_with_all = ["url", "close", "tabs", "close_tab"])]
    click_ref: Vec<String>,
    /// Fill a field by reference, for example --fill-ref @3=alice
    #[arg(long, value_name = "REF=TEXT", requires = "session", conflicts_with_all = ["url", "close", "tabs", "close_tab"])]
    fill_ref: Vec<String>,
    /// Choose an option by value or label on a referenced select
    #[arg(long, value_name = "REF=VALUE", requires = "session", conflicts_with_all = ["url", "close", "tabs", "close_tab"])]
    select_ref: Vec<String>,
    /// Move the real mouse over a referenced control
    #[arg(long, value_name = "REF", requires = "session", conflicts_with_all = ["url", "close", "tabs", "close_tab"])]
    hover_ref: Vec<String>,
    /// Click with real mouse input, also at a viewport point X,Y; fails if the element is hidden, covered or disabled
    #[arg(long, value_name = "CSS")]
    real_click: Vec<String>,
    /// Move the real mouse over the first match; fails like --real-click
    #[arg(long, value_name = "CSS")]
    hover: Vec<String>,
    /// Choose one option of a <select> by its value, or else by its label: CSS=VALUE
    #[arg(long, value_name = "CSS=VALUE")]
    select: Vec<String>,
    /// Answer for JavaScript dialogs that open during the call [default: dismiss]
    #[arg(long, value_parser = ["accept", "dismiss"])]
    dialog: Option<String>,
    /// Fill the first matching field: CSS=TEXT
    #[arg(long)]
    fill: Vec<String>,
    /// Press a key on the focused element
    #[arg(long)]
    press: Vec<String>,
    /// Drag the first match of FROM onto the first match of TO (repeatable, in order)
    #[arg(long, num_args = 2, value_names = ["FROM", "TO"])]
    drag: Vec<String>,
    /// Accessibility tree of the page, or of the first match with --a11y=CSS (`=` required)
    #[arg(long, value_name = "CSS", num_args = 0..=1, require_equals = true, default_missing_value = "")]
    a11y: Option<String>,
    /// Accessibility tree changes caused by actions, or for --a11y-changes=CSS (`=` required)
    #[arg(long, value_name = "CSS", num_args = 0..=1, require_equals = true, default_missing_value = "")]
    a11y_changes: Option<String>,
    /// Compact session controls with refs, optionally scoped by --interactive=CSS
    #[arg(long, value_name = "CSS", num_args = 0..=1, require_equals = true, default_missing_value = "", requires = "session", conflicts_with_all = ["close", "tabs", "close_tab", "a11y", "a11y_changes"])]
    interactive: Option<String>,
    /// Show changes since the last matching --interactive snapshot (default scope: whole page)
    #[arg(long, requires = "session", conflicts_with_all = ["close", "tabs", "close_tab", "a11y", "a11y_changes"])]
    changes: bool,
    /// Run a local axe-core script FILE on the page and report accessibility violations
    #[arg(long, value_name = "FILE")]
    axe: Option<PathBuf>,
    /// Report the page's network requests
    #[arg(long)]
    network: bool,
    /// Collect a screenshot and diagnostics, or save a PNG on flow step failure
    #[arg(long, value_name = "PNG", conflicts_with_all = ["close", "tabs", "close_tab"])]
    evidence: Option<PathBuf>,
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
    /// Go back one history entry at this point in the action order
    #[arg(long, action = clap::ArgAction::Count, requires = "session", conflicts_with_all = ["url", "close", "tabs", "close_tab", "flow"])]
    back: u8,
    /// Go forward one history entry at this point in the action order
    #[arg(long, action = clap::ArgAction::Count, requires = "session", conflicts_with_all = ["url", "close", "tabs", "close_tab", "flow"])]
    forward: u8,
    /// Run ordered actions from a JSON array in FILE
    #[arg(long, value_name = "FILE", conflicts_with_all = ["close", "tabs", "close_tab", "click", "click_role", "click_ref", "fill_ref", "select_ref", "hover_ref", "real_click", "hover", "select", "fill", "press", "drag", "expect", "wait_text"])]
    flow: Option<PathBuf>,
    /// Wait for visible text at this point in the action order (repeatable)
    #[arg(long, value_name = "TEXT", conflicts_with_all = ["close", "tabs", "close_tab"])]
    wait_text: Vec<String>,
    /// Assert text=TEXT, url=URL or selector=CSS in action order (repeatable)
    #[arg(long, value_name = "CONDITION", conflicts_with_all = ["close", "tabs", "close_tab"])]
    expect: Vec<String>,
    /// Summarize the page heading, visible fields, errors and actions
    #[arg(long, conflicts_with_all = ["close", "tabs", "close_tab"])]
    summary: bool,
    /// Seconds before the browser is killed
    #[arg(long, default_value_t = 30)]
    timeout: u64,
    /// The whole command line: Clap keeps no order between different flags. Not the one of
    /// the process, which in a worker serves many calls.
    #[arg(skip)]
    argv: Vec<String>,
}

#[derive(Args)]
struct FindArgs {
    /// Regular expression (with -F: exact text); a|b finds either
    #[arg(required_unless_present_any = ["pattern_flag", "files"])]
    pattern: Option<String>,
    /// Files, directories or globs (default: everything here); - reads a pipe
    paths: Vec<PathBuf>,
    /// Treat positional arguments as paths. Repeat to find lines with any of them, or with -c for totals per pattern
    #[arg(
        short = 'e',
        long = "pattern",
        value_name = "PATTERN",
        allow_hyphen_values = true
    )]
    pattern_flag: Vec<String>,
    /// rg/grep habit: line numbers are always shown.
    #[arg(short = 'n', long = "line-number", hide = true)]
    line_number: bool,
    /// rg habit: `--path DIR` / `--in DIR`, same as a positional path.
    #[arg(long = "path", alias = "in", hide = true)]
    path_flag: Vec<PathBuf>,
    /// Only paths or file names that match; with ! in front, all others (repeatable)
    #[arg(short = 'g', long, alias = "include")]
    glob: Vec<String>,
    /// Only files of this type or extension, such as ts, rust or tsx (repeatable)
    #[arg(short = 't', long = "type", value_delimiter = ',')]
    types: Vec<String>,
    /// Ignore upper and lower case
    #[arg(short = 'i', long)]
    ignore_case: bool,
    /// Regular expression (the default)
    #[arg(long, conflicts_with = "literal")]
    regex: bool,
    /// Exact text, no regular expression
    #[arg(short = 'F', long, aliases = ["fixed-strings", "fixed"])]
    literal: bool,
    /// Only the names of the files with matches
    #[arg(short = 'l', long, alias = "files-with-matches")]
    files: bool,
    /// Count matching lines per file, or per pattern with multiple -e options
    #[arg(short = 'c', long)]
    count: bool,
    /// Show the lines without a match
    #[arg(short = 'v', long = "invert-match", conflicts_with_all = ["enclosing", "only_matching"])]
    invert: bool,
    /// Show only the matched text, each match on its own line
    #[arg(
        short = 'o',
        long,
        conflicts_with_all = ["enclosing", "files", "count", "context", "after_context", "before_context"]
    )]
    only_matching: bool,
    /// Show at most N matches (with --files: N files), instead of piping into head
    #[arg(
        short = 'm',
        long,
        aliases = ["max-count", "limit"],
        value_name = "N",
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..),
        conflicts_with = "count"
    )]
    max: Option<usize>,
    /// Characters shown per matching line; long lines show a window around the match
    #[arg(long, default_value_t = search::LINE_CHARS)]
    chars: usize,
    /// Also show N lines (at most 200) before and after each match
    #[arg(
        short = 'C',
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u8).range(0..=200),
        conflicts_with_all = ["files", "count"]
    )]
    context: Option<u8>,
    /// Show each match in the declaration that encloses it
    #[arg(short = 'W', long, visible_alias = "function-context", conflicts_with_all = ["files", "count"])]
    enclosing: bool,
    /// Like --context, but only after each match
    #[arg(
        short = 'A',
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u8).range(0..=200),
        conflicts_with_all = ["files", "count"]
    )]
    after_context: Option<u8>,
    /// Like --context, but only before each match
    #[arg(
        short = 'B',
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u8).range(0..=200),
        conflicts_with_all = ["files", "count"]
    )]
    before_context: Option<u8>,
    /// Also search what .gitignore and other ignore files name
    #[arg(long)]
    no_ignore: bool,
    /// Set by the hook for `grep -r`: list binary matches and name what was not searched
    #[arg(long, hide = true, conflicts_with = "as_rg")]
    as_grep: bool,
    /// Set by the hook for `rg`: leave out hidden files, as rg does
    #[arg(long, hide = true)]
    as_rg: bool,
}

impl FindArgs {
    /// Whether the result is the matching lines, not file names or counts.
    fn matching_lines(&self) -> bool {
        !self.files && !self.count
    }
}

#[derive(Args)]
struct ShotArgs {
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
    /// Compare with this PNG
    #[arg(long, conflicts_with = "crop")]
    compare: Option<PathBuf>,
    /// Area that --compare ignores, in pixels: left, top, width, height (repeatable)
    // `requires` alone would allow --crop, which conflicts with --compare.
    #[arg(
        long,
        value_name = "X,Y,W,H",
        requires = "compare",
        conflicts_with = "crop"
    )]
    ignore: Vec<String>,
    /// x,y,width,height in pixels (not x1,y1,x2,y2), e.g. 560,400,120,36
    #[arg(long)]
    crop: Option<String>,
    /// Where --crop writes, or where --compare writes the diff image
    #[arg(long)]
    out: Option<PathBuf>,
    /// Per-channel difference ignored by --compare (0-255)
    #[arg(long, default_value_t = 8)]
    tolerance: u8,
}

impl Command {
    fn name(&self) -> &'static str {
        match self {
            Self::Batch { .. } => "batch",
            Self::Diff(_) => "diff",
            Self::Json(_) => "json",
            Self::Page(_) => "page",
            Self::SessionWatch { .. } => "session-watch",
            Self::Port { .. } => "port",
            Self::Serve { .. } => "serve",
            Self::Wait { .. } => "wait",
            Self::Http(_) => "http",
            Self::Check { .. } => "check",
            Self::Run(_) => "run",
            Self::Edit { .. } => "edit",
            Self::Mv { .. } => "mv",
            Self::Ask { .. } => "ask",
            Self::Replace { .. } => "replace",
            Self::Find(..) => "find",
            Self::Symbol { .. } => "symbol",
            Self::Refs { .. } => "refs",
            Self::Deps { .. } => "deps",
            Self::Impact(_) => "impact",
            Self::Inspect(_) => "inspect",
            Self::Context(_) => "context",
            Self::Log { .. } => "log",
            Self::Diagnose { .. } => "diagnose",
            Self::History(_) => "history",
            Self::Read(_) => "read",
            Self::Init { .. } => "init",
            Self::Hook { .. } => "hook",
            Self::Setup(_) => "setup",
            Self::Map { .. } => "map",
            Self::Stats { .. } => "stats",
            Self::Env { .. } => "env",
            Self::Sql { .. } => "sql",
            Self::Shot(..) => "shot",
            Self::Mcp { .. } => "mcp",
            Self::Doctor => "doctor",
            Self::Update(_) => "update",
            Self::Capabilities => "capabilities",
        }
    }
}

/// Whether `text` has the form of an option, such as `-x`, `--name` or `--name=value`. Text
/// such as `- item`, `-1`, `->` and `---` has not.
fn looks_like_option(text: &str) -> bool {
    let Some(name) = text.strip_prefix('-') else {
        return false;
    };
    let name = name.strip_prefix('-').unwrap_or(name);
    let name = name.split_once('=').map_or(name, |(name, _)| name);
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// `run --grep REGEX --head N --tail N`: checked before the command starts, so a bad pattern runs
/// nothing.
fn run_filter(
    grep: Option<&str>,
    head: Option<usize>,
    tail: Option<usize>,
    all: bool,
) -> Result<Option<process::Filter>> {
    if grep.is_none() && head.is_none() && tail.is_none() {
        return Ok(None);
    }
    if all {
        return Err(input(
            "--all cannot be combined with --grep, --head or --tail",
        ));
    }
    if head == Some(0) {
        return Err(input("--head must be at least 1"));
    }
    if tail == Some(0) {
        return Err(input("--tail must be at least 1"));
    }
    if head.is_some() && tail.is_some() {
        return Err(input("--head cannot be combined with --tail"));
    }
    let grep = match grep {
        Some("") => return Err(input("--grep must not be empty")),
        Some(pattern) => Some(
            regex::Regex::new(pattern).map_err(|e| input(format!("invalid --grep regex: {e}")))?,
        ),
        None => None,
    };
    Ok(Some(process::Filter { grep, head, tail }))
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

fn run(
    cli: &Cli,
    config: &config::Config,
    opts: &Opts,
    run_output: &mut Option<stats::RunOutput>,
    invocation: &mut governance::Invocation,
) -> Result<Body> {
    let budget = opts.budget;
    // `main` puts a config warning above the output of a command, within the same budget.
    let command_budget = if config.warning.is_empty() {
        budget
    } else {
        let prefix = format!("{}\n", config.warning);
        budget.saturating_sub(if cli.json {
            output::json_chars(&prefix)
        } else {
            prefix.chars().count()
        })
    };
    if cli.page.is_some() {
        // Refused before `ask` and `mv` do anything.
        match cli.command {
            Command::Run(ref args) if !args.paged() => {
                return Err(input(
                    "run/check output is not paged; use --all for the full output",
                ))
            }
            Command::Check { .. } => {
                return Err(input(
                    "run/check output is not paged; use --all for the full output",
                ))
            }
            Command::Ask { .. } => return Err(input("ask output is not paged")),
            // Another page would apply the edits again.
            Command::Edit { .. } => return Err(input("edit output is not paged")),
            Command::Mv { refs: false, .. } => {
                return Err(input("mv output is not paged without --refs"))
            }
            _ => {}
        }
    }
    match &cli.command {
        Command::Batch { .. } => unreachable!("batch writes its own result format"),
        Command::Mcp { .. } => unreachable!("MCP is handled before CLI rendering"),
        Command::Doctor | Command::Capabilities => unreachable!("standalone report"),
        Command::Diff(DiffArgs {
            paths,
            file,
            staged,
            base,
            conflicts,
            status,
            name_only,
            tree,
            semantic,
        }) => {
            if *status {
                return diff::status(paths);
            }
            let (range, paths) = diff::split_range(paths);
            if *semantic {
                return diff::semantic::run(paths, range, *staged, base.as_deref());
            }
            if *name_only || *tree {
                if range.is_some() {
                    let flag = if *tree { "--tree" } else { "--name-only" };
                    return Err(input(format!(
                        "a diff range cannot be combined with {flag}"
                    )));
                }
                let mut names = diff::names(paths, *staged)?;
                if *tree {
                    if let Some(text) = diff::name_tree(&names.text) {
                        if opts.all || paging::fits_plain(&text, command_budget, opts.json) {
                            names.text = text;
                        }
                    }
                }
                return Ok(names);
            }
            if let Some(range) = range {
                if *staged || base.is_some() || *conflicts {
                    return Err(input(
                        "a diff range cannot be combined with --staged, --base or --conflicts",
                    ));
                }
                return diff::range(range, paths, file.as_deref());
            }
            if *conflicts {
                return diff::conflicts(paths, file.as_deref());
            }
            diff::run(paths, file.as_deref(), *staged, base.as_deref())
        }
        Command::Json(JsonArgs {
            file,
            query,
            check_files,
            check: true,
            ..
        }) => data::check(
            std::iter::once(file.as_path())
                .chain(query.as_deref().map(std::path::Path::new))
                .chain(check_files.iter().map(PathBuf::as_path)),
        )
        .map(Body::text),
        Command::Json(JsonArgs { file, has, .. }) if !has.is_empty() => {
            data::has(file, has).map(Body::text)
        }
        Command::Json(JsonArgs {
            file, unused_in, ..
        }) if !unused_in.is_empty() => data::unused(file, unused_in),
        Command::Json(JsonArgs {
            file,
            set_each: Some(plan),
            expect_each,
            ..
        }) => data::set_each(file, plan, expect_each.as_deref(), invocation).map(Body::text),
        Command::Json(JsonArgs {
            file,
            query,
            keys,
            set,
            delete,
            expect,
            missing_in: None,
            ..
        }) if set.is_empty()
            && delete.is_empty()
            && expect.is_empty()
            && read::is_pattern(file) =>
        {
            json_each(file, query.as_deref(), *keys)
        }
        Command::Json(JsonArgs {
            file,
            query,
            keys,
            set,
            delete,
            expect,
            missing_in,
            ..
        }) => {
            if !set.is_empty() || !delete.is_empty() {
                invocation.check_paths([file.as_path()])?;
            }
            data::run(
                file,
                query.as_deref(),
                *keys,
                set,
                delete,
                expect,
                missing_in.as_deref(),
            )
            .map(Body::text)
        }
        Command::Page(args) => {
            let PageArgs {
                url,
                session,
                close,
                text,
                html,
                extract,
                annotate,
                eval,
                console,
                dialog,
                size,
                theme,
                wait,
                wait_for,
                flow,
                summary,
                timeout,
                tab,
                tabs,
                close_tab,
                a11y,
                a11y_changes,
                interactive,
                changes,
                axe,
                network,
                evidence,
                ..
            } = args.as_ref();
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
            if let Some(path) = axe {
                if !path.is_file() {
                    return Err(input(format!("--axe {}: file not found", path.display())));
                }
            }
            let actions = if let Some(path) = flow {
                let actions = page::actions_from_file(path)?;
                if actions.iter().any(page::Action::uses_ref)
                    && (session.is_none() || url.is_some())
                {
                    return Err(input("--flow reference actions need --session and no URL"));
                }
                actions
            } else {
                page::actions_from_args(args.argv.iter().skip(1).cloned())?
            };
            if a11y_changes.is_some() && actions.is_empty() {
                return Err(input(
                    "--a11y-changes requires at least one action such as --click or --fill",
                ));
            }
            if let Some(path) = evidence {
                if flow.is_none() && (interactive.is_some() || *changes) {
                    return Err(input(
                        "--evidence with --interactive or --changes requires --flow",
                    ));
                }
                invocation.check_paths([path.as_path()])?;
                capture::validate_evidence_path(path, *size)?;
            }
            if let Some(path) = annotate {
                invocation.check_paths([path.as_path()])?;
                capture::validate_png_path(path, *size, "--annotate")?;
            }
            let collect_evidence = flow.is_none() && evidence.is_some();
            let options = page::Options {
                url: url.as_deref(),
                size: *size,
                theme: themes.first().copied(),
                text: text.as_deref().map(|s| Some(s).filter(|s| !s.is_empty())),
                html: html.as_deref(),
                extract: extract.as_deref().map(|selector| page::Extraction {
                    selector,
                    budget: (!opts.all).then_some(command_budget),
                }),
                annotate: annotate.as_deref(),
                eval: eval.as_deref(),
                console: *console || collect_evidence,
                actions: &actions,
                summary: *summary,
                wait_ms: *wait,
                wait_for: wait_for.as_deref(),
                timeout: Duration::from_secs(*timeout),
                tab: tab.as_deref(),
                tabs: *tabs,
                close_tab: close_tab.as_deref(),
                a11y: a11y
                    .as_deref()
                    .map(|s| Some(s).filter(|s| !s.is_empty()))
                    .or_else(|| collect_evidence.then_some(None)),
                a11y_changes: a11y_changes
                    .as_deref()
                    .map(|s| Some(s).filter(|s| !s.is_empty())),
                interactive: interactive
                    .as_deref()
                    .map(|s| Some(s).filter(|s| !s.is_empty()))
                    .or_else(|| changes.then_some(None)),
                changes: *changes,
                axe: axe.as_deref(),
                network: *network || collect_evidence,
                evidence: evidence.as_deref(),
                on_dialog: match dialog.as_deref() {
                    Some("accept") => capture::OnDialog::Accept,
                    _ => capture::OnDialog::Dismiss,
                },
            };
            let page::Output { text, extract } = match session {
                Some(name) => session::run_output(name, &options),
                None => page::run(&options),
            }?;
            let mut body = Body::text(text);
            if let Some(extract) = extract {
                if opts.json {
                    body.fields = Some([("extract".into(), extract)].into_iter().collect());
                } else {
                    body.text.push_str("\n--- extract ---\n");
                    body.text.push_str(&extract.to_string());
                }
            }
            Ok(body)
        }
        Command::SessionWatch { .. } => Ok(Body::text("")),
        Command::Port { port, kill } => port::run(*port, *kill).map(Body::text),
        Command::Serve {
            dir,
            port,
            seconds,
            spa,
        } => serve::run(dir, *port, *seconds, *spa).map(Body::text),
        Command::Wait {
            targets,
            log,
            contains,
            pattern,
            tail,
            timeout,
        } => wait::run(
            targets,
            log.as_deref(),
            contains.as_deref(),
            pattern.as_deref(),
            *tail,
            *timeout,
        )
        .map(Body::text),
        Command::Http(HttpArgs {
            target,
            json_body,
            body,
            headers,
            all_headers,
            timeout,
        }) => http::run(&http::Request {
            target,
            json_body: json_body.as_deref(),
            body: body.as_deref(),
            headers,
            timeout: *timeout,
            all_headers: *all_headers,
            paged: cli.page.is_some_and(|page| page > 1),
            whole: cli.all || cli.budget.is_some(),
        }),
        Command::Check {
            names,
            timeout,
            grace,
            keep_going,
            changed,
            affected,
        } => {
            if *changed || *affected {
                let selection = if *affected {
                    checks::select_affected(config, names, (!cli.all).then(scan_deadline))?
                } else {
                    checks::select_changed(config, names)?
                };
                let header = selection.header();
                if selection.run.is_empty() {
                    return Ok(Body::text(header.trim_end().to_owned()));
                }
                let options = checks::Options {
                    keep_going: *keep_going,
                    timeout: *timeout,
                    grace: *grace,
                    budget: budget.saturating_sub(header.chars().count()),
                    all: cli.all,
                    json: cli.json,
                };
                return match checks::run(config, &selection.run, &options, run_output) {
                    Ok(text) => Ok(Body::text(format!("{header}{text}"))),
                    Err(error) => Err(Error {
                        message: format!("{header}{}", error.message),
                        ..error
                    }),
                };
            }
            if names.len() > 1 {
                let options = checks::Options {
                    keep_going: *keep_going,
                    timeout: *timeout,
                    grace: *grace,
                    budget,
                    all: cli.all,
                    json: cli.json,
                };
                return checks::run(config, names, &options, run_output).map(Body::text);
            }
            let command = config.check(names.first().map_or("changed", String::as_str))?;
            process::run(
                command,
                *timeout,
                *grace,
                command_budget,
                cli.all,
                None,
                run_output,
                command_budget,
            )
            .map(Body::text)
        }
        Command::Run(args) => {
            // Printed files get the page of a read, unless a size was asked for.
            let answer = if cli.budget.is_none() && !config.explicit_budget {
                command_budget + read::RANGE_BUDGET.saturating_sub(budget)
            } else {
                command_budget
            };
            args.run(command_budget, answer, cli.all, run_output)
        }
        Command::Edit {
            file,
            show,
            no_show,
            check,
            ..
        } => {
            let plan = if let Some(path) = file {
                std::fs::read_to_string(path).map_err(|e| {
                    let place = if path.exists() {
                        String::new()
                    } else {
                        files::looked_in(path)
                    };
                    failed(format!("--file {}: {e}{place}", path.display()))
                })?
            } else {
                let mut plan = String::new();
                std::io::stdin().read_to_string(&mut plan)?;
                plan
            };
            let report = edit_report::Options {
                show: if *show {
                    edit_report::Show::All
                } else if *no_show {
                    edit_report::Show::None
                } else {
                    edit_report::Show::Auto
                },
                check: *check,
                budget: command_budget,
                all: cli.all,
                json: cli.json,
            };
            files::edit(&plan, config, invocation, &report)
        }
        Command::Mv { src, dst, refs } => {
            invocation.check_move(src, dst, opts.page.unwrap_or(1) == 1)?;
            mv::run(src, dst, *refs, opts, (!cli.all).then(scan_deadline))
        }
        Command::Ask { file, timeout } => {
            ask::run(file.as_deref(), *timeout, config).map(Body::text)
        }
        Command::Replace {
            pattern,
            replacement,
            paths,
            regex,
            apply,
            #[cfg(bykit_bench)]
            bench_in_place,
            quiet,
            max,
            expect,
            code_only,
        } => {
            // A mistyped option must not be taken as text. After `--`, everything is text.
            let after = std::env::args_os()
                .skip_while(|arg| arg != "--")
                .skip(1)
                .count();
            let before = (2 + paths.len()).saturating_sub(after);
            let option = [pattern, replacement]
                .into_iter()
                .take(before)
                .find(|text| looks_like_option(text));
            if let Some(text) = option {
                return Err(Error {
                    reason: Some("usage_unknown_flag"),
                    ..input(format!(
                        "unexpected option {text:?}; if it is text, put -- before PATTERN and the options before that"
                    ))
                });
            }
            if *code_only {
                search::replace_code_only(
                    pattern,
                    replacement,
                    paths,
                    *regex,
                    *apply,
                    #[cfg(bykit_bench)]
                    *bench_in_place,
                    *max,
                    *expect,
                    cli.all,
                    *quiet,
                    invocation,
                )
            } else {
                search::replace(
                    pattern,
                    replacement,
                    paths,
                    *regex,
                    *apply,
                    #[cfg(bykit_bench)]
                    *bench_in_place,
                    *max,
                    *expect,
                    cli.all,
                    *quiet,
                    invocation,
                )
            }
        }
        Command::Find(FindArgs {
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
            invert,
            only_matching,
            chars,
            context,
            enclosing,
            after_context,
            before_context,
            max,
            no_ignore,
            as_grep,
            as_rg,
            ..
        }) => {
            let (pattern, mut paths) = match pattern_flag.first() {
                Some(flag) => {
                    let mut all: Vec<PathBuf> = pattern.iter().map(PathBuf::from).collect();
                    all.extend(paths.iter().cloned());
                    (flag.as_str(), all)
                }
                None if *files && !*count && paths.is_empty() && path_flag.is_empty() => {
                    // `bykit find --files` or `bykit find --files DIR` (rg `--files` habit):
                    // treat a sole positional that names an existing directory as a search root
                    // instead of compiling it as a regex pattern (which also breaks Windows `\` paths).
                    match pattern.as_deref() {
                        Some(candidate) if std::path::Path::new(candidate).is_dir() => {
                            ("", vec![PathBuf::from(candidate)])
                        }
                        Some(pat) => (pat, Vec::new()),
                        None => ("", Vec::new()),
                    }
                }
                None => (pattern.as_deref().unwrap_or_default(), paths.clone()),
            };
            if *files && *count && pattern.is_empty() {
                return Err(input("find --count needs a pattern"));
            }
            paths.extend(path_flag.iter().cloned());
            // As in rg, repeated patterns without `--count` find a line with any of them.
            let any = if pattern_flag.len() < 2 {
                let parts = (!literal).then(|| search::broken_choice(pattern)).flatten();
                parts.map(|parts| search::any_of(&parts, false))
            } else {
                (!count).then(|| search::any_of(pattern_flag, *literal))
            };
            // `-C 0` asks for the bare lines.
            let context_unset =
                context.is_none() && before_context.is_none() && after_context.is_none();
            let context = context.unwrap_or(if *enclosing { enclosing::WINDOW } else { 0 });
            let query = search::Query {
                pattern: any.as_deref().unwrap_or(pattern),
                paths: &paths,
                globs: glob,
                types,
                ignore_case: *ignore_case,
                // Each of several patterns is judged on its own, where they are used.
                literal: any.is_none()
                    && (*literal || pattern_flag.len() < 2 && search::not_a_regex(pattern)),
                files: *files && !*count,
                count: *count,
                chars: *chars,
                before: usize::from(before_context.unwrap_or(context)),
                after: usize::from(after_context.unwrap_or(context)),
                strict: false,
                deadline: (!cli.all).then(scan_deadline),
                max: *max,
                scope: search::Scope {
                    grep: *as_grep,
                    rg: *as_rg,
                    no_ignore: *no_ignore,
                },
            };
            if *invert || *only_matching || search::lines::from_stdin(&paths) {
                let shown = search::lines::Shown {
                    inverted: *invert,
                    matches: *only_matching,
                };
                let query = search::Query {
                    pattern,
                    literal: *literal,
                    ..query
                };
                search::lines::search(&query, pattern_flag, shown)
            } else if pattern_flag.len() > 1 && *count {
                search::count_patterns(&query, pattern_flag)
            } else if *enclosing {
                search::search_enclosing(&query)
            } else {
                let single_limit = if config.warning.is_empty()
                    && !opts.all
                    && !opts.json
                    && opts.page.unwrap_or(1) == 1
                {
                    opts.budget.saturating_add(opts.slack)
                } else {
                    0
                };
                if !(*files || *count || *ignore_case || *literal || *as_grep || *as_rg)
                    && !(cli.all || cli.json)
                    && max.is_none()
                    && any.is_none()
                    && (query.before, query.after) == (0, 0)
                    && context_unset
                    && search::is_name(pattern)
                {
                    search::search_name_with_limit(&query, command_budget, single_limit)
                } else {
                    search::search_with_limit(&query, single_limit)
                }
            }
        }
        Command::Symbol { name, paths, body } => {
            read::symbol(paths, name, *body, (!cli.all).then(scan_deadline))
        }
        Command::Refs { name, paths, glob } => refs::run(name, paths, glob),
        Command::Deps { file, root } => deps::run(file, root),
        Command::Impact(args) => impact::run(args, opts, (!cli.all).then(scan_deadline)),
        Command::Inspect(args) => inspect::run(args, opts, (!cli.all).then(scan_deadline)),
        Command::Context(args) => context::run(args, opts, (!cli.all).then(scan_deadline)),
        Command::History(HistoryArgs {
            path,
            lines,
            limit,
            blame,
            search,
        }) => history::run(
            path.as_deref(),
            lines.as_deref(),
            *limit,
            *blame,
            search.as_deref(),
        ),
        Command::Log {
            paths,
            r#match,
            query,
        } => {
            // PowerShell and cmd pass `logs/*.log` on as it is. Logs are often ignored files.
            let paths = read::expanded(paths, true)?;
            process::log_evidence_cli(&paths, r#match.as_deref(), query.as_deref(), cli.all)
        }
        Command::Diagnose { log, root } => diagnose::run(log, root, opts, invocation),
        Command::Read(args) => read_command(args, opts),
        Command::Init { skill } => config::init(*skill, invocation).map(Body::text),
        Command::Hook { action } => hook::configure(action, invocation).map(Body::text),
        Command::Setup(args) => setup::run(args, invocation).map(Body::text),
        Command::Update(args) => update::run(args).map(Body::text),
        Command::Sql {
            database,
            query,
            schema,
            discover,
            inspect,
            profile,
            timeout,
        } => if *discover {
            sql::discover(database, query.as_deref())
        } else {
            sql::run(
                database,
                query.as_deref(),
                *schema,
                *inspect,
                *profile,
                *timeout,
            )
        }
        .map(Body::text),
        Command::Shot(ShotArgs {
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
            ignore: _,
            crop,
            out,
            tolerance,
        }) if session.is_some()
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
            let names = capture::output_names(out, &options.sizes, &options.themes);
            invocation.check_paths(names.iter().map(|(path, _, _)| path.as_path()))?;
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
        Command::Shot(ShotArgs {
            image,
            compare,
            ignore,
            crop,
            out,
            tolerance,
            ..
        }) => {
            if let (true, Some(path)) = (compare.is_some() || crop.is_some(), out) {
                invocation.check_paths([path.as_path()])?;
            }
            shot::run(
                image
                    .as_deref()
                    .ok_or_else(|| input("shot needs an image"))?,
                compare.as_deref(),
                ignore,
                crop.as_deref(),
                out.as_deref(),
                *tolerance,
            )
            .map(Body::text)
        }
        Command::Env { file, compare } => {
            env_check::run(file, compare.as_deref()).map(|(text, total)| Body {
                total: Some(total),
                ..Body::text(text)
            })
        }
        Command::Map { dir, depth, sizes } => map::map(dir, *depth, *sizes),
        Command::Stats {
            since,
            ui: false,
            savings,
            port,
            no_open,
            seconds,
            ..
        } => {
            if port.is_some() || *no_open || seconds.is_some() {
                return Err(input("--port, --no-open and --for require --ui"));
            }
            if *savings {
                stats::savings_report(since.as_deref(), cli.json).map(Body::text)
            } else {
                stats::summary(since.as_deref(), cli.json).map(Body::text)
            }
        }
        Command::Stats { ui: true, .. } => unreachable!("stats --ui is handled before CLI paging"),
    }
}

/// `json 'config/*.json' KEY`: the answer of each file under its name.
fn json_each(pattern: &std::path::Path, query: Option<&str>, keys: bool) -> Result<Body> {
    let files = read::expanded(&[pattern.to_path_buf()], false)?;
    let mut parts = Vec::with_capacity(files.len());
    let mut errors = Vec::new();
    for file in &files {
        let name = files::display(file);
        match data::run(file, query, keys, &[], &[], &[], None) {
            Ok(text) => {
                let text = text.trim_end();
                parts.push(if text.contains('\n') {
                    format!("==> {name} <==\n{text}")
                } else {
                    format!("{name}: {text}")
                });
            }
            Err(error) => {
                let message = error.message.strip_prefix(&format!("{name}: "));
                parts.push(format!(
                    "{name}: error: {}",
                    message.unwrap_or(&error.message)
                ));
                errors.push(error);
            }
        }
    }
    let failed = errors.len();
    if failed == files.len() {
        if let Some(mut error) = errors.into_iter().next() {
            if failed > 1 {
                error.message = format!("no file has an answer\n{}", parts.join("\n"));
            }
            return Err(error);
        }
    }
    let mut body = Body::text(parts.join("\n"));
    body.partial = (failed > 0).then(|| format!("{failed} of {} files failed", files.len()));
    Ok(body)
}

/// `bykit read`: one file as before, or several `FILE[:A-B]` specs in one call.
fn read_command(args: &ReadArgs, opts: &Opts) -> Result<Body> {
    if args.changes {
        let [path] = args.paths.as_slice() else {
            return Err(input("--changes reads one FILE; give only one"));
        };
        let body = read::changes::run(
            path,
            args.changes_reset,
            args.changes_scope.as_deref(),
            opts,
        )?;
        return Ok(read::clip_body(body, args.chars, opts.all, opts));
    }
    let ReadArgs {
        paths,
        rev,
        lines,
        start,
        end,
        tag,
        symbol,
        line_numbers,
        no_line_numbers,
        compact,
        at,
        outline,
        pattern,
        around,
        chars,
        ..
    } = args;
    if *compact && symbol.is_empty() && at.is_none() {
        return Err(input("--compact needs --symbol NAME or --at LINE"));
    }
    let numbers = (*line_numbers || *no_line_numbers || *compact).then_some(*line_numbers);
    // `--start A --end B` is `--lines A:B`; either one alone reads on to the end or from line 1.
    let spelled = match (start, end) {
        (None, None) => None,
        (start, end) => Some(format!(
            "{}:{}",
            start.unwrap_or(1),
            end.unwrap_or(usize::MAX)
        )),
    };
    let lines = &lines.clone().or(spelled);
    // `read FILE -s A B`: after the first file, what can only be a name is one.
    let mut symbols = symbol.clone();
    let mut files = Vec::with_capacity(paths.len());
    for (at, path) in paths.iter().enumerate() {
        match path.to_str() {
            Some(name) if at > 0 && !symbol.is_empty() && rev.is_none() && read::is_name(path) => {
                symbols.push(name.to_owned())
            }
            _ => files.push(path.clone()),
        }
    }
    let mut specs = read::specs(&files);
    // A pattern names files of today, which an older revision may not have.
    let mut unread = Vec::new();
    if rev.is_none() {
        (specs, unread) = read::matched(specs)?;
    }
    if specs.is_empty() && !unread.is_empty() {
        return Err(read::unread_error(unread));
    }
    let inline = specs.iter().any(|(_, range)| range.is_some());
    if inline {
        let other = [
            (lines.is_some() && specs.len() == 1, "--lines"),
            (!symbols.is_empty(), "--symbol"),
            (at.is_some(), "--at"),
            (around.is_some(), "--around"),
            (*outline, "--outline"),
        ];
        if let Some((_, flag)) = other.into_iter().find(|(set, _)| *set) {
            return Err(input(format!(
                "a FILE:A-B line range cannot be combined with {flag}"
            )));
        }
    }
    if *tag && lines.is_none() && specs.iter().any(|(_, range)| range.is_none()) {
        return Err(input(
            "--tag needs a line range: --lines A:B or FILE:A-B for every file",
        ));
    }
    let one = (specs.as_slice(), unread.is_empty(), symbols.len() < 2);
    if let ([(path, range)], true, true) = one {
        if let Some(needle) = around {
            let chars = chars.unwrap_or(read::AROUND_CHARS);
            return read::around(path, needle, chars, rev.as_deref(), numbers).map(Body::text);
        }
        let mut body = read::read(
            path,
            range.as_deref().or(lines.as_deref()),
            *tag,
            symbols.first().map(String::as_str),
            *at,
            *outline,
            pattern.as_deref(),
            rev.as_deref(),
            opts,
            numbers,
        )?;
        if *compact {
            read::compact_heading(&mut body);
        }
        // The whole file as it is, unnumbered, is exact like --all.
        let raw = body.file_lines.is_none() && body.overview.is_none();
        return Ok(read::clip_body(body, *chars, opts.all || *tag || raw, opts));
    }
    let single_only = [(at.is_some(), "--at"), (around.is_some(), "--around")];
    if let Some((_, flag)) = single_only.into_iter().find(|(set, _)| *set) {
        return Err(input(format!("{flag} reads one file; give only one FILE")));
    }
    if !symbols.is_empty() {
        let body = read::read_symbols(&specs, unread, &symbols, rev.as_deref(), opts, numbers)?;
        return Ok(read::clip_body(body, *chars, opts.all, opts));
    }
    let body = read::read_many(
        &specs,
        unread,
        lines.as_deref(),
        *tag,
        *outline,
        pattern.as_deref(),
        rev.as_deref(),
        opts,
        numbers,
    )?;
    Ok(read::clip_body(body, *chars, opts.all || *tag, opts))
}

/// Whether `bykit read` shows one file with no option that chooses a view.
fn default_view(args: &ReadArgs) -> bool {
    let specs = read::specs(&args.paths);
    matches!(specs.as_slice(), [(path, None)] if !read::is_pattern(path))
        && args.lines.is_none()
        && args.start.is_none()
        && args.end.is_none()
        && args.symbol.is_empty()
        && args.at.is_none()
        && args.around.is_none()
        && !args.outline
        && !args.tag
        && !args.line_numbers
        && !args.no_line_numbers
        && !args.compact
}

/// Whether `bykit read` was given an explicit line range (`--lines` or `FILE:A-B`) or
/// `--outline`: a view the agent chose.
fn chosen_view(command: &Command) -> bool {
    match command {
        Command::Read(args) => {
            args.lines.is_some()
                || args.start.is_some()
                || args.end.is_some()
                || args.outline
                || read::specs(&args.paths)
                    .iter()
                    .enumerate()
                    .any(|(at, (path, range))| range.is_some() || at > 0 || read::is_pattern(path))
        }
        _ => false,
    }
}

fn main() -> std::process::ExitCode {
    #[cfg(feature = "daemon")]
    if let Some(code) = daemon::entry() {
        return code;
    }
    #[cfg(unix)]
    if let Some(code) = jobs::worker_entry() {
        return code;
    }
    let start = Instant::now();
    let mut invocation = governance::Invocation::new(start);
    let code = match parse_cli(start, &mut invocation) {
        Ok(cli) => {
            invocation.identify(cli.command.name(), governance::mutating(&cli.command));
            let code = execute(&cli, start, &mut invocation);
            if !matches!(cli.command, Command::Update(_)) {
                update::background();
            }
            code
        }
        Err(code) => code,
    };
    invocation.finish(code)
}

#[inline(never)]
fn parse_cli(
    start: Instant,
    invocation: &mut governance::Invocation,
) -> std::result::Result<Cli, i32> {
    match Cli::read(std::env::args_os()) {
        Ok(cli) => Ok(cli),
        Err(error) => {
            let args: Vec<String> = std::env::args_os()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            Err(render_parse_error(error, &args, start, invocation))
        }
    }
}

fn render_parse_error(
    error: clap::Error,
    args: &[String],
    start: Instant,
    invocation: &mut governance::Invocation,
) -> i32 {
    let code = if error.use_stderr() { 2 } else { 0 };
    let command = parse_error_command(args, error.kind());
    invocation.identify(&command, false);
    let json = args.iter().any(|arg| arg == "--json");
    // Help and version use neither the page size nor the stats setting of the config.
    let config = error.use_stderr().then(|| {
        config::load().unwrap_or(config::Config {
            budget: 4000,
            stats_enabled: true,
            ..Default::default()
        })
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
        // Examples come last in the help, so it is only cut on request.
        .unwrap_or(config.as_ref().map_or(usize::MAX, |config| config.budget));
    let rendered = paging::render_plain(&help::render(&error, &command, args), budget, json);
    output::print(&rendered.text, code);
    if let Some(config) = config {
        stats::log(
            &command,
            code,
            rendered.chars,
            rendered.saved,
            start.elapsed(),
            config.stats_enabled,
            None,
            Some(parse_error_reason(error.kind())),
            None,
            None,
        );
    }
    code
}

// Only annotate complete default CLI views. Keep stdout usable as source.
fn inspection_note(cli: &Cli, body: &Body) -> Option<String> {
    if cli.all
        || cli.json
        || cli.page.is_some()
        || cli.budget.is_some()
        || body.partial.is_some()
        || body.text.len() > read::RANGE_BUDGET
    {
        return None;
    }
    match &cli.command {
        Command::Read(args)
            if (!args.symbol.is_empty() || args.at.is_some())
                && !args.compact
                && !args.line_numbers
                && !args.no_line_numbers
                && args.chars.is_none() =>
        {
            let (first, 0) = body.unnumbered_start? else {
                return None;
            };
            read::quoted_whitespace((first..).zip(body.text.lines()))
        }
        Command::Find(args) if args.count && args.pattern_flag.len() > 1 => {
            let fields = body.fields.as_ref()?;
            let scanned = fields.get("scannedFiles")?.as_u64()?;
            let binary = fields.get("binaryFiles")?.as_u64()?;
            if scanned == 0 && binary == 0 {
                return Some(
                    "note: no files selected; pass directories as paths, -g for globs".into(),
                );
            }
            let mut message = format!(
                "note: scanned {} for all patterns",
                search::plural(scanned as usize, "text file")
            );
            if binary > 0 {
                message.push_str(&format!(", {binary} binary"));
            }
            Some(message)
        }
        // Give multi-file counts an explicit unit and a total without another scan.
        Command::Find(args)
            if args.count
                && !(args.as_grep || args.as_rg || args.invert)
                && args.pattern_flag.len() <= 1
                && (args.pattern_flag.len() == 1 || body.text.contains('\n')) =>
        {
            let total = body.total?;
            let sum = (total > 1 && body.text.contains('\n'))
                .then(|| format!("{total} matching lines total"));
            let example = args.pattern_flag.first().and_then(|pattern| {
                let (file, _) = body.text.lines().next()?.rsplit_once(": ")?;
                let line = search::lines::example(
                    pattern,
                    args.ignore_case,
                    args.literal,
                    std::path::Path::new(file),
                )?;
                Some(format!("e.g. {line}"))
            });
            let parts: Vec<String> = sum.into_iter().chain(example).collect();
            (!parts.is_empty()).then(|| format!("note: {}", parts.join(", ")))
        }
        Command::Find(args)
            if !args.enclosing && !args.files && !args.count && body.heads.len() == 1 =>
        {
            read::quoted_whitespace(body.text.lines().skip(1).filter_map(|line| {
                let (number, source) = line.split_once(": ")?;
                Some((number.parse().ok()?, source))
            }))
        }
        _ => None,
    }
}

#[inline(never)]
fn execute(cli: &Cli, start: Instant, invocation: &mut governance::Invocation) -> i32 {
    invocation.observe_command(&cli.command);
    if let Err(error) = invocation.check_read_only() {
        let rendered =
            paging::render_plain(&format!("error: {}", error.message), usize::MAX, cli.json);
        output::print(&rendered.text, error.code);
        return error.code;
    }
    match cli.command {
        Command::Doctor => {
            invocation.doctor(cli.json);
            return 0;
        }
        Command::Capabilities => {
            governance::capabilities();
            return 0;
        }
        _ => {}
    }
    if let Command::Batch { file } = &cli.command {
        let outcome = batch::run(file.as_deref(), cli.json, cli.all);
        stats::log(
            "batch",
            outcome.code,
            outcome.chars,
            0,
            start.elapsed(),
            config::load().map_or(true, |config| config.stats_enabled),
            None,
            outcome.reason,
            None,
            None,
        );
        return outcome.code;
    }
    if let Command::Mcp {
        cwd,
        batch_only,
        browser,
        refresh_manifest,
    } = &cli.command
    {
        let mut launch = mcp::LaunchSpec::capture(
            cli.budget,
            *batch_only,
            *browser,
            refresh_manifest.as_deref(),
        );
        let cwd_locked = if let Some(dir) = cwd {
            if let Err(error) = mcp::bind_cwd(dir) {
                eprintln!("bykit mcp: {}", error.message);
                return error.code;
            }
            launch.set_bound_cwd(true);
            true
        } else if let Some(dir) = std::env::var_os("BYKIT_CWD").filter(|v| !v.is_empty()) {
            if let Err(error) = mcp::bind_cwd_label(std::path::Path::new(&dir), "BYKIT_CWD") {
                eprintln!("bykit mcp: {}", error.message);
                return error.code;
            }
            launch.set_bound_cwd(false);
            true
        } else {
            false
        };
        let loaded = config::load().ok();
        let budget = cli
            .budget
            .or_else(|| {
                loaded
                    .as_ref()
                    .filter(|config| config.explicit_budget)
                    .map(|config| config.budget)
            })
            .unwrap_or(usize::MAX);
        let stats = loaded.is_none_or(|config| config.stats_enabled);
        if let Err(error) =
            mcp::serve_with_launch(budget, stats, *batch_only, *browser, cwd_locked, launch)
        {
            eprintln!("bykit mcp: {error}");
            return 1;
        }
        return 0;
    }
    // The detached watcher prints nothing, reads no config and logs no stats.
    if let Command::SessionWatch { name, pid, started } = &cli.command {
        session::watch(name, *pid, *started);
        return 0;
    }
    if let Command::Hook { action } = &cli.command {
        if let hook::Action::Print { agent } = action {
            // The fragment itself is the output: never paged or wrapped, even with --json.
            return match hook::print(*agent) {
                Ok(fragment) => {
                    output::print(&fragment, 0);
                    0
                }
                Err(error) => {
                    let text = format!("error: {}", error.message);
                    let rendered = paging::render_plain(&text, usize::MAX, cli.json);
                    output::print(&rendered.text, error.code);
                    error.code
                }
            };
        }
        if let Some((agent, self_exe)) = action.handler() {
            return match hook::handle(agent, self_exe) {
                Ok(()) => 0,
                Err(error) => {
                    let text = format!("error: {}", error.message);
                    let rendered = paging::render_plain(&text, usize::MAX, cli.json);
                    output::print(&rendered.text, error.code);
                    error.code
                }
            };
        }
    }
    if let Command::Setup(args) = &cli.command {
        if args.print || args.print_instructions {
            return match setup::print(args) {
                Ok(snippet) => {
                    output::print(&snippet, 0);
                    0
                }
                Err(error) => {
                    let text = format!("error: {}", error.message);
                    let rendered = paging::render_plain(&text, usize::MAX, cli.json);
                    output::print(&rendered.text, error.code);
                    error.code
                }
            };
        }
    }
    // Machine-readable reports must remain parseable even with many commands.
    if let Command::Stats {
        savings: true,
        since,
        ..
    } = &cli.command
    {
        if cli.json {
            return match stats::savings_report(since.as_deref(), true) {
                Ok(report) => {
                    output::print(&report, 0);
                    0
                }
                Err(error) => {
                    output::print(
                        &serde_json::json!({"error":error.message}).to_string(),
                        error.code,
                    );
                    error.code
                }
            };
        }
    }
    if let Command::Stats { audit: true, .. } = &cli.command {
        if !stats::audit::enabled() {
            output::print("error: local session audit is disabled", 2);
            return 2;
        }
        return match stats::audit::Cache::default().report() {
            Ok(report) => {
                output::print(&report.to_string(), 0);
                0
            }
            Err(_) => {
                output::print("error: could not read local statistics", 1);
                1
            }
        };
    }
    if let Command::Stats {
        since,
        ui: true,
        port,
        no_open,
        seconds,
        ..
    } = &cli.command
    {
        let err = if cli.json {
            Some(input("stats --ui cannot be combined with --json"))
        } else if cli.page.is_some() {
            Some(input("stats --ui cannot be combined with --page"))
        } else {
            None
        };
        if let Some(error) = err {
            let text = format!("error: {}", error.message);
            let rendered = paging::render_plain(&text, usize::MAX, cli.json);
            output::print(&rendered.text, error.code);
            return error.code;
        }
        return match dashboard::run(since.as_deref(), port.unwrap_or(0), *no_open, *seconds) {
            Ok(summary) => {
                output::print(&summary, 0);
                0
            }
            Err(error) => {
                let text = format!("error: {}", error.message);
                let rendered = paging::render_plain(&text, usize::MAX, false);
                output::print(&rendered.text, error.code);
                error.code
            }
        };
    }
    let loaded = config::load();
    let (budget, enabled) = loaded
        .as_ref()
        .map(|c| (cli.budget.unwrap_or(c.budget), c.stats_enabled))
        .unwrap_or((cli.budget.unwrap_or(4000), true));
    // A line range or outline the agent chose is not cut at the general page size; --budget
    // still wins.
    let budget = if cli.budget.is_none() && chosen_view(&cli.command) {
        budget.max(read::RANGE_BUDGET)
    } else if cli.budget.is_none() {
        match &cli.command {
            Command::Context(args) => match args.max_tokens {
                Some(max_tokens) => budget.max(context::token_budget_chars(max_tokens)),
                None => budget,
            },
            _ => budget,
        }
    } else {
        budget
    };
    // Half a page more prints a search or outline whole: the call for the rest would cost more.
    // A file in its default view gets a quarter. With no size asked for anywhere, matching
    // lines and such a file print whole up to `WHOLE_CHARS`.
    let default_size = cli.budget.is_none()
        && cli.page.is_none()
        && !cli.json
        && !loaded.as_ref().is_ok_and(|c| c.explicit_budget);
    let whole = paging::WHOLE_CHARS.saturating_add(1).saturating_sub(budget);
    let slack = match &cli.command {
        Command::Find(args) if default_size && args.matching_lines() => whole.max(budget / 2),
        Command::Find(_) | Command::Read(ReadArgs { outline: true, .. })
            if cli.budget.is_none() =>
        {
            budget / 2
        }
        Command::Read(args)
            if cli.budget.is_none() && cli.page.is_none() && !cli.json && default_view(args) =>
        {
            // A folder is listed like any outline.
            if default_size && std::path::Path::new(&args.paths[0]).is_file() {
                whole.max(budget / 4)
            } else {
                budget / 4
            }
        }
        _ => 0,
    };
    let opts = Opts {
        // `ask` prints its whole answer: another page would run the command again.
        budget: if matches!(cli.command, Command::Ask { .. }) {
            usize::MAX
        } else {
            budget
        },
        json: cli.json,
        page: cli.page,
        // Plain `ask` output stays pure JSON: no `~N chars` line above the answer.
        all: cli.all && (cli.json || !matches!(cli.command, Command::Ask { .. })),
        slack,
    };
    let mut reason = None;
    let mut timeout_phase = None;
    let mut failure_warning = String::new();
    let mut run_output = None;
    let result = loaded.and_then(|c| {
        let mut body = match run(cli, &c, &opts, &mut run_output, invocation) {
            Ok(body) if body.text.is_empty() && body.unnumbered_start.is_none() => {
                match &cli.command {
                    Command::Find(_) => Body {
                        text: "no matches".into(),
                        ..body
                    },
                    Command::Json(JsonArgs {
                        missing_in: Some(_),
                        ..
                    }) => Body::text("0 missing"),
                    Command::Json(JsonArgs { keys: true, .. }) => Body::text("0 keys"),
                    Command::Diff(_) => Body::text("no changes"),
                    Command::Edit { .. } => Body::text("0 files"),
                    Command::Read(ReadArgs { outline: true, .. }) => Body::text("0 declarations"),
                    Command::Read(_) => Body::text("0 lines"),
                    _ => body,
                }
            }
            Ok(body) => body,
            Err(error) => {
                failure_warning = c.warning;
                return Err(error);
            }
        };
        if !c.warning.is_empty() {
            if matches!(cli.command, Command::Ask { .. }) {
                // stdout holds only the answer.
                output::print(&c.warning, 1);
            } else if body.unnumbered_start.is_some() {
                body.summary = Some(match body.summary {
                    Some(heading) => format!("{}\n{heading}", c.warning),
                    None => c.warning,
                });
                body.summary_first = true;
            } else {
                body.text = format!("{}\n{}", c.warning, body.text);
            }
        }
        Ok(body)
    });
    let command_output = matches!(cli.command, Command::Check { .. })
        || matches!(&cli.command, Command::Run(args) if !args.paged());
    let (body, code, failed) = match result {
        Ok(body) => {
            // A partial `--unused-in` fails, so no script deletes keys that are in use.
            let code = match cli.command {
                // Not the text: a config warning can be above it.
                Command::Find(_)
                    if body
                        .partial
                        .as_deref()
                        .is_some_and(|note| note.contains(search::NOT_SEARCHED)) =>
                {
                    reason = Some("not_found");
                    2
                }
                Command::Find(_)
                | Command::Symbol { .. }
                | Command::Refs { .. }
                | Command::Inspect(_)
                    // `inspect` has these fields when it shows a file or folder for the name.
                    if body.total == Some(0)
                        && !(matches!(cli.command, Command::Inspect(_))
                            && body.fields.as_ref().is_some_and(|fields| {
                                fields.contains_key("file") || fields.contains_key("directory")
                            })) =>
                {
                    reason = Some(if body.partial.is_some() {
                        "partial"
                    } else {
                        "no_matches"
                    });
                    1
                }
                Command::Read(_)
                    if body
                        .summary
                        .as_deref()
                        .is_some_and(|note| note.contains(read::NOT_READ)) =>
                {
                    reason = Some("not_found");
                    1
                }
                Command::Json(_) if body.partial.is_some() => {
                    reason = Some("partial");
                    1
                }
                _ => 0,
            };
            (body, code, false)
        }
        Err(e) => {
            reason = failure_reason(cli.command.name(), &e);
            timeout_phase = e.timeout_phase();
            // A wait timeout lists the targets that are not ready; it is a result, not a crash.
            let bare =
                command_output || (matches!(cli.command, Command::Wait { .. }) && e.code == 1);
            let mut text = if bare {
                e.message
            } else {
                format!("error: {}", e.message)
            };
            // Config warnings are lines of their own above the error, also inside `--json`.
            if !failure_warning.is_empty() {
                text = format!("{failure_warning}\n{text}");
            }
            (Body::text(text), e.code, true)
        }
    };
    let everything = if cli.all {
        usize::MAX
    } else if default_size && run_output.as_ref().is_some_and(|run| run.answered) {
        budget.max(read::RANGE_BUDGET)
    } else {
        budget
    };
    let mut note = None;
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
        output::render_command(&text, everything.max(usize::from(cli.json)), cli.json)
    } else if failed {
        paging::render_plain(&body.text, everything, cli.json)
    } else {
        match paging::render(&body, &opts) {
            Ok(rendered) => {
                let empty_counts = code == 1
                    && matches!(&cli.command, Command::Find(args) if args.count && args.pattern_flag.len() > 1);
                if (code == 0 || empty_counts) && rendered.saved == 0 {
                    note =
                        inspection_note(cli, &body).filter(|s| rendered.chars + s.len() < budget);
                }
                rendered
            }
            Err(message) => {
                output::print(&format!("error: {message}"), 2);
                stats::log(
                    cli.command.name(),
                    2,
                    message.chars().count() + 8,
                    0,
                    start.elapsed(),
                    enabled,
                    page_log(cli),
                    Some("page_range"),
                    None,
                    None,
                );
                return 2;
            }
        }
    };
    if command_output && everything <= 1 {
        output::print_command(&rendered, code);
    } else {
        output::print(&rendered.text, code);
    }
    if !failed {
        if let Some(text) = literal_note(&cli.command) {
            note = Some(match note {
                Some(other) => format!("{text}\n{other}"),
                None => text,
            });
        }
    }
    if let Some(text) = &note {
        output::print(text, 1);
    }
    stats::log(
        cli.command.name(),
        code,
        rendered.chars + note.as_ref().map_or(0, |text| text.len() + 1),
        rendered.saved,
        start.elapsed(),
        enabled,
        page_log(cli),
        reason,
        timeout_phase,
        run_output.map(|run| {
            let newline =
                !command_output || everything > 1 || rendered.chars > rendered.text.chars().count();
            stats::Measurement::Run(run, rendered.text.len() + usize::from(newline))
        }),
    );
    code
}

// The category the failing code set, whatever the command; else one from the message text.
fn failure_reason(command: &str, error: &Error) -> Option<&'static str> {
    if error.timeout_phase().is_some() {
        return Some("timeout");
    }
    error
        .reason
        .or_else(|| stats::reason(command, &error.message))
}

// Which page an agent asked for; null for commands whose output never pages.
fn page_log(cli: &Cli) -> Option<serde_json::Value> {
    match cli.command {
        Command::Run(ref args) if !args.paged() => None,
        Command::Check { .. }
        | Command::Serve { .. }
        | Command::Stats { ui: true, .. }
        | Command::Wait { .. }
        | Command::Ask { .. }
        | Command::Mv { refs: false, .. } => None,
        _ if cli.all => Some("all".into()),
        _ => Some(cli.page.unwrap_or(1).into()),
    }
}

// Stats name for a failed parse: the first token that is neither an option nor the value
// of a top-level option that takes one, if it names a subcommand; else `cli`. An unknown or
// missing subcommand is always `cli`, so an option value such as `grep run` never counts.
fn parse_error_command(args: &[String], kind: clap::error::ErrorKind) -> String {
    use clap::error::ErrorKind;
    if matches!(
        kind,
        ErrorKind::InvalidSubcommand
            | ErrorKind::MissingSubcommand
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    ) {
        return "cli".into();
    }
    let command = Cli::command();
    let takes_value = |flag: &str| {
        let long = flag.strip_prefix("--");
        let short = flag
            .strip_prefix('-')
            .filter(|s| s.chars().count() == 1)
            .and_then(|s| s.chars().next());
        command.get_arguments().any(|arg| {
            arg.get_action().takes_values()
                && ((long.is_some() && arg.get_long() == long)
                    || (short.is_some() && arg.get_short() == short))
        })
    };
    let mut tokens = args.iter().skip(1).take_while(|arg| *arg != "--");
    let mut first = None;
    while let Some(arg) = tokens.next() {
        if arg.starts_with('-') && arg.len() > 1 {
            // `--budget 400` consumes the next token; `--budget=400` does not.
            if !arg.contains('=') && takes_value(arg) {
                tokens.next();
            }
            continue;
        }
        first = Some(arg);
        break;
    }
    let name = first.filter(|arg| command.get_subcommands().any(|sub| sub.get_name() == *arg));
    match name.map(String::as_str) {
        Some("__session-watch") => "session-watch".into(),
        Some(name) => name.into(),
        None => "cli".into(),
    }
}

fn parse_error_reason(kind: clap::error::ErrorKind) -> &'static str {
    use clap::error::ErrorKind;
    match kind {
        ErrorKind::UnknownArgument => "usage_unknown_flag",
        ErrorKind::MissingRequiredArgument => "usage_missing_arg",
        ErrorKind::ArgumentConflict => "usage_conflict",
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => "usage_bad_value",
        _ => "usage",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    fn parse(args: &[&str]) -> std::result::Result<Command, ErrorKind> {
        Cli::try_parse_from([&["bykit"], args].concat())
            .map(|cli| cli.command)
            .map_err(|error| error.kind())
    }

    #[test]
    fn hook_all_is_not_the_global_all() {
        let read = |args: &[&str]| Cli::read([&["bykit"], args].concat()).unwrap();
        for action in ["install", "uninstall", "status"] {
            for args in [
                &["hook", action, "--all"][..],
                &["hook", action, "--all", "--json"],
                &["hook", action, "--agent", "all"],
            ] {
                let cli = read(args);
                assert!(!cli.all, "{args:?}");
                assert!(matches!(cli.command, Command::Hook { .. }), "{args:?}");
            }
        }
        for args in [
            &["setup", "--all"][..],
            &["setup", "--all", "--dry-run"],
            &["setup", "--agent", "all"],
        ] {
            let cli = read(args);
            assert!(!cli.all, "{args:?}");
            assert!(matches!(cli.command, Command::Setup(_)), "{args:?}");
        }
        // Every other command keeps the global flag, before or after its name.
        assert!(read(&["find", "x", "--all"]).all);
        assert!(read(&["--all", "find", "x"]).all);
        assert!(!read(&["find", "x"]).all);
    }

    #[test]
    fn every_deferred_subcommand_builds() {
        // Parsing builds only the chosen subcommand, so Clap's checks would miss the others.
        Cli::command().debug_assert();
    }

    #[test]
    fn a_set_reason_wins_for_every_command() {
        let command = Cli::command();
        let names: Vec<&str> = command.get_subcommands().map(|s| s.get_name()).collect();
        for expected in ["mv", "ask", "edit", "run", "page"] {
            assert!(names.contains(&expected), "{names:?}");
        }
        for name in names {
            // The text alone is `io` for every command.
            let mut error = failed("file.txt: os error 2");
            assert_eq!(failure_reason(name, &error), Some("io"), "{name}");
            error.reason = Some("some_reason");
            assert_eq!(failure_reason(name, &error), Some("some_reason"), "{name}");
        }
    }

    #[test]
    fn a11y_never_takes_the_url() {
        for (args, value, page) in [
            (&["page", "--a11y", "http://x/"][..], "", "http://x/"),
            (&["page", "http://x/", "--a11y"], "", "http://x/"),
            (&["page", "--a11y=", "http://x/"], "", "http://x/"),
            (&["page", "--a11y=#m", "http://x/"], "#m", "http://x/"),
            // Without `=` the selector is read as the URL, which `page` then refuses.
            (&["page", "--a11y", "main"], "", "main"),
        ] {
            let Ok(Command::Page(args_parsed)) = parse(args) else {
                panic!("{args:?}");
            };
            assert_eq!(args_parsed.a11y.as_deref(), Some(value), "{args:?}");
            assert_eq!(args_parsed.url.as_deref(), Some(page), "{args:?}");
        }
        assert_eq!(
            parse(&["page", "http://x/", "--a11y", "main"]).err(),
            Some(ErrorKind::UnknownArgument)
        );
    }

    #[test]
    fn drag_takes_two_values_each_time() {
        let Ok(Command::Page(args)) = parse(&[
            "page",
            "--drag",
            "#a",
            "#b",
            "http://x/",
            "--drag",
            "#c",
            "#d",
        ]) else {
            panic!("--drag before the URL");
        };
        assert_eq!(args.drag, ["#a", "#b", "#c", "#d"]);
        assert_eq!(args.url.as_deref(), Some("http://x/"));
        for args in [
            &["page", "http://x/", "--drag", "#a"][..],
            &["page", "http://x/", "--drag=#a", "#b"],
        ] {
            assert!(parse(args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn tab_flags_need_a_session_and_manage_alone() {
        for flag in [&["--tab", "t"][..], &["--tabs"], &["--close-tab", "t"]] {
            let args = [&["page", "http://x/"], flag].concat();
            assert!(parse(&args).is_err(), "{args:?}");
            let args = [&["page", "--session", "s"], flag].concat();
            assert!(parse(&args).is_ok(), "{args:?}");
        }
        let page = ["page", "--session", "s", "http://x/", "--tab", "t"];
        let with = ["--click", "#a", "--a11y", "--network", "--drag", "#a", "#b"];
        assert!(parse(&[&page[..], &with].concat()).is_ok());
        let others: [&[&str]; 16] = [
            &["http://x/"],
            &["--tab", "u"],
            &["--text"],
            &["--html", "p"],
            &["--eval", "1"],
            &["--console"],
            &["--click", "#a"],
            &["--fill", "#a=b"],
            &["--press", "Tab"],
            &["--drag", "#a", "#b"],
            &["--a11y"],
            &["--network"],
            &["--size", "800x600"],
            &["--theme", "dark"],
            &["--wait", "1"],
            &["--wait-for", "#a"],
        ];
        let manage: [&[&str]; 3] = [&["--close"], &["--tabs"], &["--close-tab", "t"]];
        for (index, action) in manage.iter().enumerate() {
            for other in others.iter().chain(&manage[index + 1..]) {
                let args = [&["page", "--session", "s"], *action, *other].concat();
                assert_eq!(
                    parse(&args).err(),
                    Some(ErrorKind::ArgumentConflict),
                    "{args:?}"
                );
            }
        }
        // How long to wait for the session can still be set.
        assert!(parse(&["page", "--session", "s", "--tabs", "--timeout", "5"]).is_ok());
    }

    #[test]
    fn text_is_told_from_options() {
        for option in ["-x", "-w4", "--aply", "--max-count", "--max=3"] {
            assert!(looks_like_option(option), "{option}");
        }
        for text in [
            "", "-", "--", "---", "- item", "-1", "->", "-x y", "a-b", "--> x",
        ] {
            assert!(!looks_like_option(text), "{text}");
        }
        let args = ["replace", "- old", "- new", "a.md", "--apply"];
        assert!(matches!(
            parse(&args),
            Ok(Command::Replace { apply: true, regex: false, pattern, replacement, .. })
                if pattern == "- old" && replacement == "- new"
        ));
        // Real options are still read before the text and after it.
        for args in [
            ["replace", "--apply", "a", "b", "--regex"],
            ["replace", "a", "--regex", "b", "--apply"],
        ] {
            assert!(matches!(
                parse(&args),
                Ok(Command::Replace {
                    apply: true,
                    regex: true,
                    ..
                })
            ));
        }
        assert_eq!(
            parse(&["replace", "a", "b", "--aply"]).err(),
            Some(ErrorKind::UnknownArgument)
        );
    }

    #[test]
    fn mv_and_ask_arguments() {
        assert!(matches!(
            parse(&["mv", "a", "b", "--refs"]),
            Ok(Command::Mv { refs: true, .. })
        ));
        assert_eq!(
            parse(&["mv", "a"]).err(),
            Some(ErrorKind::MissingRequiredArgument)
        );
        assert!(matches!(
            parse(&["ask"]),
            Ok(Command::Ask {
                file: None,
                timeout: 120
            })
        ));
        let Ok(Command::Ask { file, timeout: 5 }) =
            parse(&["ask", "--file", "r.json", "--timeout", "5"])
        else {
            panic!("ask with both flags");
        };
        assert_eq!(file, Some(PathBuf::from("r.json")));
    }

    #[test]
    fn find_include_and_log_stdin_parse() {
        let Ok(Command::Find(args)) = parse(&["find", "needle", "src", "--include", "*.rs"]) else {
            panic!("find --include");
        };
        assert_eq!(args.glob, ["*.rs"]);
        let Ok(Command::Log {
            paths,
            r#match,
            query,
        }) = parse(&["log", "-", "--match", "ERROR"])
        else {
            panic!("log -");
        };
        assert_eq!(paths, [PathBuf::from("-")]);
        assert_eq!(r#match.as_deref(), Some("ERROR"));
        assert_eq!(query, None);
        let Ok(Command::Log { query, .. }) = parse(&["log", "a.log", "--query", "INV-1 timeout"])
        else {
            panic!("log --query");
        };
        assert_eq!(query.as_deref(), Some("INV-1 timeout"));
        assert_eq!(
            parse(&["log", "a.log", "--match", "x", "--query", "y"]).err(),
            Some(ErrorKind::ArgumentConflict)
        );
        assert_eq!(
            parse(&["log", "--bogus"]).err(),
            Some(ErrorKind::UnknownArgument)
        );
    }
}
