use crate::{failed, files::formatter_program, input, Error, Result};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    process::{Command, Stdio},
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
pub fn capture(args: &[String], timeout: u64, log: &std::fs::File) -> Result<Exit> {
    capture_streams(args, timeout, log, log, &[], false)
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
    let code = capture_streams(command, timeout, &log, &errors, variables, share_console)?.code;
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

pub fn run(args: &[String], timeout: u64, budget: usize, all: bool) -> Result<String> {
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
    let exit = capture(args, timeout, log.as_file())?;
    let code = exit.code;
    let (_, path) = log.keep().map_err(|e| failed(e.to_string()))?;
    if all {
        let mut whole = String::from_utf8_lossy(&fs::read(&path)?).into_owned();
        if !whole.is_empty() && !whole.ends_with('\n') {
            whole.push('\n');
        }
        return finish(whole, &path, exit, timeout);
    }
    // A complete pytest / cargo test log gets a per-failure summary; anything else (compile
    // errors, collection errors, count mismatches, other tools) takes the generic path below.
    if fs::metadata(&path)?.len() <= RUNNER_LOG_MAX {
        let text = String::from_utf8_lossy(&fs::read(&path)?).into_owned();
        let limit = budget.saturating_sub(path.to_string_lossy().len() + 60);
        if let Some(summary) = crate::runners::summarize(&text, code, limit) {
            return finish(summary, &path, exit, timeout);
        }
    }
    use std::io::BufRead;
    // The last lines carry the summary ("3 failed, 120 passed"), so they are always kept.
    let mut tail: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    let mut total: usize = 0;
    for line in std::io::BufReader::new(fs::File::open(&path)?).split(b'\n') {
        let line: String = String::from_utf8_lossy(&line?).chars().take(200).collect();
        total += 1;
        tail.push_back(line);
        if tail.len() > TAIL_LINES {
            tail.pop_front();
        }
    }
    while tail.back().is_some_and(|l| l.trim().is_empty()) {
        tail.pop_back();
    }
    let tail_start = total.saturating_sub(TAIL_LINES);
    let tail_text: String = tail.iter().map(|l| format!("{l}\n")).collect();
    // Collect context around each hit, strong hits and weak hits apart, so a real failure
    // in the middle of a long log is never crowded out by incidental mentions. Hits that
    // differ only in digits ("case 17 failed", "case 18 failed") are counted, not repeated,
    // except that the first few distinct ones still print as bare lines, so the names of a
    // handful of failing tests are not hidden behind a count.
    struct Block {
        lines: Vec<(usize, String)>,
        hit: usize,
        similar: usize,
        variants: Vec<(usize, String)>,
    }
    let mut blocks: [Vec<Block>; 2] = [Vec::new(), Vec::new()];
    let mut seen: [std::collections::HashMap<String, usize>; 2] = Default::default();
    let mut previous: std::collections::VecDeque<(usize, String)> =
        std::collections::VecDeque::new();
    let mut open: Option<(usize, usize)> = None; // (tier, lines still to follow)
    for (index, line) in std::io::BufReader::new(fs::File::open(&path)?)
        .split(b'\n')
        .enumerate()
    {
        if index >= tail_start {
            break;
        }
        let line: String = String::from_utf8_lossy(&line?).chars().take(300).collect();
        let tier = hit_tier(&line);
        if let Some(tier) = tier {
            let key: String = line.chars().filter(|c| !c.is_ascii_digit()).collect();
            if let Some(&first) = seen[tier].get(&key) {
                let block = &mut blocks[tier][first];
                block.similar += 1;
                let first_text = block.lines.iter().find(|(i, _)| *i == block.hit);
                let new = first_text.is_none_or(|(_, text)| *text != line)
                    && block.variants.iter().all(|(_, text)| *text != line);
                if block.variants.len() < MAX_VARIANTS && new {
                    block.variants.push((index, line.clone()));
                }
                open = None;
            } else if blocks[tier].len() < MAX_BLOCKS {
                seen[tier].insert(key, blocks[tier].len());
                let mut lines: Vec<(usize, String)> = previous.drain(..).collect();
                lines.push((index, line.clone()));
                blocks[tier].push(Block {
                    lines,
                    hit: index,
                    similar: 0,
                    variants: Vec::new(),
                });
                open = Some((tier, if tier == 0 { 6 } else { 2 }));
            } else {
                open = None;
            }
        } else if let Some((tier, left)) = open {
            if let Some(block) = blocks[tier].last_mut() {
                block.lines.push((index, line.clone()));
            }
            open = (left > 1).then_some((tier, left - 1));
        }
        // A folded hit stays context for the next distinct hit, so a new error message keeps
        // the `FAIL …` header above it even when that header was folded.
        let folded = tier.is_some() && open.is_none();
        if (tier.is_none() && open.is_none()) || folded {
            if folded {
                previous.clear();
            }
            previous.push_back((index, line));
            if previous.len() > 2 {
                previous.pop_front();
            }
        } else if tier.is_some() {
            previous.clear();
        }
    }
    let limit =
        budget.saturating_sub(path.to_string_lossy().len() + 180 + tail_text.chars().count());
    let mut chosen = std::collections::BTreeMap::new();
    let mut used = 0;
    let mut dropped = false;
    let line_of = |block: &Block, index: usize, line: &str| {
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
            let mut lines: Vec<(usize, String)> = block
                .lines
                .iter()
                .chain(&block.variants)
                .filter(|(index, _)| !chosen.contains_key(index))
                .map(|(index, line)| (*index, line_of(block, *index, line)))
                .collect();
            let cost = |lines: &[(usize, String)]| -> usize {
                lines.iter().map(|(_, l)| l.chars().count() + 1).sum()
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
            used += cost(&lines);
            chosen.extend(lines);
        }
    }
    let mut selected = String::new();
    let mut last: Option<usize> = None;
    for (index, line) in chosen {
        if last.is_some_and(|last| index > last + 1) {
            selected.push_str("…\n");
        }
        selected.push_str(&line);
        selected.push('\n');
        last = Some(index);
    }
    if dropped && !selected.is_empty() {
        selected.push_str("… more (see full log)\n");
    }
    if !selected.is_empty() && !tail_text.is_empty() {
        selected.push_str("… last lines:\n");
    }
    selected.push_str(&tail_text);
    finish(selected, &path, exit, timeout)
}

fn finish(selected: String, path: &std::path::Path, exit: Exit, timeout: u64) -> Result<String> {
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

const TAIL_LINES: usize = 8;
/// Logs larger than this skip the runner summaries and use the streaming generic path.
const RUNNER_LOG_MAX: u64 = 64 * 1024 * 1024;
const MAX_BLOCKS: usize = 400;
/// Folded hits that still print as bare lines, per folded group.
const MAX_VARIANTS: usize = 5;

/// 0 = a line that states a failure; 1 = a line that only mentions one; None = neither.
pub(crate) fn hit_tier(line: &str) -> Option<usize> {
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
    if strong.is_match(line) || strong_cased.is_match(line) {
        return Some(0);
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
    (weak.is_match(line) && !zero.is_match(line)).then_some(1)
}
