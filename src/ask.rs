//! `bykit ask [--file REQ.json] [--timeout SECONDS]`.
use crate::{
    config::Config,
    failed,
    files::{clip, display},
    input, Error, Result,
};
use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::{
    fmt, fs,
    io::{self, IsTerminal, Read, Write},
    path::{Component, Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{mpsc, Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};

/// Largest request and largest answer, in bytes.
const MAX_BYTES: usize = 1 << 20;
/// Bytes of stderr kept while the program runs, and the characters an error shows.
const STDERR_KEPT: usize = 4096;
const DETAIL_CHARS: usize = 300;
/// How long to wait for the end of the output once the program itself has exited: a
/// process it left behind may hold the pipes open for good.
const PIPE_GRACE: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(5);
const MAX_PROBLEMS: usize = 10;
const BOM: &[u8] = &[0xef, 0xbb, 0xbf];
const SHAPE: &str = r#"expected {"state": {…}, "questions": {"name": {"type": "choice"|"noul"|"score", "instructions": "…", "criteria": …}}}"#;

/// `error` with a fixed stats category.
fn because(reason: &'static str, error: Error) -> Error {
    Error {
        reason: Some(reason),
        ..error
    }
}

/// Sends the request (`file`, else stdin) to the user's `ask.command` and returns its
/// answer. A missing or malformed command is reported before any input is read.
pub fn run(file: Option<&Path>, timeout: u64, config: &Config) -> Result<String> {
    let argv = config.ask_command()?;
    if timeout == 0 {
        return Err(because(
            "usage",
            input("--timeout must be positive seconds"),
        ));
    }
    let program = resolve(&argv[0])?;
    let timeout = Duration::from_secs(timeout);
    let request = read_request(file, timeout)?;
    check(&request)?;
    let ended = exchange(&program, &argv[1..], request, timeout)?;
    if !ended.status.success() {
        let how = match ended.status.code() {
            Some(code) => format!("the ask command exited with code {code}"),
            None => format!("the ask command was killed ({})", ended.status),
        };
        // Some programs report their errors on stdout and leave stderr empty.
        let (from, detail) = match readable(&ended.stderr, true) {
            text if text.is_empty() => ("stdout", readable(&ended.stdout, false)),
            text => ("stderr", text),
        };
        return Err(because("command_failed", explained(how, from, &detail)));
    }
    compact(&ended.stdout).map_err(|message| {
        let detail = readable(&ended.stderr, true);
        because("data", explained(message, "stderr", &detail))
    })
}

fn explained(message: String, from: &str, detail: &str) -> Error {
    failed(if detail.is_empty() {
        message
    } else {
        format!("{message}; {from}: {detail}")
    })
}

// ---- the program ----

/// The program's full path. A bare name is looked up on `PATH` with the extensions `run`
/// tries; Rust's `Command` then quotes the arguments of a `.cmd` or `.bat` itself. Unlike
/// `run`, nothing is ever taken from the current directory, which may be a checkout.
fn resolve(program: &str) -> Result<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let directories: Vec<PathBuf> = std::env::split_paths(&path).collect();
    resolve_in(program, &directories)
}

fn resolve_in(program: &str, directories: &[PathBuf]) -> Result<PathBuf> {
    let path = Path::new(program);
    let mut parts = path.components();
    let bare = matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(name)), None) if name == path.as_os_str()
    );
    let shown = clip(program);
    if path.is_absolute() {
        executable(path)
    } else if bare {
        let cwd = std::env::current_dir().and_then(fs::canonicalize).ok();
        directories
            .iter()
            .filter(|dir| dir.is_absolute())
            .filter_map(|dir| Some((dir, executable(&dir.join(path))?)))
            .find(|(dir, _)| fs::canonicalize(dir).ok() != cwd)
            .map(|(_, found)| found)
    } else {
        return Err(because(
            "config",
            input(format!(
                "ask.command must start with an absolute path or a program name on PATH, not {shown:?}"
            )),
        ));
    }
    .ok_or_else(|| {
        because(
            "config",
            input(format!(
                "ask.command program not found: {shown:?} (PATH entries that are relative or the current directory are skipped)"
            )),
        )
    })
}

#[cfg(windows)]
fn executable(path: &Path) -> Option<PathBuf> {
    const EXTENSIONS: [&str; 4] = ["exe", "com", "cmd", "bat"];
    let known = path
        .extension()
        .is_some_and(|found| EXTENSIONS.iter().any(|e| found.eq_ignore_ascii_case(e)));
    if known {
        return path.is_file().then(|| path.to_path_buf());
    }
    EXTENSIONS
        .iter()
        .map(|extension| {
            let mut name = path.as_os_str().to_owned();
            name.push(".");
            name.push(extension);
            PathBuf::from(name)
        })
        .find(|candidate| candidate.is_file())
}

#[cfg(not(windows))]
fn executable(path: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .then(|| path.to_path_buf())
}

/// Where the program runs: the folder of the user config file. Run in a checkout, a
/// relative argument (`node ask.mjs`) or a program that a `.cmd` file calls by its bare
/// name would come from the checkout. Same lookup as `config::user_path`.
fn config_directory() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    }
    .map(|base| base.join("bykit"))
    .filter(|dir| dir.is_absolute() && dir.is_dir())
}

struct Ended {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// What a pipe has delivered so far.
#[derive(Default)]
struct Captured {
    bytes: Vec<u8>,
    ended: bool,
    too_long: bool,
}

fn lock(captured: &Mutex<Captured>) -> MutexGuard<'_, Captured> {
    captured.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reads `pipe` on its own thread, which is never joined: it may block for as long as some
/// process holds the pipe open. With `tail`, only that many last bytes are kept; without
/// it, reading stops past `MAX_BYTES`.
fn collect(mut pipe: impl Read + Send + 'static, tail: Option<usize>) -> Arc<Mutex<Captured>> {
    let captured = Arc::new(Mutex::new(Captured::default()));
    let shared = Arc::clone(&captured);
    thread::spawn(move || {
        let mut buffer = [0; 8192];
        loop {
            let count = match pipe.read(&mut buffer) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Ok(0) | Err(_) => {
                    lock(&shared).ended = true;
                    return;
                }
                Ok(count) => count,
            };
            let mut captured = lock(&shared);
            captured.bytes.extend_from_slice(&buffer[..count]);
            let length = captured.bytes.len();
            match tail {
                Some(keep) => drop(captured.bytes.drain(..length.saturating_sub(keep))),
                None if length > MAX_BYTES => {
                    captured.too_long = true;
                    return;
                }
                None => {}
            }
        }
    });
    captured
}

/// Starts the program without a shell, writes the request and reads both outputs at once.
/// Processes it leaves running after a normal exit are not touched.
fn exchange(program: &Path, args: &[String], request: Vec<u8>, timeout: Duration) -> Result<Ended> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(directory) = config_directory().or_else(|| program.parent().map(Path::to_path_buf))
    {
        command.current_dir(directory);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    crate::process::keep_own_handles();
    // The program leads its own process group, so a signal to bykit does not reach it. From
    // here on such a signal does not end bykit: the loop below kills the program first.
    let _watch = crate::signals::Watch::start();
    let start = Instant::now();
    let mut child = command.spawn().map_err(|e| {
        let message = format!("cannot start the ask command {}: {e}", display(program));
        because("command_failed", failed(message))
    })?;
    let stdout = collect(child.stdout.take().expect("stdout is piped"), None);
    let stderr = collect(
        child.stderr.take().expect("stderr is piped"),
        Some(STDERR_KEPT),
    );
    let mut stdin = child.stdin.take().expect("stdin is piped");
    // A program may answer without reading its input, so a failed write is no error. The
    // thread is not joined either; dropping the pipe at its end closes the program's stdin.
    thread::spawn(move || {
        let _ = stdin.write_all(&request);
    });
    let too_long = || {
        let message = format!("the answer is larger than 1 MB ({MAX_BYTES} bytes)");
        let detail = readable(&lock(&stderr).bytes, true);
        because("data", explained(message, "stderr", &detail))
    };
    let status = loop {
        #[cfg(unix)]
        if let Some(signal) = crate::signals::received() {
            kill_tree(&mut child);
            crate::signals::reported();
            let name = crate::signals::name(signal);
            let message = format!("the ask command was interrupted by {name} and was killed");
            return Err(Error {
                message,
                ..crate::signals::error(signal)
            });
        }
        if lock(&stdout).too_long {
            kill_tree(&mut child);
            return Err(too_long());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                kill_tree(&mut child);
                return Err(because("command_failed", e.into()));
            }
        }
        if start.elapsed() >= timeout {
            kill_tree(&mut child);
            let message = format!(
                "the ask command timed out after {}s and was killed",
                timeout.as_secs()
            );
            let detail = readable(&lock(&stderr).bytes, true);
            return Err(because("timeout", explained(message, "stderr", &detail)));
        }
        thread::sleep(POLL);
    };
    // The program has been reaped, so its process id may be reused: no kill from here on.
    let exited = Instant::now();
    while exited.elapsed() < PIPE_GRACE {
        let out = lock(&stdout);
        // A good exit shows no stderr, so it need not wait for the end of it.
        if out.too_long || (out.ended && (status.success() || lock(&stderr).ended)) {
            break;
        }
        drop(out);
        thread::sleep(POLL);
    }
    if lock(&stdout).too_long {
        return Err(too_long());
    }
    let take = |captured: &Mutex<Captured>| std::mem::take(&mut lock(captured).bytes);
    Ok(Ended {
        status,
        stdout: take(&stdout),
        stderr: take(&stderr),
    })
}

/// Kills the child and its descendants, as `process::capture` does at its deadline. Only
/// for a child that has not been waited for yet.
fn kill_tree(child: &mut Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(unix)]
    // SAFETY: plain system call. The child leads its own process group and is not reaped
    // yet, so the id cannot belong to another group.
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Program output for an error message, on one line: terminal sequences and control
/// characters removed, whitespace collapsed, clipped to its last (`tail`) or first part.
fn readable(bytes: &[u8], tail: bool) -> String {
    let text = String::from_utf8_lossy(bytes);
    let sequences = regex::Regex::new(r"\x1b\[[0-?]*[ -/]*[@-~]").expect("constant regex");
    let plain: String = sequences
        .replace_all(&text, "")
        .chars()
        .filter(|c| c.is_whitespace() || !c.is_control())
        .collect();
    let line = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = line.chars().count();
    if count <= DETAIL_CHARS {
        line
    } else if tail {
        let end: String = line.chars().skip(count - DETAIL_CHARS).collect();
        format!("…{end}")
    } else {
        let start: String = line.chars().take(DETAIL_CHARS).collect();
        format!("{start}…")
    }
}

/// The answer without the whitespace between its tokens. Everything else stays as the
/// program wrote it (number spelling, escapes, key order, even repeated keys).
fn compact(answer: &[u8]) -> std::result::Result<String, String> {
    let answer = answer.strip_prefix(BOM).unwrap_or(answer);
    let text = std::str::from_utf8(answer).map_err(|_| "the answer is not UTF-8".to_owned())?;
    let text = text.trim_matches([' ', '\t', '\r', '\n']);
    if text.is_empty() {
        return Err("the ask command gave no answer".into());
    }
    serde_json::from_str::<IgnoredAny>(text)
        .map_err(|e| format!("the answer is not exactly one JSON object: {e}"))?;
    if !text.starts_with('{') {
        return Err("the answer is JSON but not an object".into());
    }
    let (mut quoted, mut escaped) = (false, false);
    Ok(text
        .chars()
        .filter(|&c| {
            if quoted {
                quoted = escaped || c != '"';
                escaped = !escaped && c == '\\';
                return true;
            }
            quoted = c == '"';
            !matches!(c, ' ' | '\t' | '\r' | '\n')
        })
        .collect())
}

// ---- the request ----

/// The request without a UTF-8 BOM. It is read on its own thread, so a stdin that nobody
/// closes ends in a timeout.
fn read_request(file: Option<&Path>, timeout: Duration) -> Result<Vec<u8>> {
    if file.is_none() && io::stdin().is_terminal() {
        return Err(because(
            "usage",
            input("ask needs a request: use --file REQ.json or pipe it to stdin"),
        ));
    }
    let name = file.map_or_else(|| "stdin".to_owned(), display);
    let path = file.map(Path::to_path_buf);
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let read = || -> io::Result<Vec<u8>> {
            let source: Box<dyn Read> = match &path {
                Some(path) => Box::new(fs::File::open(path)?),
                None => Box::new(io::stdin()),
            };
            let mut bytes = Vec::new();
            // Enough to tell that a request with a BOM is too long.
            let limit = MAX_BYTES + BOM.len() + 1;
            source.take(limit as u64).read_to_end(&mut bytes)?;
            Ok(bytes)
        };
        let _ = sender.send(read());
    });
    let mut bytes = match receiver.recv_timeout(timeout) {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(e)) => return Err(because("io", input(format!("{name}: {e}")))),
        Err(_) => {
            let seconds = timeout.as_secs();
            let message = format!("timed out after {seconds}s waiting for the end of {name}");
            return Err(because("timeout", failed(message)));
        }
    };
    if bytes.starts_with(BOM) {
        bytes.drain(..BOM.len());
    }
    if bytes.len() > MAX_BYTES {
        return Err(bad(format!(
            "the request is larger than 1 MB ({MAX_BYTES} bytes)"
        )));
    }
    Ok(bytes)
}

fn bad(message: impl Into<String>) -> Error {
    because("data", input(message))
}

/// Parsed JSON that keeps repeated keys, which `serde_json::Value` drops.
enum Node {
    Object(Vec<(String, Node)>),
    Array(Vec<Node>),
    Text(String),
    Other,
}

impl Node {
    fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Self::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn is_text(&self) -> bool {
        matches!(self, Self::Text(_))
    }
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct Any;
        impl<'de> Visitor<'de> for Any {
            type Value = Node;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON value")
            }
            fn visit_bool<E>(self, _: bool) -> std::result::Result<Node, E> {
                Ok(Node::Other)
            }
            fn visit_i64<E>(self, _: i64) -> std::result::Result<Node, E> {
                Ok(Node::Other)
            }
            fn visit_u64<E>(self, _: u64) -> std::result::Result<Node, E> {
                Ok(Node::Other)
            }
            fn visit_f64<E>(self, _: f64) -> std::result::Result<Node, E> {
                Ok(Node::Other)
            }
            fn visit_unit<E>(self) -> std::result::Result<Node, E> {
                Ok(Node::Other)
            }
            fn visit_str<E>(self, text: &str) -> std::result::Result<Node, E> {
                Ok(Node::Text(text.to_owned()))
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut items: A,
            ) -> std::result::Result<Node, A::Error> {
                let mut all = Vec::new();
                while let Some(item) = items.next_element()? {
                    all.push(item);
                }
                Ok(Node::Array(all))
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut entries: A,
            ) -> std::result::Result<Node, A::Error> {
                let mut all = Vec::new();
                while let Some(entry) = entries.next_entry()? {
                    all.push(entry);
                }
                Ok(Node::Object(all))
            }
        }
        deserializer.deserialize_any(Any)
    }
}

/// Checks the request; the error lists every problem found. Keys that the format does not
/// name (such as a top-level `model`) are allowed.
fn check(request: &[u8]) -> Result<()> {
    if request.starts_with(&[0xff, 0xfe]) || request.starts_with(&[0xfe, 0xff]) {
        return Err(bad("the request is UTF-16; save it as UTF-8"));
    }
    let text = std::str::from_utf8(request).map_err(|_| bad("the request is not UTF-8"))?;
    if text.trim().is_empty() {
        return Err(bad(format!("the request is empty; {SHAPE}")));
    }
    let root: Node = serde_json::from_str(text)
        .map_err(|e| bad(format!("the request is not valid JSON: {e}")))?;
    let Node::Object(entries) = &root else {
        return Err(bad(format!("the request is not a JSON object; {SHAPE}")));
    };
    let mut problems = Vec::new();
    repeated(entries, "the request", &mut problems);
    if !matches!(root.get("state"), Some(Node::Object(_))) {
        problems.push("\"state\" must be an object".to_owned());
    }
    match root.get("questions") {
        Some(Node::Object(questions)) if !questions.is_empty() => {
            for (name, question) in questions {
                check_question(question, &mut |problem: String| {
                    problems.push(format!("question {:?}: {problem}", clip(name)));
                });
            }
        }
        _ => problems.push("\"questions\" must be an object with at least one question".to_owned()),
    }
    for (key, value) in entries {
        match value {
            Node::Object(questions) if key == "questions" => {
                repeated(questions, "\"questions\"", &mut problems);
                for (name, question) in questions {
                    let place = format!("question {:?}", clip(name));
                    repeated_below(question, &place, &mut problems);
                }
            }
            _ => repeated_below(value, &format!("{:?}", clip(key)), &mut problems),
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    let count = problems.len();
    let mut message = if count == 1 {
        String::new()
    } else {
        format!("{count} problems in the request\n")
    };
    problems.truncate(MAX_PROBLEMS);
    message.push_str(&problems.join("\n"));
    if count > MAX_PROBLEMS {
        message.push_str(&format!("\n… {} more", count - MAX_PROBLEMS));
    }
    Err(bad(message))
}

fn check_question(question: &Node, problem: &mut dyn FnMut(String)) {
    if !matches!(question, Node::Object(_)) {
        return problem("must be an object with type, instructions and criteria".into());
    }
    if !matches!(question.get("instructions"), Some(Node::Text(text)) if !text.trim().is_empty()) {
        problem("instructions must be a non-empty string".into());
    }
    let criteria = question.get("criteria");
    let (kind, valid, expected) = match question.get("type") {
        Some(Node::Text(kind)) => match kind.as_str() {
            "choice" => (
                "choice",
                matches!(criteria, Some(Node::Object(options))
                    if options.len() >= 2 && options.iter().all(|(_, text)| text.is_text())),
                "an object of at least two options, each with a string description",
            ),
            "noul" => (
                "noul",
                matches!(criteria, Some(Node::Object(sides))
                    if sides.iter().all(|(side, text)| {
                        ["true", "false"].contains(&side.as_str()) && text.is_text()
                    }) && criteria.is_some_and(|c| c.get("true").is_some() && c.get("false").is_some())),
                "an object with exactly \"true\" and \"false\", each a string",
            ),
            "score" => (
                "score",
                matches!(criteria, Some(Node::Array(levels))
                    if levels.len() >= 2 && levels.iter().all(Node::is_text)),
                "an ordered array of at least two strings",
            ),
            other => {
                return problem(format!(
                    "unknown type {:?} (expected choice, noul or score)",
                    clip(other)
                ))
            }
        },
        Some(_) => return problem("type must be a string: choice, noul or score".into()),
        None => return problem("type is missing (expected choice, noul or score)".into()),
    };
    if !valid {
        let found = if criteria.is_some() {
            "must be"
        } else {
            "is missing: it must be"
        };
        problem(format!("{kind} criteria {found} {expected}"));
    }
}

/// Repeated keys are refused everywhere in the request: parsers disagree on which one
/// counts, so the program might not see what was checked here.
fn repeated(entries: &[(String, Node)], place: &str, problems: &mut Vec<String>) {
    let mut seen = std::collections::HashMap::new();
    for (key, _) in entries {
        let count = seen.entry(key.as_str()).or_insert(0);
        *count += 1;
        if *count == 2 {
            problems.push(format!("{place}: key {:?} is repeated", clip(key)));
        }
    }
}

fn repeated_below(node: &Node, place: &str, problems: &mut Vec<String>) {
    match node {
        Node::Object(entries) => {
            repeated(entries, place, problems);
            for (_, value) in entries {
                repeated_below(value, place, problems);
            }
        }
        Node::Array(items) => {
            for item in items {
                repeated_below(item, place, problems);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(request: &str) -> String {
        let error = check(request.as_bytes()).expect_err(request);
        assert_eq!((error.code, error.reason), (2, Some("data")), "{request}");
        error.message
    }

    fn question(text: &str) -> String {
        format!(r#"{{"state": {{}}, "questions": {{"area": {text}}}}}"#)
    }

    #[test]
    fn requests_in_the_documented_format_pass() {
        // Same shape as the advisor's example, which also has a top-level `model`.
        let request = r#"{"model": "m", "state": {"title": "t", "steps": [{"a": 1}, {"a": 2}]},
            "questions": {
              "area": {"type": "choice", "instructions": "Which?", "criteria": {"A": "a", "Ö": ""}},
              "ui": {"type": "noul", "instructions": "Is it?", "criteria": {"false": "n", "true": "y"}},
              "grade": {"type": "score", "instructions": "How?", "criteria": ["low", "mid", "high"], "x": null}
            }}"#;
        check(request.as_bytes()).unwrap();
    }

    #[test]
    fn each_problem_names_its_question() {
        let choice = "choice criteria must be an object of at least two options, each with a string description";
        let noul =
            "noul criteria must be an object with exactly \"true\" and \"false\", each a string";
        let score = "score criteria must be an ordered array of at least two strings";
        for (kind, criteria, expected) in [
            ("choice", r#"{"a": "x"}"#, choice),
            ("choice", r#"{"a": "x", "b": 1}"#, choice),
            ("choice", r#"["a", "b"]"#, choice),
            ("noul", r#"{"true": "x"}"#, noul),
            ("noul", r#"{"true": "x", "false": "y", "maybe": "z"}"#, noul),
            ("noul", r#"{"true": "x", "false": null}"#, noul),
            ("noul", "true", noul),
            ("score", r#"["low"]"#, score),
            ("score", r#"["low", 2]"#, score),
            ("score", r#"{"1": "low", "2": "high"}"#, score),
            (
                "pick",
                "{}",
                "unknown type \"pick\" (expected choice, noul or score)",
            ),
        ] {
            let text =
                format!(r#"{{"type": "{kind}", "instructions": "?", "criteria": {criteria}}}"#);
            assert_eq!(
                problem(&question(&text)),
                format!("question \"area\": {expected}"),
                "{kind} {criteria}"
            );
        }
        for (text, expected) in [
            (
                "[]",
                "must be an object with type, instructions and criteria",
            ),
            (
                r#"{"instructions": "?"}"#,
                "type is missing (expected choice, noul or score)",
            ),
            (
                r#"{"type": 1, "instructions": "?"}"#,
                "type must be a string: choice, noul or score",
            ),
            (
                r#"{"type": "score", "instructions": "?"}"#,
                "score criteria is missing: it must be an ordered array of at least two strings",
            ),
            (
                r#"{"type": "score", "instructions": " ", "criteria": ["a", "b"]}"#,
                "instructions must be a non-empty string",
            ),
        ] {
            assert_eq!(
                problem(&question(text)),
                format!("question \"area\": {expected}"),
                "{text}"
            );
        }
        let all = problem(r#"{"questions": {"a": 1, "b": 2}}"#);
        assert!(all.starts_with("3 problems in the request\n"), "{all}");
        assert!(all.contains("\"state\" must be an object\n"), "{all}");
        assert!(all.contains("\nquestion \"b\": must be"), "{all}");
        let many: Vec<String> = (0..15).map(|n| format!("\"q{n}\": 1")).collect();
        let many = format!(r#"{{"state": {{}}, "questions": {{{}}}}}"#, many.join(","));
        assert!(problem(&many).ends_with("\n… 5 more"), "{}", problem(&many));
    }

    #[test]
    fn requests_that_are_not_an_object_with_questions_fail() {
        for (request, expected) in [
            ("", "the request is empty"),
            (" \n", "the request is empty"),
            ("{", "the request is not valid JSON"),
            ("{} {}", "the request is not valid JSON"),
            ("[]", "the request is not a JSON object"),
            (
                r#"{"state": {}}"#,
                "\"questions\" must be an object with at least one",
            ),
            (
                r#"{"state": {}, "questions": {}}"#,
                "\"questions\" must be an object with at least one",
            ),
            (
                r#"{"state": {}, "questions": []}"#,
                "\"questions\" must be an object with at least one",
            ),
        ] {
            let message = problem(request);
            assert!(message.starts_with(expected), "{request}: {message}");
        }
        for (bytes, expected) in [
            (&b"\xff\xfe{\0"[..], "the request is UTF-16"),
            (b"{\"a\": \"\xff\"}", "the request is not UTF-8"),
        ] {
            let message = check(bytes).unwrap_err().message;
            assert!(message.starts_with(expected), "{message}");
        }
        // Deep nesting is a parse error, not a crash.
        problem(&format!(r#"{{"state": {}"#, "[".repeat(100_000)));
    }

    #[test]
    fn repeated_keys_are_refused_everywhere() {
        let good = r#"{"type": "score", "instructions": "?", "criteria": ["a", "b"]}"#;
        for (request, expected) in [
            (
                format!(r#"{{"state": {{}}, "state": {{}}, "questions": {{"q": {good}}}}}"#),
                "the request: key \"state\" is repeated",
            ),
            (
                format!(
                    r#"{{"state": {{"a": [{{"k": 1, "k": 1, "k": 1}}]}}, "questions": {{"q": {good}}}}}"#
                ),
                "\"state\": key \"k\" is repeated",
            ),
            (
                format!(r#"{{"state": {{}}, "questions": {{"q": {good}, "\u0071": {good}}}}}"#),
                "\"questions\": key \"q\" is repeated",
            ),
            (
                question(
                    r#"{"type": "choice", "instructions": "?", "criteria": {"x": "1", "x": "2"}}"#,
                ),
                "question \"area\": key \"x\" is repeated",
            ),
        ] {
            assert_eq!(problem(&request), expected, "{request}");
        }
    }

    #[test]
    fn the_answer_is_compacted_without_being_rewritten() {
        for (answer, expected) in [
            ("{}", "{}"),
            ("\u{feff} {\r\n}\n", "{}"),
            (
                "{ \"a b\" : [ 1.50 , 1e400 ,\n\t12345678901234567890123 ] , \"a b\" : null }",
                r#"{"a b":[1.50,1e400,12345678901234567890123],"a b":null}"#,
            ),
            (
                r#"{ "q\" : {" : "\\" , "u" : "\u00e9 é" }"#,
                r#"{"q\" : {":"\\","u":"\u00e9 é"}"#,
            ),
        ] {
            let compacted = compact(answer.as_bytes()).unwrap();
            assert_eq!(compacted, expected);
            assert_eq!(compact(compacted.as_bytes()).unwrap(), expected);
        }
        for answer in [
            &b""[..],
            b" \n",
            b"yes",
            b"[]",
            b"\"{}\"",
            b"null",
            b"{} {}",
            b"{}x",
            b"log\n{}",
            b"{\"a\": }",
            b"{\"a\": 1",
            b"{\"a\": \"\xff\"}",
            b"\xc2\xa0{}",
        ] {
            let text = String::from_utf8_lossy(answer);
            assert!(compact(answer).is_err(), "{text:?}");
        }
        let deep = format!(r#"{{"a":{}{}}}"#, "[".repeat(10_000), "]".repeat(10_000));
        assert_eq!(compact(deep.as_bytes()).unwrap(), deep);
    }

    #[test]
    fn program_output_in_errors_is_short_and_plain() {
        let noisy = b"\x1b[1;31mred\x1b[0m\r\n\x07bell\x00 \xff\tend\x1b]x";
        assert_eq!(readable(noisy, true), "red bell \u{fffd} end]x");
        let long = format!("first {} last", "x".repeat(1000));
        let tail = readable(long.as_bytes(), true);
        assert!(tail.starts_with('…') && tail.ends_with(" last"), "{tail}");
        assert_eq!(tail.chars().count(), DETAIL_CHARS + 1);
        let head = readable(long.as_bytes(), false);
        assert!(head.starts_with("first ") && head.ends_with('…'), "{head}");
    }

    #[test]
    fn only_absolute_programs_and_names_on_absolute_path_entries_resolve() {
        let dir = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) { "tool.cmd" } else { "tool" };
        let make = |folder: &str| {
            let folder = dir.path().join(folder);
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join(name), "").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = fs::Permissions::from_mode(0o755);
                fs::set_permissions(folder.join(name), mode).unwrap();
            }
            folder
        };
        let (first, second) = (make("first"), make("second"));
        let none = dir.path().join("none");
        let dirs = [
            PathBuf::new(),
            PathBuf::from("."),
            none,
            first.clone(),
            second,
        ];
        assert_eq!(resolve_in("tool", &dirs).unwrap(), first.join(name));
        assert_eq!(resolve_in(name, &dirs).unwrap(), first.join(name));
        let absolute = first.join("tool");
        assert_eq!(
            resolve_in(absolute.to_str().unwrap(), &[]).unwrap(),
            first.join(name)
        );
        // `Cargo.toml`'s folder is the working directory of unit tests.
        let here = std::env::current_dir().unwrap();
        let mut relative = vec!["./tool", "bin/tool", "../tool", "tool/", ".", ".."];
        if cfg!(windows) {
            relative.extend(["bin\\tool", "C:tool", "\\tool", "/tool"]);
        }
        for program in relative {
            let error = resolve_in(program, &dirs).unwrap_err();
            assert_eq!((error.code, error.reason), (2, Some("config")));
            assert!(
                error.message.starts_with("ask.command must start with"),
                "{program}: {}",
                error.message
            );
        }
        for dirs in [&[][..], &[PathBuf::new(), PathBuf::from("."), here]] {
            let error = resolve_in("tool", dirs).unwrap_err();
            assert_eq!((error.code, error.reason), (2, Some("config")));
            assert!(
                error
                    .message
                    .starts_with("ask.command program not found: \"tool\""),
                "{}",
                error.message
            );
        }
    }
}
