//! Compact Git history of a repository, file or line range, and grouped blame.
use crate::{failed, input, paging::Body, process, search::plural, Error, Result};
use std::{fmt::Write as _, path::Path};

pub const DEFAULT_LIMIT: usize = 15;

/// One commit as the history lists it.
#[derive(Debug, PartialEq)]
struct Commit {
    hash: String,
    date: String,
    author: String,
    subject: String,
    added: usize,
    removed: usize,
}

/// Consecutive lines that blame gives to one commit.
#[derive(Debug, PartialEq)]
struct Range {
    start: usize,
    end: usize,
    hash: String,
    date: String,
    author: String,
    subject: String,
}

pub fn run(
    path: Option<&Path>,
    lines: Option<&str>,
    limit: usize,
    blame: bool,
    search: Option<&str>,
) -> Result<Body> {
    let range = lines.map(parse_range).transpose()?;
    if limit == 0 {
        return Err(input("--limit must be at least 1"));
    }
    if search == Some("") {
        return Err(input("--search needs text to find"));
    }
    in_repository()?;
    let Some(path) = path else {
        return history(None, None, limit, search);
    };
    let shown = path.to_string_lossy().replace('\\', "/");
    if path.is_dir() {
        return Err(input(format!("{shown} is a directory; give a file")));
    }
    if (blame || range.is_some()) && !path.exists() {
        return Err(input(format!("no such file: {shown}")));
    }
    if blame {
        return blame_summary(&shown, range);
    }
    history(Some(&shown), range, limit, search)
}

/// `A:B`, 1-based and inclusive.
fn parse_range(range: &str) -> Result<(usize, usize)> {
    let (start, end) = range
        .split_once([':', '-', ','])
        .ok_or_else(|| input("--lines expects A:B, e.g. --lines 10:24 (inclusive, 1-based)"))?;
    let start: usize = start
        .trim()
        .parse()
        .map_err(|_| input("invalid --lines start"))?;
    let end: usize = end
        .trim()
        .parse()
        .map_err(|_| input("invalid --lines end"))?;
    if start == 0 || end < start {
        return Err(input("--lines must satisfy 1 <= A <= B"));
    }
    Ok((start, end))
}

fn git(args: &[&str]) -> Result<String> {
    let args: Vec<String> = args.iter().map(|arg| String::from(*arg)).collect();
    Ok(process::git(&args)?.text)
}

fn in_repository() -> Result<()> {
    match git(&["rev-parse", "--is-inside-work-tree"]) {
        Ok(text) if text.trim() == "true" => Ok(()),
        _ => Err(input("not inside a git working tree")),
    }
}

/// Git refusing the file or the range is a usage error: exit 2 with git's own words.
fn usage_error(error: Error) -> Error {
    let message = error.message.to_lowercase();
    let usage = [
        "no such path",
        "has only",
        "there is no path",
        "bad revision",
        "unknown revision",
    ];
    if usage.iter().any(|marker| message.contains(marker)) {
        let text = error.message.lines().find(|line| !line.trim().is_empty());
        let text = text.unwrap_or(&error.message).trim();
        let text = text.strip_prefix("git exit 128: ").unwrap_or(text);
        input(text.strip_prefix("fatal: ").unwrap_or(text))
    } else {
        error
    }
}

const FORMAT: &str = "--format=%x1e%h%x1f%ad%x1f%an%x1f%s";

fn history(
    path: Option<&str>,
    range: Option<(usize, usize)>,
    limit: usize,
    search: Option<&str>,
) -> Result<Body> {
    let count = limit.saturating_add(1).to_string();
    let mut commits = match (path, range) {
        (Some(path), Some((start, end))) => {
            let spec = format!("{start},{end}:{path}");
            let output = git(&[
                "log",
                "--no-color",
                "--no-ext-diff",
                "--no-textconv",
                "--date=short",
                FORMAT,
                "-n",
                &count,
                "-L",
                &spec,
            ])
            .map_err(usage_error)?;
            parse_line_log(&output)
        }
        _ => {
            let mut args = vec![
                "log",
                "--no-color",
                "--no-ext-diff",
                "--no-textconv",
                "--date=short",
                "--numstat",
                FORMAT,
                "-n",
                &count,
            ];
            if path.is_some() {
                args.push("--follow");
            }
            if let Some(search) = search {
                args.extend(["-S", search]);
            }
            args.push("--");
            args.extend(path);
            match git(&args) {
                Ok(output) => parse_numstat_log(&output),
                Err(_)
                    if path.is_none()
                        && git(&[
                            "status",
                            "--porcelain=v2",
                            "--branch",
                            "--untracked-files=no",
                        ])
                        .is_ok_and(|status| {
                            status.lines().next() == Some("# branch.oid (initial)")
                        }) =>
                {
                    Vec::new()
                }
                Err(error) => return Err(error),
            }
        }
    };
    if let Some(path) = path.filter(|path| commits.is_empty() && !Path::new(path).exists()) {
        // A deleted file can have history even when no commit matches the pickaxe.
        let exists = search.is_some()
            && !git(&["log", "--follow", "--format=%h", "-n", "1", "--", path])?
                .trim()
                .is_empty();
        if !exists {
            return Err(input(format!(
                "no such path in the working tree or history: {path}"
            )));
        }
    }
    let more = commits.len() > limit;
    commits.truncate(limit);
    let mut text = String::new();
    for commit in &commits {
        if !text.is_empty() {
            text.push('\n');
        }
        write!(
            text,
            "{} · {} · {} · {} · +{}/-{}",
            commit.hash, commit.date, commit.author, commit.subject, commit.added, commit.removed
        )
        .expect("writing to a String cannot fail");
    }
    let what = match (path, range) {
        (Some(path), Some((start, end))) => format!("{path} lines {start}:{end}"),
        (Some(path), _) => path.to_owned(),
        _ => "repository".into(),
    };
    if commits.is_empty() {
        return Ok(Body::text(format!("0 commits for {what}")));
    }
    let n = commits.len();
    let summary = format!("{} for {what}", plural(n, "commit"));
    if more {
        write!(
            text,
            "
… older commits: --limit {}",
            limit.saturating_mul(2)
        )
        .expect("writing to a String cannot fail");
    }
    Ok(Body {
        text,
        summary: Some(summary),
        total: Some(n),
        ..Default::default()
    })
}

/// The header that `FORMAT` writes after its record separator.
fn header(line: &str) -> Option<Commit> {
    let mut parts = line.splitn(4, '\x1f');
    Some(Commit {
        hash: parts.next()?.trim().to_owned(),
        date: parts.next()?.to_owned(),
        author: parts.next()?.to_owned(),
        subject: parts.next().unwrap_or("").trim_end().to_owned(),
        added: 0,
        removed: 0,
    })
}

/// `git log --numstat` with `FORMAT`: a header, then `added<TAB>removed<TAB>path` rows
/// (`-` for binary files, counted as 0).
fn parse_numstat_log(output: &str) -> Vec<Commit> {
    let mut commits = Vec::new();
    for record in output.split('\x1e').filter(|r| !r.trim().is_empty()) {
        let mut lines = record.lines();
        let Some(mut commit) = lines.next().and_then(header) else {
            continue;
        };
        for row in lines {
            let mut cells = row.splitn(3, '\t');
            let (Some(a), Some(r), Some(_)) = (cells.next(), cells.next(), cells.next()) else {
                continue;
            };
            commit.added += a.parse::<usize>().unwrap_or(0);
            commit.removed += r.parse::<usize>().unwrap_or(0);
        }
        commits.push(commit);
    }
    commits
}

/// `git log -L` with `FORMAT`: a header, then a patch limited to the range. Only lines
/// inside hunks count, so a removed line that starts with `--` is not a file header.
fn parse_line_log(output: &str) -> Vec<Commit> {
    let mut commits = Vec::new();
    for record in output.split('\x1e').filter(|r| !r.trim().is_empty()) {
        let mut lines = record.lines();
        let Some(mut commit) = lines.next().and_then(header) else {
            continue;
        };
        let mut in_hunk = false;
        for line in lines {
            if line.starts_with("diff --git ") {
                in_hunk = false;
            } else if line.starts_with("@@") {
                in_hunk = true;
            } else if in_hunk {
                if line.starts_with('+') {
                    commit.added += 1;
                } else if line.starts_with('-') {
                    commit.removed += 1;
                }
            }
        }
        commits.push(commit);
    }
    commits
}

fn blame_summary(path: &str, range: Option<(usize, usize)>) -> Result<Body> {
    let spec = range.map(|(start, end)| format!("{start},{end}"));
    let mut args = vec!["blame", "--line-porcelain"];
    if let Some(spec) = &spec {
        args.extend(["-L", spec]);
    }
    args.extend(["--", path]);
    let output = git(&args).map_err(usage_error)?;
    let ranges = parse_blame(&output).map_err(failed)?;
    let lines: usize = ranges.iter().map(|r| r.end + 1 - r.start).sum();
    let commits: std::collections::BTreeSet<&str> =
        ranges.iter().map(|r| r.hash.as_str()).collect();
    let mut text = String::new();
    for r in &ranges {
        if !text.is_empty() {
            text.push('\n');
        }
        let lines = if r.start == r.end {
            format!("L{}", r.start)
        } else {
            format!("L{}-L{}", r.start, r.end)
        };
        write!(
            text,
            "{lines}  {}  {}  {}  {}",
            r.hash, r.date, r.author, r.subject
        )
        .expect("writing to a String cannot fail");
    }
    if ranges.is_empty() {
        return Ok(Body::text(format!("0 lines in {path}")));
    }
    Ok(Body {
        text,
        summary: Some(format!(
            "{} from {} over {}",
            plural(ranges.len(), "range"),
            plural(commits.len(), "commit"),
            plural(lines, "line")
        )),
        total: Some(ranges.len()),
        ..Default::default()
    })
}

/// `git blame --line-porcelain`: per line a `SHA ORIG FINAL [N]` header, `key value` rows and
/// the content after a tab. Consecutive final lines of one commit become one range.
fn parse_blame(output: &str) -> std::result::Result<Vec<Range>, String> {
    let mut ranges: Vec<Range> = Vec::new();
    let mut current: Option<(String, usize)> = None;
    let (mut author, mut time, mut tz, mut summary) =
        (String::new(), 0i64, String::from("+0000"), String::new());
    for line in output.lines() {
        if line.starts_with('\t') {
            let Some((sha, number)) = current.take() else {
                return Err("unexpected git blame output".into());
            };
            let uncommitted = sha.bytes().all(|b| b == b'0');
            let hash: String = sha.chars().take(7).collect();
            let (date, author, subject) = if uncommitted {
                ("-".into(), "uncommitted".into(), "(working tree)".into())
            } else {
                (
                    short_date(time, &tz),
                    std::mem::take(&mut author),
                    std::mem::take(&mut summary),
                )
            };
            match ranges.last_mut() {
                Some(last) if last.hash == hash && last.end + 1 == number => last.end = number,
                _ => ranges.push(Range {
                    start: number,
                    end: number,
                    hash,
                    date,
                    author,
                    subject,
                }),
            }
            continue;
        }
        if current.is_none() {
            let mut parts = line.split(' ');
            let sha = parts.next().unwrap_or("");
            if sha.len() >= 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                let number = parts.nth(1).and_then(|n| n.parse().ok()).unwrap_or(0);
                current = Some((sha.to_owned(), number));
                continue;
            }
        }
        if let Some(value) = line.strip_prefix("author ") {
            author = value.to_owned();
        } else if let Some(value) = line.strip_prefix("author-time ") {
            time = value.parse().unwrap_or(0);
        } else if let Some(value) = line.strip_prefix("author-tz ") {
            tz = value.to_owned();
        } else if let Some(value) = line.strip_prefix("summary ") {
            summary = value.to_owned();
        }
    }
    Ok(ranges)
}

/// `YYYY-MM-DD` of a Unix time in the zone `+HHMM` or `-HHMM`.
fn short_date(time: i64, tz: &str) -> String {
    let sign = if tz.starts_with('-') { -1 } else { 1 };
    let digits = tz.trim_start_matches(['+', '-']);
    let hours: i64 = digits.get(..2).and_then(|h| h.parse().ok()).unwrap_or(0);
    let minutes: i64 = digits.get(2..4).and_then(|m| m.parse().ok()).unwrap_or(0);
    let local = time + sign * (hours * 3600 + minutes * 60);
    let (year, month, day) = civil(local.div_euclid(86_400));
    format!("{year:04}-{month:02}-{day:02}")
}

/// The proleptic Gregorian date of a day count since 1970-01-01 (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_parses_and_rejects() {
        assert_eq!(parse_range("10:24").unwrap(), (10, 24));
        assert_eq!(parse_range("3,3").unwrap(), (3, 3));
        for bad in ["", "10", "0:4", "5:4", "a:b", "1:x"] {
            assert_eq!(parse_range(bad).unwrap_err().code, 2, "{bad}");
        }
    }

    #[test]
    fn numstat_sums_rows_and_skips_binary() {
        let out = "\x1eabc1234\x1f2026-11-30\x1fAda\x1fFix it\n\n3\t1\ta.rs\n-\t-\tlogo.png\n\
                   \x1edef5678\x1f2026-11-01\x1fBo\x1fAdd a\n\n10\t0\told.rs => a.rs\n";
        let commits = parse_numstat_log(out);
        assert_eq!(commits.len(), 2);
        assert_eq!(
            commits[0],
            Commit {
                hash: "abc1234".into(),
                date: "2026-11-30".into(),
                author: "Ada".into(),
                subject: "Fix it".into(),
                added: 3,
                removed: 1,
            }
        );
        assert_eq!((commits[1].added, commits[1].removed), (10, 0));
    }

    #[test]
    fn line_log_counts_only_hunk_lines() {
        let out =
            "\x1eabc1234\x1f2026-11-30\x1fAda\x1fEdit\n\ndiff --git a/a b/a\n--- a/a\n+++ b/a\n\
                   @@ -2,2 +2,2 @@\n ctx\n--- removed dashes\n+added\n";
        let commits = parse_line_log(out);
        assert_eq!((commits[0].added, commits[0].removed), (1, 1));
    }

    #[test]
    fn blame_groups_consecutive_lines() {
        let a = "a".repeat(40);
        let b = "b".repeat(40);
        let block = |sha: &str, n: usize, who: &str, subject: &str| {
            format!(
                "{sha} {n} {n} 1\nauthor {who}\nauthor-mail <x>\nauthor-time 1764460800\n\
                 author-tz +0000\nsummary {subject}\nfilename f\n\tline {n}\n"
            )
        };
        let out = [
            block(&a, 1, "Ada", "First"),
            block(&a, 2, "Ada", "First"),
            block(&b, 3, "Bo", "Second"),
            block(&a, 4, "Ada", "First"),
        ]
        .concat();
        let ranges = parse_blame(&out).unwrap();
        assert_eq!(ranges.len(), 3);
        assert_eq!((ranges[0].start, ranges[0].end), (1, 2));
        assert_eq!(ranges[0].hash, "aaaaaaa");
        assert_eq!(ranges[0].date, "2025-11-30");
        assert_eq!(ranges[1].author, "Bo");
        assert_eq!((ranges[2].start, ranges[2].end), (4, 4));
    }

    #[test]
    fn blame_marks_uncommitted_lines() {
        let zero = "0".repeat(40);
        let out = format!(
            "{zero} 1 1 1\nauthor Not Committed Yet\nauthor-time 0\nauthor-tz +0000\n\
             summary Version of f from f\nfilename f\n\tnew\n"
        );
        let ranges = parse_blame(&out).unwrap();
        assert_eq!(ranges[0].author, "uncommitted");
        assert_eq!(ranges[0].date, "-");
    }

    #[test]
    fn dates_follow_the_time_zone() {
        assert_eq!(short_date(0, "+0000"), "1970-01-01");
        assert_eq!(short_date(0, "-0100"), "1969-12-31");
        // 2026-11-30T23:30:00Z is already December 1 in +0100.
        assert_eq!(short_date(1_796_081_400, "+0000"), "2026-11-30");
        assert_eq!(short_date(1_796_081_400, "+0100"), "2026-12-01");
        assert_eq!(civil(11_016), (2000, 2, 29));
    }
}
