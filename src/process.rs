use crate::{
    failed,
    files::formatter_program,
    input,
    runners::strip_ansi,
    stats::{RunOutput, SummaryKind},
    Error, Result,
};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::Path,
    process::{Command, Stdio},
    rc::Rc,
    time::{Duration, Instant},
};

/// Turn off core dumps for the process that calls this, and for its children. For a
/// browser's `pre_exec`: a core holds page content, and while it is written the sockets of
/// a crashed page stay open, so the browser does not know about the crash. Only the soft
/// limit changes, and a failure changes nothing. Both calls are plain system calls.
#[cfg(unix)]
pub(crate) fn no_core_dumps() {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: both calls get a valid pointer to `limit`, which outlives them.
    unsafe {
        if libc::getrlimit(libc::RLIMIT_CORE, &mut limit) == 0 {
            limit.rlim_cur = 0;
            libc::setrlimit(libc::RLIMIT_CORE, &limit);
        }
    }
}

pub struct Captured {
    pub text: String,
}

/// How a captured command ended: its exit code (124 when killed at the deadline) and
/// whether bykit killed it, so a command that itself exits 124 is not called a timeout.
#[derive(Clone, Copy)]
pub struct Exit {
    pub code: i32,
    pub timed_out: bool,
}

// Redirect to disk: large output cannot fill a pipe or consume unbounded RAM while running.
fn capture(args: &[String], timeout: u64, log: &fs::File, started: &mut bool) -> Result<Exit> {
    capture_streams(args, timeout, log, log, &[], false, Some(started))
}

/// Stops child processes from inheriting bykit's own stdin, stdout and stderr. Call it
/// before every start of a child that bykit does not stop itself.
///
/// A Windows child inherits every inheritable handle, also those it does not use. A process
/// it leaves running would then keep bykit's output open, and whoever reads that output
/// would wait for that process. Children still get the streams bykit sets for them, even
/// `Stdio::inherit()`, because `Command` hands them inheritable copies and starts one child
/// at a time while those exist. The flags are only ever cleared, so the order in which
/// several threads call this does not matter: each clears them before its own child starts.
/// Other handles are left alone: some shells pass bykit their own output that way, so a
/// program that reads a shell's output can still wait.
pub fn keep_own_handles() {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};
        for handle in [
            std::io::stdin().as_raw_handle(),
            std::io::stdout().as_raw_handle(),
            std::io::stderr().as_raw_handle(),
        ] {
            // SAFETY: plain system call on this process's standard handles; it fails
            // without any effect on a missing one.
            unsafe {
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }
}

/// `share_console` (Windows only): the command uses bykit's console when there is one,
/// instead of a hidden console of its own.
#[cfg_attr(not(windows), allow(unused_variables))]
fn capture_streams(
    args: &[String],
    timeout: u64,
    stdout: &std::fs::File,
    stderr: &std::fs::File,
    variables: &[(&str, &str)],
    share_console: bool,
    started: Option<&mut bool>,
) -> Result<Exit> {
    let program = args
        .first()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| input("empty command"))?;
    if timeout == 0 {
        return Err(input("timeout must be positive seconds"));
    }
    let mut command = Command::new(formatter_program(program));
    command
        .args(&args[1..])
        .envs(variables.iter().copied())
        .stdin(Stdio::null())
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Without a console to share, Windows would open a visible window, so the flag
        // (CREATE_NO_WINDOW) stays.
        if !(share_console && has_console()) {
            command.creation_flags(0x08000000);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    keep_own_handles();
    let mut child = command
        .spawn()
        .map_err(|e| failed(format!("{program}: {e}")))?;
    if let Some(started) = started {
        *started = true;
    }
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Exit {
                code: status.code().unwrap_or(1),
                timed_out: false,
            });
        }
        if start.elapsed() >= Duration::from_secs(timeout) {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = Command::new("taskkill")
                    .args(["/PID", &child.id().to_string(), "/T", "/F"])
                    .creation_flags(0x08000000)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            #[cfg(unix)]
            {
                // Child owns this process group, so descendants share its deadline.
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGKILL);
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            return Ok(Exit {
                code: 124,
                timed_out: true,
            });
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Whether this process has a console, visible or hidden. Git for Windows checks the same way
/// before it starts its own child processes.
#[cfg(windows)]
fn has_console() -> bool {
    fs::OpenOptions::new().write(true).open("CONOUT$").is_ok()
}

/// Set for git, which may need credentials to fetch an object that a partial clone lacks.
/// git then does not ask in the terminal, and Git Credential Manager opens no window; saved
/// credentials still work. Nothing here changes the user's ssh setup or askpass program.
const NO_PROMPTS: [(&str, &str); 2] = [("GIT_TERMINAL_PROMPT", "0"), ("GCM_INTERACTIVE", "never")];

// git shares bykit's console: a hidden console of its own makes Windows start conhost.exe,
// which costs `diff` about 15-20 ms.
pub fn git(args: &[String]) -> Result<Captured> {
    let mut command = vec![
        "git".into(),
        "--no-pager".into(),
        "-c".into(),
        "core.quotepath=false".into(),
    ];
    command.extend_from_slice(args);
    output_with(&command, 30, &NO_PROMPTS, true)
}

/// Run a helper program to completion (killed after `timeout` seconds) and return its
/// stdout, decoded lossily; a non-zero exit is an error carrying stderr.
pub fn output(command: &[String], timeout: u64) -> Result<Captured> {
    output_with(command, timeout, &[], false)
}

fn output_with(
    command: &[String],
    timeout: u64,
    variables: &[(&str, &str)],
    share_console: bool,
) -> Result<Captured> {
    let mut log = tempfile::tempfile()?;
    let mut errors = tempfile::tempfile()?;
    let code = capture_streams(
        command,
        timeout,
        &log,
        &errors,
        variables,
        share_console,
        None,
    )?
    .code;
    log.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    log.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if code != 0 {
        errors.seek(SeekFrom::Start(0))?;
        let mut bytes = Vec::new();
        errors.read_to_end(&mut bytes)?;
        let program = command.first().map_or("", String::as_str);
        return Err(failed(format!(
            "{program} exit {code}: {}",
            String::from_utf8_lossy(&bytes)
        )));
    }
    Ok(Captured { text })
}

pub fn run(
    args: &[String],
    timeout: u64,
    budget: usize,
    all: bool,
    run_output: &mut Option<RunOutput>,
) -> Result<String> {
    let directory = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)
    } else {
        std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from)
    }
    .unwrap_or_else(std::env::temp_dir)
    .join("bykit/logs");
    fs::create_dir_all(&directory)?;
    let log = tempfile::Builder::new()
        .prefix("run-")
        .suffix(".log")
        .tempfile_in(directory)?;
    let mut started = false;
    let exit = capture(args, timeout, log.as_file(), &mut started);
    // The shared redirect counts bytes on disk as the child writes. Snapshot its
    // size here, even if waiting failed. Detached descendants may write more later.
    if started {
        if let Ok(meta) = log.as_file().metadata() {
            *run_output = Some(RunOutput {
                raw_bytes: meta.len(),
                summary_kind: SummaryKind::Unavailable,
            });
        }
    }
    let exit = exit?;
    let code = exit.code;
    let (_, path) = log.keep().map_err(|e| failed(e.to_string()))?;
    if all {
        let mut whole = String::from_utf8_lossy(&fs::read(&path)?).into_owned();
        if !whole.is_empty() && !whole.ends_with('\n') {
            whole.push('\n');
        }
        return finish(whole, &path, exit, timeout, run_output, SummaryKind::Plain);
    }
    let scanned = if is_gh_log_command(args) {
        Some(scan_log(&path, true)?)
    } else {
        None
    };
    let gh_logs = scanned.is_some_and(|(_, gh_logs)| gh_logs);
    // A complete pytest / cargo test log gets a per-failure summary; anything else (compile
    // errors, collection errors, count mismatches, other tools) takes the generic path below.
    if !gh_logs && fs::metadata(&path)?.len() <= RUNNER_LOG_MAX {
        let text = String::from_utf8_lossy(&fs::read(&path)?).into_owned();
        let limit = budget.saturating_sub(path.to_string_lossy().len() + 60);
        if let Some((summary, kind)) = crate::runners::summarize(&text, code, limit) {
            return finish(summary, &path, exit, timeout, run_output, kind);
        }
    }
    let total = match scanned {
        Some((total, _)) => total,
        None => scan_log(&path, false)?.0,
    };
    // The last lines carry the summary ("3 failed, 120 passed"), so they are always kept, as
    // they are: colour codes and carriage returns stay.
    let tail_start = total.saturating_sub(TAIL_LINES);
    let mut tail: Vec<String> = Vec::new();
    // Collect context around each hit, strong hits and weak hits apart, so a real failure
    // in the middle of a long log is never crowded out by incidental mentions. Hits that
    // differ only in digits ("case 17 failed", "case 18 failed") are counted, not repeated,
    // except that the first few distinct ones still print as bare lines, so the names of a
    // handful of failing tests are not hidden behind a count.
    /// Line number, and the number of the hit in that line (see `line_hits`).
    type At = (usize, usize);
    struct Block {
        lines: Vec<(At, String)>,
        hit: At,
        similar: usize,
        variants: Vec<(At, String)>,
        section: Option<Rc<LogSection>>,
    }
    let mut blocks: [Vec<Block>; 2] = [Vec::new(), Vec::new()];
    let mut seen: [std::collections::HashMap<String, usize>; 2] = Default::default();
    let mut previous: std::collections::VecDeque<(At, String)> = std::collections::VecDeque::new();
    let mut open: Option<(usize, usize)> = None; // (tier, lines still to follow)
    let mut section: Option<Rc<LogSection>> = None;
    let mut source_key: Option<(String, String)> = None;
    let mut log = BufReader::new(fs::File::open(&path)?);
    let mut number = 0;
    while let Some(raw) = next_line(&mut log)? {
        // A process left running can write more after the count.
        if number >= total {
            break;
        }
        let line = strip_ansi(&raw);
        let current_source = source_key
            .as_ref()
            .map(|(job, step)| (job.as_str(), step.as_str()));
        let (source, message) = if gh_logs {
            gh_row(&line, current_source).map_or((None, line.as_ref()), |(job, step, text)| {
                (Some((job, step)), text)
            })
        } else {
            (None, line.as_ref())
        };
        if source != current_source {
            // Context and similar hits must stay with their own job and step.
            source_key = source.map(|(job, step)| (job.to_owned(), step.to_owned()));
            section = Some(Rc::new(LogSection::new(number, source)));
            previous.clear();
            open = None;
            for tier in &mut seen {
                tier.clear();
            }
        }
        let mut entries;
        if number < tail_start {
            entries = line_hits(message, "", source.is_some());
            if entries.is_empty() {
                entries.push((None, last_state(message)));
            }
        } else {
            // The last lines print anyway: only a hit that their visible part lacks is added,
            // without context.
            let visible: String = raw.chars().take(TAIL_CHARS).collect();
            let stripped = strip_ansi(&visible);
            let shown = if let Some((job, step)) = source {
                gh_row(&stripped, source)
                    .filter(|(j, s, _)| (*j, *s) == (job, step))
                    .map_or("", |(_, _, text)| text)
            } else {
                stripped.as_ref()
            };
            entries = line_hits(message, shown, source.is_some());
            tail.push(visible);
            previous.clear();
            open = None;
        }
        for (part, (tier, line)) in entries.into_iter().enumerate() {
            let at = (number, part);
            if let Some(tier) = tier {
                let key: String = line.chars().filter(|c| !c.is_ascii_digit()).collect();
                if let Some(&first) = seen[tier].get(&key) {
                    let block = &mut blocks[tier][first];
                    block.similar += 1;
                    let first_text = block.lines.iter().find(|(i, _)| *i == block.hit);
                    let new = first_text.is_none_or(|(_, text)| *text != line)
                        && block.variants.iter().all(|(_, text)| *text != line);
                    if block.variants.len() < MAX_VARIANTS && new {
                        block.variants.push((at, line.clone()));
                    }
                    open = None;
                } else if blocks[tier].len() < MAX_BLOCKS {
                    seen[tier].insert(key, blocks[tier].len());
                    let mut lines: Vec<(At, String)> = previous.drain(..).collect();
                    lines.push((at, line.clone()));
                    blocks[tier].push(Block {
                        lines,
                        hit: at,
                        similar: 0,
                        variants: Vec::new(),
                        section: section.clone(),
                    });
                    open = Some((tier, if tier == 0 { 6 } else { 2 }));
                } else {
                    open = None;
                }
            } else if let Some((tier, left)) = open {
                if let Some(block) = blocks[tier].last_mut() {
                    block.lines.push((at, line.clone()));
                }
                open = (left > 1).then_some((tier, left - 1));
            }
            // A folded hit stays context for the next distinct hit, so a new error message
            // keeps the `FAIL …` header above it even when that header was folded.
            let folded = tier.is_some() && open.is_none();
            if (tier.is_none() && open.is_none()) || folded {
                if folded {
                    previous.clear();
                }
                previous.push_back((at, line));
                if previous.len() > 2 {
                    previous.pop_front();
                }
            } else if tier.is_some() {
                previous.clear();
            }
        }
        number += 1;
    }
    while tail.last().is_some_and(|l| l.trim().is_empty()) {
        tail.pop();
    }
    let tail_text: String = tail.iter().map(|l| format!("{l}\n")).collect();
    let limit =
        budget.saturating_sub(path.to_string_lossy().len() + 180 + tail_text.chars().count());
    let mut chosen = std::collections::BTreeMap::new();
    let mut headings = std::collections::HashSet::new();
    let mut used = 0;
    let mut dropped = false;
    let line_of = |block: &Block, index: At, line: &str| {
        let hidden = block.similar - block.variants.len();
        if index == block.hit && block.similar > 0 {
            if block.variants.is_empty() || hidden == 0 {
                format!("{line}  (×{} similar)", block.similar + 1)
            } else {
                format!(
                    "{line}  (×{} similar, {hidden} more in log)",
                    block.similar + 1
                )
            }
        } else {
            line.to_owned()
        }
    };
    for (tier, list) in blocks.iter().enumerate() {
        // Weak mentions may only use what strong hits left, and at most a quarter of the
        // budget when there are strong hits at all.
        let cap = if tier == 1 && !blocks[0].is_empty() {
            used + limit / 4
        } else {
            limit
        };
        for block in list {
            let section = block.section.as_deref();
            let heading_cost = section
                .filter(|s| !headings.contains(&s.first_line))
                .map_or(0, |s| s.heading.chars().count() + 1);
            let mut lines: Vec<(At, String)> = block
                .lines
                .iter()
                .chain(&block.variants)
                .filter(|(index, _)| !chosen.contains_key(index))
                .map(|(index, line)| (*index, line_of(block, *index, line)))
                .collect();
            let cost = |lines: &[(At, String)]| -> usize {
                let line_cost: usize = lines.iter().map(|(_, l)| l.chars().count() + 1).sum();
                heading_cost + line_cost
            };
            if used + cost(&lines) > cap.min(limit) {
                // A strong hit too big with its context still shows its own line (and its
                // folded variants, which are hit lines too).
                lines.retain(|(index, _)| {
                    tier == 0
                        && (*index == block.hit || block.variants.iter().any(|(v, _)| v == index))
                });
                if used + cost(&lines) > limit {
                    lines.retain(|(index, _)| *index == block.hit);
                }
                dropped = true;
                if lines.is_empty() || used + cost(&lines) > limit {
                    continue;
                }
            }
            if !lines.is_empty() {
                used += cost(&lines);
                if let Some(section) = section {
                    headings.insert(section.first_line);
                }
                chosen.extend(
                    lines
                        .into_iter()
                        .map(|(index, line)| (index, (section, line))),
                );
            }
        }
    }
    let mut selected = String::new();
    let mut last: Option<usize> = None;
    let mut last_section = None;
    for ((number, _), (section, line)) in chosen {
        if last.is_some_and(|last| number > last + 1) {
            selected.push_str("…\n");
        }
        let first_line = section.map(|s| s.first_line);
        if first_line != last_section {
            if let Some(section) = section {
                selected.push_str(&section.heading);
                selected.push('\n');
            }
            last_section = first_line;
        }
        selected.push_str(&line);
        selected.push('\n');
        last = Some(number);
    }
    if dropped && !selected.is_empty() {
        selected.push_str("… more (see full log)\n");
    }
    if !selected.is_empty() && !tail_text.is_empty() {
        selected.push_str("… last lines:\n");
    }
    let kind = if gh_logs {
        SummaryKind::GhLogs
    } else if selected.is_empty() {
        SummaryKind::Plain
    } else {
        SummaryKind::Generic
    };
    selected.push_str(&tail_text);
    finish(selected, &path, exit, timeout, run_output, kind)
}

fn finish(
    selected: String,
    path: &Path,
    exit: Exit,
    timeout: u64,
    run_output: &mut Option<RunOutput>,
    kind: SummaryKind,
) -> Result<String> {
    if let Some(data) = run_output {
        data.summary_kind = kind;
    }
    let Exit { code, timed_out } = exit;
    // The hint follows the exit line so budget clipping (which keeps everything from
    // `log: ` on) never drops it; it must not contain "log: " itself. Only a kill at the
    // deadline gets it: a command that exits 124 on its own keeps a plain `exit: 124`.
    let footer = format!(
        "log: {}\nexit: {code}{}",
        crate::files::display(path),
        if timed_out {
            format!(
                " (deadline exceeded)\ntimed out after {timeout}s and was killed; raise with --timeout N, or start long-running servers in the background and use bykit wait PORT"
            )
        } else {
            String::new()
        }
    );
    let text = format!("{selected}{footer}");
    if code == 0 {
        Ok(text)
    } else {
        // The child's output is never matched for a stats reason.
        Err(Error {
            message: text,
            code,
            reason: Some(if timed_out {
                "timeout"
            } else {
                "command_failed"
            }),
        })
    }
}

fn is_gh_log_command(args: &[String]) -> bool {
    let [program, run, view, rest @ ..] = args else {
        return false;
    };
    let gh = Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            if cfg!(windows) {
                name.eq_ignore_ascii_case("gh") || name.eq_ignore_ascii_case("gh.exe")
            } else {
                name == "gh"
            }
        });
    gh && run == "run"
        && view == "view"
        && rest
            .iter()
            .take_while(|arg| arg.as_str() != "--")
            .any(|arg| matches!(arg.as_str(), "--log" | "--log-failed"))
}

fn gh_log_line(line: &str) -> Option<(&str, &str, &str)> {
    static TIMESTAMP: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let (job, rest) = line.trim_start_matches('\u{feff}').split_once('\t')?;
    let (step, rest) = rest.split_once('\t')?;
    if job.trim().is_empty()
        || step.trim().is_empty()
        || job.contains(['\r', '\n'])
        || step.contains(['\r', '\n'])
    {
        return None;
    }
    let rest = rest.trim_start_matches('\u{feff}');
    let stamp = TIMESTAMP.get_or_init(|| {
        regex::Regex::new(concat!(
            r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}",
            r"(?:\.[0-9]{1,9})?(?:Z|[+-][0-9]{2}:[0-9]{2})(?: |\r?\z)"
        ))
        .expect("GitHub log timestamp")
    });
    let text = &rest[stamp.find(rest)?.end()..];
    Some((job, step, text.trim_start_matches('\u{feff}')))
}

/// Like `gh_log_line`, but the later lines of a message have no timestamp of their own: they
/// belong to the `current` job and step if they name the same ones.
fn gh_row<'a>(line: &'a str, current: Option<(&str, &str)>) -> Option<(&'a str, &'a str, &'a str)> {
    gh_log_line(line).or_else(|| {
        let (job, rest) = line.trim_start_matches('\u{feff}').split_once('\t')?;
        let (step, text) = rest.split_once('\t')?;
        (current? == (job, step)).then_some((job, step, text))
    })
}

fn scan_log(path: &Path, check_gh: bool) -> std::io::Result<(usize, bool)> {
    let mut log = BufReader::new(fs::File::open(path)?);
    let mut total = 0;
    let mut gh_logs = false;
    while let Some(line) = next_line(&mut log)? {
        if check_gh && !gh_logs {
            gh_logs = gh_log_line(&strip_ansi(&line)).is_some();
        }
        total += 1;
    }
    Ok((total, gh_logs))
}

struct LogSection {
    first_line: usize,
    heading: String,
}

impl LogSection {
    fn new(first_line: usize, source: Option<(&str, &str)>) -> Self {
        let heading = match source {
            Some((job, step)) => format!("{} / {}:", short_label(job), short_label(step)),
            None => "(no job or step):".into(),
        };
        Self {
            first_line,
            heading,
        }
    }
}

fn short_label(label: &str) -> String {
    // Keep both ends so labels with the same long prefix can still differ.
    const SIDE: usize = 39;
    let mut start = label.chars();
    let head: String = start.by_ref().take(SIDE).collect();
    if start.clone().nth(SIDE + 1).is_none() {
        return head + start.as_str();
    }
    let mut end = label.chars();
    for _ in 0..SIDE {
        end.next_back();
    }
    format!("{head}…{}", &label[end.as_str().len()..])
}

/// The next line of the log without its `\n`. Of a longer line than two `LINE_PART`s, only the
/// first and the last `LINE_PART` bytes are kept, as `first…\n…last`, so neither memory nor the
/// work on a line grows with its length. The `…` also keep the cut from looking like the start
/// or the end of a line.
fn next_line(log: &mut impl BufRead) -> std::io::Result<Option<String>> {
    let limit = LINE_PART as u64;
    let mut start: Vec<u8> = Vec::new();
    if log.by_ref().take(limit).read_until(b'\n', &mut start)? == 0 {
        return Ok(None);
    }
    let mut end: Vec<u8> = Vec::new();
    let (mut more, mut cut) = (!start.ends_with(b"\n"), false);
    while more {
        let read = log.by_ref().take(limit).read_until(b'\n', &mut end)?;
        more = read > 0 && !end.ends_with(b"\n");
        if end.len() > LINE_PART {
            end.drain(..end.len() - LINE_PART);
            cut = true;
        }
    }
    let last = if end.is_empty() { &mut start } else { &mut end };
    if last.ends_with(b"\n") {
        last.pop();
    }
    Ok(Some(if cut {
        format!(
            "{}…\n…{}",
            String::from_utf8_lossy(&start),
            String::from_utf8_lossy(&end)
        )
    } else {
        start.append(&mut end);
        String::from_utf8_lossy(&start).into_owned()
    }))
}

/// The hits in a line, as (tier, text to show). Carriage returns separate the states of a line
/// that a program redraws; each state is read like a line of its own (the `\r` of a CRLF only
/// adds an empty one), and the same state again in a line is no new hit. Hits that `shown`, the
/// part of the line that prints anyway, has as well are left out. Both texts have no escapes.
fn line_hits(line: &str, shown: &str, gh: bool) -> Vec<(Option<usize>, String)> {
    let hit: fn(&str) -> Option<(usize, usize)> = if gh { gh_hit } else { find_hit };
    let mut shown = shown.split('\r');
    let mut seen = std::collections::HashSet::new();
    let mut hits = Vec::new();
    for state in line.split(['\r', '\n']) {
        let visible = shown.next().unwrap_or_default();
        if let Some((tier, end)) = hit(state) {
            let printed = hit(visible) == Some((tier, end));
            if (!printed || (gh && !visible.starts_with(state))) && seen.insert(state) {
                hits.push((Some(tier), around(state, end)));
            }
        }
    }
    hits
}

fn gh_hit(line: &str) -> Option<(usize, usize)> {
    let text = line.trim_start();
    if text.starts_with("##[error]") {
        return Some((0, line.len() - text.len() + "##[error]".len()));
    }
    if text.starts_with("##[group]") || text.starts_with("##[endgroup]") {
        return None;
    }
    find_hit(line)
}

/// The part of `text` to show for a hit that ends at byte `end`: the start if the hit is in it,
/// otherwise the text around the hit, with `…` for what is left out on either side.
fn around(text: &str, end: usize) -> String {
    let before = text[..end].chars().count();
    if before <= LINE_CHARS {
        return text.chars().take(LINE_CHARS).collect();
    }
    let mut rest = text.chars().skip(before - BEFORE_HIT);
    let mut window = String::from("…");
    window.extend(rest.by_ref().take(LINE_CHARS - 2));
    if rest.next().is_some() {
        window.push('…');
    }
    window
}

/// What a line without a hit shows: its last state with any text.
fn last_state(line: &str) -> String {
    let start = line.split('\n').next().unwrap_or_default();
    let mut states = start.rsplit('\r');
    let state = states.find(|state| !state.trim().is_empty());
    state.unwrap_or_default().chars().take(LINE_CHARS).collect()
}

const TAIL_LINES: usize = 8;
/// Most characters of each of the last lines.
const TAIL_CHARS: usize = 200;
/// Most characters of any other line, and how many of them come before the end of a hit that
/// the first ones do not reach.
const LINE_CHARS: usize = 300;
const BEFORE_HIT: usize = 120;
/// Bytes read for hits at each end of a line.
const LINE_PART: usize = 16 * 1024;
/// Logs larger than this skip the runner summaries and use the streaming generic path.
const RUNNER_LOG_MAX: u64 = 64 * 1024 * 1024;
const MAX_BLOCKS: usize = 400;
/// Folded hits that still print as bare lines, per folded group.
const MAX_VARIANTS: usize = 5;

/// 0 = a line that states a failure; 1 = a line that only mentions one; None = neither.
pub(crate) fn hit_tier(line: &str) -> Option<usize> {
    find_hit(line).map(|(tier, _)| tier)
}

/// The tier of the first strong hit, or else of the first weak one, and the byte it ends at.
fn find_hit(line: &str) -> Option<(usize, usize)> {
    use regex::Regex;
    use std::sync::OnceLock;
    static PASSING: OnceLock<Regex> = OnceLock::new();
    static STRONG: OnceLock<Regex> = OnceLock::new();
    static STRONG_CASED: OnceLock<Regex> = OnceLock::new();
    static WEAK: OnceLock<Regex> = OnceLock::new();
    static ZERO: OnceLock<Regex> = OnceLock::new();
    // A passing test line never counts, whatever its name says ("handles error path").
    let passing = PASSING.get_or_init(|| {
        Regex::new(r"^\s*(?:ok\s|✔|✓|√|PASS\b)|\.\.\.\s*ok\s*$").expect("passing pattern")
    });
    if passing.is_match(line) {
        return None;
    }
    let strong = STRONG.get_or_init(|| {
        Regex::new(concat!(
            r#"(?i)above baseline|"exitCode":\s*[1-9]|"success":\s*false|"ok":\s*false"#,
            r#"|"status":\s*"(?:failed|failure|error)"|error TS\d+|error\[E\d+\]|panicked at"#,
            r#"|^\s*(?:error|fatal)(?:\[|:)|✖|✗|exit(?:ed with)? code [1-9]"#,
            r#"|command failed|deadline exceeded|timed out|\(baseline \d+|error: test failed"#,
            r#"|^\s*not ok\b|ℹ fail [1-9]|^\s*failures:\s*$"#,
            // A nonzero count of failures; the optional word is a known qualifier only, so
            // "case 1 handles error" or "1328 baselined errors" is not a count of failures.
            r#"|\b[1-9]\d*\s+(?:(?:type|test|tests|new|lint|build|compile|suites?)\s+)?(?:regressions?|failed|failures?|errors?|increases)\b"#,
        ))
        .expect("strong pattern")
    });
    // Case matters for these: "FAIL"/"FAILED" markers and exception names. An exception
    // name counts only at line start, after optional indentation or pytest's `E   ` gutter,
    // so "TypeError: … not subscriptable" is kept while a mid-line "…Error" is not a hit.
    let strong_cased = STRONG_CASED.get_or_init(|| {
        Regex::new(concat!(
            r"\bFAIL(?:ED)?\b|^(?:FAIL|ERROR): |Traceback \(most recent call last\)",
            r"|^\s*(?:E\s+)?(?:Uncaught\s+)?[\w.]*(?:Error|Exception)(?:\s*\[\w+\])?:\s",
        ))
        .expect("cased strong pattern")
    });
    let found = [strong.find(line), strong_cased.find(line)];
    if let Some(first) = found.into_iter().flatten().min_by_key(|m| m.start()) {
        return Some((0, first.end()));
    }
    let weak = WEAK.get_or_init(|| {
        Regex::new(r"(?i)\b(?:error|errors|fail|failed|failure|failures)\b").expect("weak pattern")
    });
    let zero = ZERO.get_or_init(|| {
        Regex::new(concat!(
            r"(?i)\b0\s+(?:\w+\s+)?(?:errors?|failed|failures?|regressions?)\b",
            r"|\bno (?:new )?(?:errors|failures|findings)\b",
            r"|\berror (?:handling|messages?|codes?|states?|boundar(?:y|ies)|paths?)\b",
        ))
        .expect("zero pattern")
    });
    let first = weak.find(line)?;
    let mut harmless = zero.find_iter(line).peekable();
    if harmless.peek().is_none() {
        return Some((1, first.end()));
    }
    // A harmless phrase clears a whole line, but in a long one only its own words: the text
    // after the visible part must not hide a mention in that part, or the other way round.
    line.chars().nth(LINE_CHARS)?;
    weak.find_iter(line)
        .find(|word| {
            while harmless.next_if(|m| m.end() <= word.start()).is_some() {}
            harmless.peek().is_none_or(|m| word.end() <= m.start())
        })
        .map(|word| (1, word.end()))
}

#[cfg(test)]
mod tests {
    use super::{gh_hit, gh_log_line, line_hits, strip_ansi};

    #[test]
    fn github_row_uses_shortened_text_for_hit_matching() {
        let raw = "\u{feff}job\tUNKNOWN STEP\t\u{feff}2026-07-24T09:10:11.1234567Z \
                   \u{feff}\x1b[34m##[error]PASS text\x1b[0m";
        let line = strip_ansi(raw);
        let (job, step, message) = gh_log_line(&line).unwrap();
        assert_eq!(
            (job, step, message),
            ("job", "UNKNOWN STEP", "##[error]PASS text")
        );
        assert_eq!(gh_hit(message), Some((0, 9)));
        assert_eq!(gh_hit("##[group]Run command named FAIL"), None);
        assert_eq!(gh_hit("##[endgroup]"), None);
        assert!(gh_log_line("job\tstep\tError: bad").is_none());
        assert!(gh_log_line("job\t\t2026-07-24T09:10:11Z Error: bad").is_none());
    }

    #[test]
    fn github_tail_only_deduplicates_visible_errors() {
        let line = "##[error]some details";
        assert!(line_hits(line, line, true).is_empty());
        assert_eq!(
            line_hits(line, "##[error]some", true),
            vec![(Some(0), line.to_owned())]
        );
    }
}
