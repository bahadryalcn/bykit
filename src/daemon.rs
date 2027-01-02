//! Single-client JSONL worker over stdin and stdout. Clients wait for each
//! complete reply and replace the worker if it signals retirement.

use crate::{execute, governance, output, render_parse_error, Cli, Command};
use serde::Deserialize;
use std::{
    io::{self, BufRead, Write},
    path::Path,
    process::ExitCode,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const MAX_REQUEST: usize = 64 * 1024;
const MIB: u64 = 1024 * 1024;
const USAGE: &str = "Usage: bykit daemon --stdio [--ready] [--idle-seconds N] [--memory-mib N]";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    args: Vec<String>,
}

struct Reply {
    code: i32,
    stdout: String,
    stderr: String,
    rejected: bool,
}

impl Reply {
    fn reject(message: &str) -> Self {
        Self {
            code: 2,
            stdout: String::new(),
            stderr: format!("error: {message}\n"),
            rejected: true,
        }
    }
}

pub(super) fn entry() -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != "daemon" {
        return None;
    }
    let mode = args.next();
    if matches!(
        mode.as_deref().and_then(|s| s.to_str()),
        Some("-h" | "--help")
    ) && args.next().is_none()
    {
        output::print(&format!(
            "{USAGE}\n\n  --ready           Emit {{\"ready\":1}} before accepting requests\n  --idle-seconds N  Stop after N idle seconds (1..3600, default 600)\n  --memory-mib N    Recycle after a reply if resident memory exceeds N MiB (1..65536, default 32)\n\nSend one JSON line at a time, e.g. {{\"args\":[\"read\",\"README.md\"]}}.\nSupported read-only commands: read, find, symbol, json, diff, sql (tables, schema, discover, inspect, profile, SELECT, WITH, VALUES).\nAlso page (without --flow) and shot, both with --session.\nIf a reply contains \"recycle\":true, start a new worker for the next request."
        ), 0);
        return Some(ExitCode::SUCCESS);
    }
    let options = (|| {
        if mode?.to_str()? != "--stdio" {
            return None;
        }
        let mut idle = None;
        let mut memory = None;
        let mut ready = false;
        while let Some(flag) = args.next() {
            if flag == "--ready" && !ready {
                ready = true;
                continue;
            }
            let value = args.next()?.to_str()?.parse::<u64>().ok()?;
            match flag.to_str()? {
                "--idle-seconds" if idle.is_none() && (1..=3600).contains(&value) => {
                    idle = Some(value);
                }
                "--memory-mib" if memory.is_none() && (1..=65536).contains(&value) => {
                    memory = Some(value);
                }
                _ => return None,
            }
        }
        Some((idle.unwrap_or(600), memory.unwrap_or(32), ready))
    })();
    let Some((idle, memory, ready)) = options else {
        output::print(&format!("error: {USAGE}"), 2);
        return Some(ExitCode::from(2));
    };
    // Read from disk on each request. Same-size rewrites can preserve the mtime.
    Some(
        match serve(Duration::from_secs(idle), memory * MIB, ready) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::from(2),
        },
    )
}

enum Frame {
    Request(Vec<u8>),
    Oversize,
}

fn read_frame(input: &mut impl BufRead) -> io::Result<Option<Frame>> {
    let mut line = Vec::new();
    let mut oversize = false;
    loop {
        let chunk = input.fill_buf()?;
        if chunk.is_empty() {
            return Ok(if oversize {
                Some(Frame::Oversize)
            } else if line.is_empty() {
                None
            } else {
                Some(Frame::Request(line))
            });
        }
        let end = chunk.iter().position(|byte| *byte == b'\n');
        let size = end.unwrap_or(chunk.len());
        oversize |= size > MAX_REQUEST - line.len();
        if !oversize {
            line.extend_from_slice(&chunk[..size]);
        }
        input.consume(size + usize::from(end.is_some()));
        if end.is_some() {
            return Ok(Some(if oversize {
                Frame::Oversize
            } else {
                Frame::Request(line)
            }));
        }
    }
}

fn serve(idle: Duration, memory_limit: u64, ready: bool) -> io::Result<()> {
    // Only the reader can block on stdin. The main thread times out between
    // replies and runs each command to completion before accepting the next.
    let (send, receive) = mpsc::sync_channel(0);
    let _reader = thread::Builder::new().spawn(move || {
        let mut input = io::stdin().lock();
        loop {
            let frame = read_frame(&mut input);
            let done = !matches!(&frame, Ok(Some(_)));
            if send.send(frame).is_err() || done {
                break;
            }
        }
    })?;
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    if ready {
        stdout.write_all(b"{\"ready\":1}\n")?;
        stdout.flush()?;
    }
    while let Ok(frame) = receive.recv_timeout(idle) {
        let reply = match frame? {
            Some(Frame::Request(line)) => dispatch(&line),
            Some(Frame::Oversize) => Reply::reject("request exceeds 64 KiB"),
            None => break,
        };
        write!(stdout, "{{\"code\":{},\"stdout\":", reply.code)?;
        serde_json::to_writer(&mut stdout, &reply.stdout)?;
        stdout.write_all(b",\"stderr\":")?;
        serde_json::to_writer(&mut stdout, &reply.stderr)?;
        if reply.rejected {
            stdout.write_all(b",\"rejected\":true")?;
        }
        drop(reply);
        let recycle = resident_bytes().is_some_and(|bytes| bytes > memory_limit);
        if recycle {
            stdout.write_all(b",\"recycle\":true")?;
        }
        stdout.write_all(b"}\n")?;
        stdout.flush()?;
        if recycle {
            break;
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn resident_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let rss = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?;
    rss.split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}

#[cfg(windows)]
fn resident_bytes() -> Option<u64> {
    use windows_sys::Win32::System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    counters.cb = size;
    // The pseudo-handle refers to this process and needs no CloseHandle.
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
    (ok != 0).then_some(counters.WorkingSetSize as u64)
}

#[cfg(target_os = "macos")]
#[allow(deprecated)] // libc exposes the Mach API used by our existing dependency.
fn resident_bytes() -> Option<u64> {
    let mut info: libc::mach_task_basic_info = unsafe { std::mem::zeroed() };
    let mut count = libc::MACH_TASK_BASIC_INFO_COUNT;
    // The flavor and count describe exactly this output buffer, in Mach words.
    let result = unsafe {
        libc::task_info(
            libc::mach_task_self(),
            libc::MACH_TASK_BASIC_INFO,
            std::ptr::addr_of_mut!(info).cast(),
            &mut count,
        )
    };
    (result == 0).then_some(info.resident_size)
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn resident_bytes() -> Option<u64> {
    None
}

fn dispatch(line: &[u8]) -> Reply {
    let Ok(Request { args }) = serde_json::from_slice(line) else {
        return Reply::reject("expected a JSON object with a string array named args");
    };
    if args.iter().any(|arg| arg.contains('\0')) {
        return Reply::reject("arguments must not contain NUL");
    }
    let name = match args.first().map(String::as_str) {
        Some(name @ ("read" | "find" | "symbol" | "diff" | "json" | "sql" | "page" | "shot")) => {
            name
        }
        _ => return Reply::reject("command is not supported by the worker"),
    };
    let mut argv = Vec::with_capacity(args.len() + 1);
    argv.push(std::env::args_os().next().map_or_else(
        || "bykit".to_owned(),
        |arg| arg.to_string_lossy().into_owned(),
    ));
    argv.extend(args.iter().cloned());
    let start = Instant::now();
    let parsed = Cli::read(&argv);
    let allowed = match &parsed {
        Ok(cli) => cli.command.name() == name && allowed_command(&cli.command),
        // Clap can return help or a validation error before constructing a
        // command. Do not echo options belonging to prohibited variants.
        Err(_) => !args
            .iter()
            .skip(1)
            .take_while(|arg| *arg != "--")
            .any(|arg| {
                let flag = arg.split_once('=').map_or(arg.as_str(), |(flag, _)| flag);
                match name {
                    "read" => matches!(flag, "--changes" | "--changes-reset" | "--changes-scope"),
                    "json" => matches!(
                        flag,
                        "--set" | "--delete" | "--set-each" | "--expect-each" | "-"
                    ),
                    _ => false,
                }
            }),
    };
    if !allowed {
        return Reply::reject("command variant is not supported by the worker");
    }
    let mut invocation = governance::Invocation::new(start);
    let (code, stdout, stderr) = output::capture(|| match parsed {
        Ok(cli) => {
            invocation.identify(name, governance::mutating(&cli.command));
            execute(&cli, start, &mut invocation)
        }
        Err(error) => render_parse_error(error, &argv, start, &mut invocation),
    });
    let _ = invocation.finish(code);
    Reply {
        code,
        stdout,
        stderr,
        rejected: false,
    }
}

fn allowed_command(command: &Command) -> bool {
    match command {
        Command::Read(args) => !args.changes,
        Command::Find(_) | Command::Symbol { .. } | Command::Diff(_) => true,
        // The browser of a session outlives this process, as it does a CLI call.
        Command::Page(args) => args.session.is_some() && args.flow.is_none(),
        Command::Shot(args) => args.session.is_some(),
        // PRAGMAs can change process-wide settings during prepare. Restrict the
        // entry point here; sql::run still checks the statement and its tail.
        Command::Sql {
            database,
            query,
            schema,
            discover,
            inspect,
            profile,
            timeout,
        } => {
            timeout.is_none()
                && database != Path::new("-")
                && (*schema
                    || *discover
                    || *inspect
                    || *profile
                    || query.as_deref().is_none_or(|sql| {
                        sql.split_ascii_whitespace().next().is_some_and(|word| {
                            ["SELECT", "WITH", "VALUES"]
                                .iter()
                                .any(|keyword| word.eq_ignore_ascii_case(keyword))
                        })
                    }))
        }
        Command::Json(args) => {
            let stdin = Path::new("-");
            !governance::mutating(command)
                && args.file != stdin
                && args.missing_in.as_deref() != Some(stdin)
                && !args
                    .unused_in
                    .iter()
                    .chain(&args.check_files)
                    .any(|path| path.as_path() == stdin)
                && !(args.check && args.query.as_deref() == Some("-"))
        }
        _ => false,
    }
}
