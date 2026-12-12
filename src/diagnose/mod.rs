use crate::{
    governance::Invocation,
    input,
    paging::{Body, Opts},
    process::hit_tier,
    runners::strip_ansi,
};
use regex::{Captures, Regex};
use std::{collections::HashMap, fmt::Write as _, io::Read, path::Path, sync::LazyLock};

mod source;

const LOG_BYTES: u64 = 8 * 1024 * 1024;
const LOG_LINE_BYTES: usize = 16 * 1024;
const MAX_LOCATIONS: usize = 24;
const MAX_UNLOCATED: usize = 8;
const MAX_FRAMES: usize = 6;

pub(crate) fn run(
    log: &Path,
    root: &Path,
    opts: &Opts,
    invocation: &mut Invocation,
) -> crate::Result<Body> {
    invocation.check_paths([log])?;
    let log = source::open_log(log)
        .map_err(|err| input(format!("cannot open log {}: {err}", log.display())))?;
    let root = source::Root::open(root)
        .map_err(|err| input(format!("cannot open source root {}: {err}", root.display())))?;
    let mut bytes = Vec::new();
    log.take(LOG_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.contains(&0) {
        return Err(input("diagnose needs a text log without NUL bytes"));
    }
    let mut report = Report::default();
    let mut section = Section::default();
    let log_limited = bytes.len() as u64 > LOG_BYTES;
    let scan = &bytes[..bytes.len().min(LOG_BYTES as usize)];
    let scan = scan.strip_prefix(b"\xef\xbb\xbf").unwrap_or(scan);
    let mut skipped_line = false;
    for line in scan.split_inclusive(|&byte| byte == b'\n') {
        if line.len() > LOG_LINE_BYTES || (log_limited && !line.ends_with(b"\n")) {
            skipped_line = true;
            report.finish(std::mem::take(&mut section), &root);
            continue;
        }
        let text = String::from_utf8_lossy(line);
        let plain = strip_ansi(&text);
        for line in plain.trim_end_matches(['\n', '\r']).split('\r') {
            parse(line.trim(), &mut section, &mut report, &root);
        }
    }
    report.finish(section, &root);
    let limits = [
        log_limited.then_some("log scan stopped at 8 MiB"),
        skipped_line.then_some("oversized or incomplete log lines skipped"),
        report.limited.then_some("diagnostic limit reached"),
    ];
    let mut body = report.render(&root, invocation);
    let note = limits.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    if !note.is_empty() {
        if opts.all {
            if let Some(summary) = &mut body.summary {
                let _ = write!(summary, " · {note}");
            }
            body.summary_first = true;
        }
        body.partial = Some(note);
    }
    Ok(body)
}

static COLON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?P<path>.+?):(?P<line>[0-9]+)(?::(?P<col>[0-9]+))?(?:\s*(?:[-–]\s+|:\s*)(?P<message>.*))?$",
    )
    .expect("colon location")
});
static TYPESCRIPT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<path>.+?)\((?P<line>[0-9]+),\s*(?P<col>[0-9]+)\):\s*(?P<message>.+)$")
        .expect("TypeScript location")
});
static PYTHON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^File "(?P<path>[^"]+)", line (?P<line>[0-9]+)(?:, in .*)?$"#)
        .expect("Python frame")
});
static FAILURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?i:error(?:\[[^\]]+\]| TS[0-9]+)?|(?:[a-z_]\w*\.)*[a-z_]\w*(?:error|exception)|fatal(?: error)?|exception)(?::|$)|^(?:FAIL(?:ED)?\s|●\s|✘\s+\[ERROR\])",
    )
    .expect("failure heading")
});

#[derive(Clone, PartialEq, Eq, Hash)]
struct Location {
    path: String,
    line: usize,
    column: Option<usize>,
}

impl Location {
    fn parse(captures: &Captures<'_>) -> Option<Self> {
        let path = captures.name("path")?.as_str().trim_matches('"');
        let line = captures.name("line")?.as_str().parse().ok()?;
        let column = match captures.name("col") {
            Some(column) => Some(column.as_str().parse().ok()?),
            None => None,
        };
        (line != 0 && column != Some(0)).then(|| Self {
            path: path.replace('\\', "/"),
            line,
            column,
        })
    }
}

#[derive(Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Plain,
    Label,
    Warning,
    Panic,
    Traceback,
    Pytest,
}

#[derive(Default)]
struct Section {
    kind: Kind,
    message: String,
    locations: Vec<Location>,
}

impl Section {
    fn add(&mut self, at: Location, report: &mut Report) {
        if self.locations.contains(&at) {
            return;
        }
        if self.locations.len() == MAX_FRAMES {
            report.limited = true;
            if self.kind != Kind::Traceback {
                return;
            }
            // Python prints the innermost frame last.
            self.locations.remove(0);
        }
        self.locations.push(at);
    }
}

fn parse(line: &str, section: &mut Section, report: &mut Report, root: &source::Root) {
    let begin = |section: &mut Section, report: &mut Report, kind, message: &str| {
        report.finish(std::mem::take(section), root);
        section.kind = kind;
        section.message = display(message, 240);
    };
    if line.is_empty() {
        return;
    }
    if line.starts_with("warning:") || line.starts_with("warning[") {
        begin(section, report, Kind::Warning, "");
        return;
    }
    if line.starts_with("Traceback (most recent call last):") {
        begin(section, report, Kind::Traceback, "");
        return;
    }
    if (line.starts_with("____") && line.ends_with("____"))
        || (line.starts_with("====") && line.ends_with("===="))
        || (line.starts_with("---- ") && line.ends_with(" ----"))
    {
        report.finish(std::mem::take(section), root);
        return;
    }
    if let Some((thread, location)) = line.split_once(" panicked at ") {
        if thread.starts_with("thread ") {
            // Older Rust puts a quoted panic message before the location.
            let older = location
                .strip_prefix('\'')
                .and_then(|text| text.rsplit_once("', "));
            let location = older.map_or(location, |(_, location)| location);
            let at = COLON.captures(location).as_ref().and_then(Location::parse);
            let (kind, message) = match (older, at.is_some()) {
                (Some((message, _)), true) => (Kind::Plain, message),
                (None, true) => (Kind::Panic, &line[..thread.len() + " panicked".len()]),
                (_, false) => (Kind::Plain, line),
            };
            begin(section, report, kind, message);
            if let Some(at) = at {
                section.add(at, report);
            }
            return;
        }
    }
    if let Some(rest) = line
        .strip_prefix("-->")
        .or_else(|| line.strip_prefix(":::"))
    {
        if section.kind != Kind::Warning {
            if let Some(at) = COLON
                .captures(rest.trim())
                .as_ref()
                .and_then(Location::parse)
            {
                section.add(at, report);
            }
        }
        return;
    }
    if let Some(found) = PYTHON.captures(line) {
        if section.kind != Kind::Traceback || !section.message.is_empty() {
            let previous = std::mem::take(section);
            report.finish(previous, root);
            section.kind = Kind::Traceback;
        }
        if let Some(at) = Location::parse(&found) {
            section.add(at, report);
        }
        return;
    }
    if let Some(rest) = line.strip_prefix("at ").or_else(|| line.strip_prefix("❯ ")) {
        let location = rest
            .strip_suffix(')')
            .and_then(|text| text.split_once(" (").map(|(_, at)| at))
            .unwrap_or(rest);
        if let Some(at) = COLON.captures(location).as_ref().and_then(Location::parse) {
            if section.kind == Kind::Warning {
                *section = Section::default();
            }
            section.add(at, report);
            return;
        }
    }
    if let Some(found) = TYPESCRIPT.captures(line).or_else(|| COLON.captures(line)) {
        let message = found.name("message").map_or("", |found| found.as_str());
        let path = &found["path"];
        // Require a file-like path to avoid treating status lines and times as locations.
        if !path.contains(['<', '>', '|']) && path.contains(['.', '/', '\\']) {
            if FAILURE.is_match(message) || hit_tier(message) == Some(0) {
                let at = Location::parse(&found);
                if section.kind == Kind::Pytest
                    && at.as_ref().is_some_and(|at| at.column.is_none())
                    && path.ends_with(".py")
                {
                    if section.message.is_empty() {
                        section.message = display(message, 240);
                    }
                    if let Some(at) = at {
                        section.add(at, report);
                    }
                    report.finish(std::mem::take(section), root);
                    return;
                }
                begin(section, report, Kind::Plain, message);
                if let Some(at) = at {
                    section.add(at, report);
                }
                return;
            }
            if message.is_empty() && (!section.message.is_empty() || found.name("col").is_some()) {
                if let Some(at) = Location::parse(&found) {
                    section.add(at, report);
                    return;
                }
            }
        }
    }
    if let Some(detail) = line
        .strip_prefix('E')
        .filter(|rest| rest.starts_with(char::is_whitespace))
    {
        let detail = detail.trim();
        if section.kind != Kind::Pytest {
            begin(section, report, Kind::Pytest, detail);
        } else if section.message.is_empty() || FAILURE.is_match(detail) {
            section.message = display(detail, 240);
        }
        return;
    }
    if section.kind == Kind::Panic {
        if !line.starts_with("note:") && line != "stack backtrace:" {
            // Preserve the logger's assertion/panic message at the front of the headline.
            section.message = display(&format!("{line} · {}", section.message), 240);
        }
        section.kind = Kind::Plain;
        return;
    }
    if FAILURE.is_match(line) {
        match section.kind {
            Kind::Traceback if section.message.is_empty() => {
                section.message = display(line, 240);
            }
            Kind::Label if section.locations.is_empty() => {
                section.message = display(&format!("{line} · {}", section.message), 240);
                section.kind = Kind::Plain;
            }
            _ => {
                let kind = if line.starts_with("FAIL ") || line.starts_with("● ") {
                    Kind::Label
                } else {
                    Kind::Plain
                };
                begin(section, report, kind, line);
            }
        }
    } else if hit_tier(line) == Some(0) {
        begin(section, report, Kind::Plain, line);
    }
}

#[derive(Default)]
struct Report {
    located: Vec<(Location, String)>,
    seen: HashMap<Location, usize>,
    unlocated: Vec<String>,
    limited: bool,
}

impl Report {
    fn finish(&mut self, section: Section, root: &source::Root) {
        if section.locations.is_empty() {
            if !section.message.is_empty() && !self.unlocated.contains(&section.message) {
                if self.unlocated.len() == MAX_UNLOCATED {
                    self.limited = true;
                } else {
                    self.unlocated.push(section.message);
                }
            }
            return;
        }
        for mut at in section.locations {
            if let Some(relative) = root.relative(&at.path) {
                at.path = relative;
            }
            if let Some(&index) = self.seen.get(&at) {
                if self.located[index].1.is_empty() {
                    self.located[index].1.clone_from(&section.message);
                }
                continue;
            }
            if self.located.len() == MAX_LOCATIONS {
                self.limited = true;
                break;
            }
            self.seen.insert(at.clone(), self.located.len());
            self.located.push((at, section.message.clone()));
        }
    }

    fn render(self, root: &source::Root, invocation: &mut Invocation) -> Body {
        let mut body = Body::default();
        let mut rows = Vec::new();
        let mut sources = HashMap::new();
        for (at, message) in &self.located {
            let mut head = format!("{}:{}", display(&at.path, 240), at.line);
            if let Some(column) = at.column {
                let _ = write!(head, ":{column}");
            }
            if !message.is_empty() {
                let _ = write!(head, " · {message}");
            }
            body.units.push(rows.len());
            body.heads.insert(head.clone());
            rows.push(head);
            let source = sources
                .entry(&at.path)
                .or_insert_with(|| root.read(&at.path, invocation));
            match source.as_ref() {
                Some(text) => {
                    if !text.excerpt(at.line, &mut rows) {
                        rows.push("  Source unavailable at reported line".into());
                    }
                }
                None => rows.push("  Source unavailable".into()),
            }
        }
        for message in &self.unlocated {
            body.units.push(rows.len());
            rows.push(format!("No source location · {message}"));
        }
        if rows.is_empty() {
            rows.push("No recognized failure diagnostics or source locations".into());
        }
        body.text = rows.join("\n");
        body.total = Some(self.located.len() + self.unlocated.len());
        body.summary = Some(format!(
            "{} located · {} unlocated",
            self.located.len(),
            self.unlocated.len(),
        ));
        body
    }
}

fn display(text: &str, max: usize) -> String {
    let mut chars = text.chars().filter(|&c| {
        c == '\t'
            || (!c.is_control() && !matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
    });
    let mut shown: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        shown.pop();
        shown.push('…');
    }
    shown
}
