use super::*;

/// Formats `(file, loc, body)` diagnostics grouped by consecutive file path, making paths
/// inside the current working directory relative. Returns `(lines, unchanged)` where
/// `unchanged` is false if any line was clipped or masked.
fn format_grouped(diags: &[(String, String, String)]) -> (Vec<String>, bool) {
    let cwd = std::env::current_dir().ok();
    let mut out: Vec<String> = Vec::with_capacity(diags.len());
    let mut unchanged = true;
    for (index, (file, loc, body)) in diags.iter().enumerate() {
        let rel = cwd
            .as_deref()
            .map_or_else(|| file.clone(), |base| relative_to(file, base));
        let first = index == 0 || diags[index - 1].0 != *file;
        let alone = first && diags.get(index + 1).is_none_or(|next| next.0 != *file);
        if alone {
            let full = if loc.is_empty() {
                format!("{rel} {body}")
            } else {
                format!("{rel}:{loc} {body}")
            };
            let row = clip(&full, LINE_CLIP);
            unchanged &= row == full;
            out.push(row);
        } else {
            let full = if loc.is_empty() {
                body.clone()
            } else {
                format!("{loc} {body}")
            };
            let row = clip(&full, LINE_CLIP);
            unchanged &= row == full;
            if first {
                out.push(format!("{rel}\n  {row}"));
            } else {
                out.push(format!("  {row}"));
            }
        }
    }
    (out, unchanged)
}

// ---------------------------------------------------------------------------- ruff

/// `ruff check` in either concise (`path:line:col: CODE msg`) or default/full
/// (`CODE msg` + ` --> path:line:col` + code frame) format, plus `All checks passed!`.
/// Requires the `Found N error(s)...` footer (or `All checks passed!`), matching diagnostic
/// count, an exit code that agrees and no stray lines anywhere in the log.
pub(super) fn ruff(lines: &[&str], code: i32, limit: usize) -> Option<(String, bool)> {
    static FOUND: OnceLock<Regex> = OnceLock::new();
    static FIXABLE: OnceLock<Regex> = OnceLock::new();
    static CONCISE: OnceLock<Regex> = OnceLock::new();
    static FULL_HEAD: OnceLock<Regex> = OnceLock::new();
    static ARROW: OnceLock<Regex> = OnceLock::new();
    static GUTTER: OnceLock<Regex> = OnceLock::new();
    static HELP: OnceLock<Regex> = OnceLock::new();
    if !lines
        .iter()
        .any(|l| *l == "All checks passed!" || l.starts_with("Found "))
    {
        return None;
    }
    let found_re = FOUND.get_or_init(|| {
        Regex::new(r"^Found (\d+) errors?(?: \((\d+) fixed, (\d+) remaining\))?\.$")
            .expect("ruff found")
    });
    let fixable_re = FIXABLE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\[\*\] \d+ fixable with the `--fix` option|No fixes available)",
            r"(?: \(\d+ hidden fix(?:es)? can be enabled with the `--unsafe-fixes` option\))?\.$",
        ))
        .expect("ruff fixable")
    });
    let concise_re = CONCISE.get_or_init(|| {
        Regex::new(
            r"^(.+?):(\d+):(\d+): ([A-Z]{1,6}\d{3,4}|invalid-syntax|SyntaxError)(?::\s+|\s+)(\[\*\] )?(.+)$",
        )
        .expect("ruff concise")
    });
    let full_head_re = FULL_HEAD.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:(?:error|warning)\[([A-Z]{1,6}\d{3,4}|invalid-syntax)\]:\s+",
            r"|([A-Z]{1,6}\d{3,4}|invalid-syntax|SyntaxError)(?::\s+|\s+))(\[\*\] )?(.+)$",
        ))
        .expect("ruff full head")
    });
    let arrow_re = ARROW
        .get_or_init(|| Regex::new(r"^\s+--> (.+?):(\d+)(?::(\d+))?$").expect("ruff location"));
    let gutter_re = GUTTER.get_or_init(|| {
        Regex::new(r"^(?:\s*\d*\s*\|.*|\s*\.\.\.\s*|\s*(?:=\s*)?(?:help|note|info): .*)$")
            .expect("ruff gutter")
    });
    let help_re = HELP.get_or_init(|| {
        Regex::new(r"^\s*(?:=\s*)?(?:help|note|info): .*$").expect("ruff help line")
    });

    let mut diags: Vec<(String, String, String)> = Vec::new();
    let mut pending_full: Option<(String, String)> = None;
    let mut in_frame = false;
    let mut saw_concise = false;
    let mut saw_full = false;
    let mut dropped_marker = false;
    let mut found_remaining: Option<usize> = None;
    let mut saw_passed = false;
    let mut totals: Vec<String> = Vec::new();

    for line in lines {
        if line.trim().is_empty() {
            if pending_full.is_some() {
                return None;
            }
            in_frame = false;
            continue;
        }
        if let Some((rule, msg)) = pending_full.take() {
            let c = arrow_re.captures(line)?;
            let loc = match c.get(3) {
                Some(col) => format!("{}:{}", &c[2], col.as_str()),
                None => c[2].to_owned(),
            };
            diags.push((c[1].to_owned(), loc, format!("{rule} {msg}")));
            saw_full = true;
            in_frame = true;
            continue;
        }
        if *line == "All checks passed!" {
            if saw_passed || !diags.is_empty() {
                return None;
            }
            saw_passed = true;
            in_frame = false;
            totals.push((*line).to_owned());
            continue;
        }
        if let Some(c) = found_re.captures(line) {
            if found_remaining.is_some() || saw_passed {
                return None;
            }
            let remaining = match c.get(3) {
                Some(m) => m.as_str().parse().ok()?,
                None => c[1].parse().ok()?,
            };
            found_remaining = Some(remaining);
            in_frame = false;
            totals.push((*line).to_owned());
            continue;
        }
        if fixable_re.is_match(line) {
            found_remaining?;
            totals.push((*line).to_owned());
            continue;
        }
        if found_remaining.is_some() || saw_passed {
            return None;
        }
        if in_frame && gutter_re.is_match(line) {
            continue;
        }
        if saw_full && !diags.is_empty() && help_re.is_match(line) {
            continue;
        }
        in_frame = false;
        if let Some(c) = concise_re.captures(line) {
            if saw_full {
                return None;
            }
            saw_concise = true;
            dropped_marker |= c.get(5).is_some();
            diags.push((
                c[1].to_owned(),
                format!("{}:{}", &c[2], &c[3]),
                format!("{} {}", &c[4], c[6].trim()),
            ));
            continue;
        }
        if let Some(c) = full_head_re.captures(line) {
            if saw_concise {
                return None;
            }
            let rule = c.get(1).or_else(|| c.get(2))?.as_str().to_owned();
            dropped_marker |= c.get(3).is_some();
            pending_full = Some((rule, c[4].trim().to_owned()));
            continue;
        }
        return None;
    }

    if pending_full.is_some() {
        return None;
    }
    if saw_passed {
        if code != 0 || !diags.is_empty() || found_remaining.is_some_and(|n| n != 0) {
            return None;
        }
        return Some((totals.join("\n") + "\n", true));
    }
    let expected = found_remaining?;
    if expected == 0 {
        return (code == 0 && diags.is_empty()).then(|| (totals.join("\n") + "\n", true));
    }
    if code == 0 || diags.len() != expected {
        return None;
    }
    let (failures, unchanged) = format_grouped(&diags);
    let (text, all) = assemble_all(failures, &totals, limit, "error");
    Some((text, all && unchanged && !saw_full && !dropped_marker))
}

// ---------------------------------------------------------------------------- mypy

/// `mypy` (plain or `--pretty`): `path:line(:col)?: error: msg  [code]` diagnostics and
/// `Found N error(s) in M file(s) (checked K source file(s))` or
/// `Success: no issues found in N source file(s)`. Error and file counts must match the
/// footer, the exit code must agree and no unknown lines may appear.
pub(super) fn mypy(lines: &[&str], code: i32, limit: usize) -> Option<(String, bool)> {
    static SUCCESS: OnceLock<Regex> = OnceLock::new();
    static FOUND: OnceLock<Regex> = OnceLock::new();
    static DIAG: OnceLock<Regex> = OnceLock::new();
    static CARET: OnceLock<Regex> = OnceLock::new();
    if !lines
        .iter()
        .any(|l| l.starts_with("Success: no issues found in ") || l.starts_with("Found "))
    {
        return None;
    }
    let success_re = SUCCESS.get_or_init(|| {
        Regex::new(r"^Success: no issues found in \d+ source files?$").expect("mypy success")
    });
    let found_re = FOUND.get_or_init(|| {
        Regex::new(
            r"^Found (\d+) errors? in (\d+) files? \((?:checked \d+ source files?|errors prevented further checking)\)$",
        )
        .expect("mypy found")
    });
    let diag_re = DIAG.get_or_init(|| {
        Regex::new(r"^(.+?)(?::(\d+)(?::(\d+)(?::\d+:\d+)?)?)?: (error|note): (.*)$")
            .expect("mypy diagnostic")
    });
    let caret_re = CARET.get_or_init(|| Regex::new(r"^\s+\^~*$").expect("mypy caret"));

    let mut success_line: Option<&str> = None;
    let mut footer: Option<(usize, usize, String)> = None;
    let mut diags: Vec<(String, String, String)> = Vec::new();
    let mut error_files: HashSet<String> = HashSet::new();
    let mut saw_diag = false;
    let mut omitted_extra = false;

    for (i, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if success_line.is_some() || footer.is_some() {
            return None;
        }
        if success_re.is_match(line) {
            if saw_diag {
                return None;
            }
            success_line = Some(line);
            continue;
        }
        if let Some(c) = found_re.captures(line) {
            footer = Some((c[1].parse().ok()?, c[2].parse().ok()?, (*line).to_owned()));
            continue;
        }
        if let Some(c) = diag_re.captures(line) {
            saw_diag = true;
            if &c[4] == "error" {
                let file = c[1].to_owned();
                let loc = match (c.get(2), c.get(3)) {
                    (Some(l), Some(col)) => format!("{}:{}", l.as_str(), col.as_str()),
                    (Some(l), None) => l.as_str().to_owned(),
                    _ => String::new(),
                };
                let raw_msg = c[5].trim();
                let clean_msg = match raw_msg.rsplit_once("  [") {
                    Some((body, tag)) if tag.ends_with(']') && !tag.contains(' ') => {
                        format!("{body} [{tag}")
                    }
                    _ => raw_msg.to_owned(),
                };
                error_files.insert(file.clone());
                diags.push((file, loc, clean_msg));
            } else {
                omitted_extra = true;
            }
            continue;
        }
        if saw_diag
            && line.starts_with("    ")
            && (caret_re.is_match(line)
                || lines.get(i + 1).is_some_and(|next| caret_re.is_match(next)))
        {
            omitted_extra = true;
            continue;
        }
        return None;
    }

    if let Some(ok) = success_line {
        return (code == 0).then(|| (format!("{ok}\n"), true));
    }
    let (want_errors, want_files, footer_line) = footer?;
    if code == 0
        || want_errors == 0
        || diags.len() != want_errors
        || error_files.len() != want_files
    {
        return None;
    }
    let (failures, unchanged) = format_grouped(&diags);
    let (text, all) = assemble_all(failures, &[footer_line], limit, "error");
    Some((text, all && unchanged && !omitted_extra))
}

// ---------------------------------------------------------------------------- pyright

/// `pyright` and `basedpyright`: file header line, indented `  path:line:col - severity: msg`
/// diagnostics (with optional four-space continuations) and
/// `N error(s), M warning(s), K information(s)|note(s)`. Every severity count must match
/// the footer, the exit code must agree with the error count and no unknown lines may appear.
pub(super) fn pyright(lines: &[&str], code: i32, limit: usize) -> Option<(String, bool)> {
    static FOOTER: OnceLock<Regex> = OnceLock::new();
    static DIAG: OnceLock<Regex> = OnceLock::new();
    static STARTUP: OnceLock<Regex> = OnceLock::new();
    static FOREIGN: OnceLock<Regex> = OnceLock::new();
    if !lines
        .iter()
        .any(|l| l.contains(" error") && l.contains(" warning"))
    {
        return None;
    }
    let footer_re = FOOTER.get_or_init(|| {
        Regex::new(r"^(\d+) errors?, (\d+) warnings?, (\d+) (?:informations?|notes?)$")
            .expect("pyright footer")
    });
    let diag_re = DIAG.get_or_init(|| {
        Regex::new(r"^  (.+?):(\d+):(\d+) - (error|warning|information|note): (.*)$")
            .expect("pyright diagnostic")
    });
    let startup_re = STARTUP.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:No configuration file found\.|Loading .+ file at ",
            r"|pyproject\.toml file found at |pyrightconfig\.json file found at ",
            r"|Assuming Python (?:version|platform) |Auto-excluding ",
            r"|Searching for source files|Found \d+ source files?$)",
        ))
        .expect("pyright startup")
    });
    let foreign_re = FOREIGN.get_or_init(|| {
        Regex::new(r"(?i)^(?:\w+\.)*\w*(?:error|exception)\b|^(?:fatal|panic|warning|traceback)\b")
            .expect("pyright foreign")
    });

    // (file, "line:col", severity, message parts)
    let mut raw_diags: Vec<(String, String, String, Vec<String>)> = Vec::new();
    let mut header: Option<&str> = None;
    let mut rows_in_header = 0usize;
    let mut in_diag = false;
    let mut had_startup = false;
    let mut counts = [0usize; 3];
    let mut footer: Option<([usize; 3], String)> = None;

    for line in lines {
        if line.trim().is_empty() {
            in_diag = false;
            continue;
        }
        if footer.is_some() {
            return None;
        }
        if let Some(c) = footer_re.captures(line) {
            if header.is_some() && rows_in_header == 0 {
                return None;
            }
            footer = Some((
                [c[1].parse().ok()?, c[2].parse().ok()?, c[3].parse().ok()?],
                (*line).to_owned(),
            ));
            in_diag = false;
            continue;
        }
        if line.starts_with("    ") {
            if !in_diag {
                return None;
            }
            let text = line.trim();
            if text.starts_with("at ") || foreign_re.is_match(text) {
                return None;
            }
            let parts = &mut raw_diags.last_mut()?.3;
            if parts.len() > MAX_CONTINUATIONS {
                return None;
            }
            parts.push(text.to_owned());
            continue;
        }
        if let Some(c) = diag_re.captures(line) {
            let file = &c[1];
            if header.is_some_and(|open| open != file) {
                return None;
            }
            let sev = &c[4];
            let slot = match sev {
                "error" => 0,
                "warning" => 1,
                _ => 2,
            };
            counts[slot] += 1;
            raw_diags.push((
                file.to_owned(),
                format!("{}:{}", &c[2], &c[3]),
                sev.to_owned(),
                vec![c[5].trim().to_owned()],
            ));
            rows_in_header += 1;
            in_diag = true;
            continue;
        }
        if raw_diags.is_empty() && header.is_none() && startup_re.is_match(line) {
            had_startup = true;
            continue;
        }
        if !line.starts_with(' ') && !line.starts_with('\t') {
            if header.is_some() && rows_in_header == 0 {
                return None;
            }
            header = Some(line);
            rows_in_header = 0;
            in_diag = false;
            continue;
        }
        return None;
    }

    let (want, footer_line) = footer?;
    if (header.is_some() && rows_in_header == 0) || counts != want || (want[0] > 0) == (code == 0) {
        return None;
    }
    if want == [0, 0, 0] {
        return raw_diags
            .is_empty()
            .then(|| (format!("{footer_line}\n"), !had_startup));
    }
    let diags: Vec<(String, String, String)> = raw_diags
        .into_iter()
        .map(|(file, loc, sev, parts)| (file, loc, format!("{sev} {}", parts.join(" | "))))
        .collect();
    let (failures, unchanged) = format_grouped(&diags);
    let (text, all) = assemble_all(failures, &[footer_line], limit, "diagnostic");
    Some((text, all && unchanged && !had_startup))
}
