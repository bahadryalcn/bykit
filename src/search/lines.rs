//! The line search behind `find PATTERN -` (text from a pipe), `-v` and `-o`. The fast
//! search has none of these: they need every line, or each match on its own.
use super::{
    any_of, clip_around, is_missing, not_a_regex, walk_plan, Query, RegexBuilder, Skipped,
    WalkPlan, NOT_SEARCHED,
};
use crate::{files::display, input, paging::Body, Result};
use std::{
    collections::BTreeSet,
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Instant,
};

/// What a line search shows in place of each matching line.
#[derive(Clone, Copy, Default)]
pub struct Shown {
    /// The lines without a match.
    pub inverted: bool,
    /// Only the matched text, each match on its own line.
    pub matches: bool,
}

/// Whether the one given path is `-`, and no file has that name.
pub fn from_stdin(paths: &[PathBuf]) -> bool {
    matches!(paths, [only] if only.as_os_str() == "-" && !only.exists())
}

pub fn search(query: &Query, patterns: &[String], shown: Shown) -> Result<Body> {
    if from_stdin(query.paths) {
        let mut bytes = Vec::new();
        std::io::stdin().lock().read_to_end(&mut bytes)?;
        let text = String::from_utf8_lossy(&bytes);
        if !query.count || patterns.len() < 2 {
            let mut found = Found::new(query, patterns, shown)?;
            found.add(None, &text);
            return Ok(found.body(None));
        }
        let mut all = Vec::new();
        for pattern in patterns {
            let mut found = Found::new(query, std::slice::from_ref(pattern), shown)?;
            found.add(None, &text);
            all.push(found);
        }
        return Ok(totals(patterns, &all, None));
    }
    // As for a pipe: a total for each of several patterns.
    let each = query.count && patterns.len() > 1;
    let mut outs = if each {
        patterns
            .iter()
            .map(|pattern| Found::new(query, std::slice::from_ref(pattern), shown))
            .collect::<Result<Vec<_>>>()?
    } else {
        vec![Found::new(query, patterns, shown)?]
    };
    let (missing, paths): (Vec<PathBuf>, Vec<PathBuf>) = query
        .paths
        .iter()
        .cloned()
        .partition(|path| is_missing(path));
    // Every path missing is the error of the walk itself.
    let paths = if paths.is_empty() {
        query.paths
    } else {
        &paths
    };
    let mut plan = WalkPlan::new(paths, query.globs, query.types)?;
    plan.scope = query.scope;
    let skipped = Mutex::new(Skipped::default());
    let files = walk_plan(&plan, Some(&skipped), Some(&skipped), 8)?;
    let mut skipped = skipped.into_inner().unwrap();
    let started = Instant::now();
    let mut partial = Vec::new();
    if !missing.is_empty() && missing.len() < query.paths.len() {
        let names: Vec<String> = missing.iter().map(|path| display(path)).collect();
        partial.push(format!("{NOT_SEARCHED}{}", names.join(", ")));
    }
    for file in files {
        if query
            .deadline
            .is_some_and(|limit| started.elapsed() > limit)
        {
            partial.push(super::stopped(query.deadline));
            break;
        }
        match std::fs::read(&file) {
            Ok(bytes) => {
                // UTF-16 with its mark is text, as in the fast search.
                let text = match crate::files::decoded_source(&file, &bytes) {
                    Ok(text) => text,
                    Err(_) => String::from_utf8_lossy(&bytes),
                };
                // As everywhere: a file with a NUL byte is no text.
                if !text.contains('\0') {
                    for out in &mut outs {
                        out.add(Some(&file), &text);
                    }
                }
            }
            Err(error) => skipped.add_path(&file, error),
        }
    }
    partial.extend(skipped.note());
    let partial = (!partial.is_empty()).then(|| partial.join("; "));
    if each {
        return Ok(totals(patterns, &outs, partial));
    }
    Ok(outs.remove(0).body(partial))
}

/// `PATTERN: TOTAL` for each pattern.
fn totals(patterns: &[String], found: &[Found], partial: Option<String>) -> Body {
    let lines: Vec<String> = patterns
        .iter()
        .zip(found)
        .map(|(pattern, found)| format!("{pattern}: {}", found.total))
        .collect();
    Body {
        total: Some(found.iter().map(|found| found.total).sum()),
        partial,
        ..Body::text(lines.join("\n"))
    }
}

fn compiled(pattern: &str, ignore_case: bool, literal: bool) -> Result<regex::Regex> {
    let text = if literal || not_a_regex(pattern) {
        regex::escape(pattern)
    } else {
        pattern.to_owned()
    };
    RegexBuilder::new(&text)
        .case_insensitive(ignore_case)
        .build()
        .map_err(|e| input(e.to_string()))
}

/// The first line of `file` with a match, as `FILE:LINE: text`: a count with it shows what the
/// pattern found, so nobody has to search again to see that.
pub fn example(pattern: &str, ignore_case: bool, literal: bool, file: &Path) -> Option<String> {
    /// A longer part of the line says no more.
    const CHARS: usize = 80;
    let regex = compiled(pattern, ignore_case, literal).ok()?;
    let bytes = std::fs::read(file).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let (index, line, place) = text
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .find_map(|(index, line)| Some((index, line, regex.find(line)?)))?;
    let cut = line.len() - line.trim_start().len();
    let start = place.start().saturating_sub(cut);
    let line = clip_around(
        line.trim(),
        start,
        place.end().saturating_sub(cut).max(start),
        CHARS,
    );
    Some(format!("{}:{}: {line}", display(file), index + 1))
}

struct Found<'a> {
    query: &'a Query<'a>,
    regex: regex::Regex,
    shown: Shown,
    text: String,
    heads: BTreeSet<String>,
    total: usize,
    files: usize,
}

impl<'a> Found<'a> {
    fn new(query: &'a Query<'a>, patterns: &[String], shown: Shown) -> Result<Self> {
        let text = match patterns {
            [] => query.pattern.to_owned(),
            [only] => only.clone(),
            several => any_of(several, query.literal),
        };
        // `any_of` has escaped its texts.
        let literal = query.literal && patterns.len() < 2;
        let regex = compiled(&text, query.ignore_case, literal)?;
        Ok(Self {
            query,
            regex,
            shown,
            text: String::new(),
            heads: BTreeSet::new(),
            total: 0,
            files: 0,
        })
    }

    /// Adds the matches in `source`, under the name of its file.
    fn add(&mut self, file: Option<&Path>, source: &str) {
        let query = self.query;
        let lines: Vec<&str> = source.lines().collect();
        let mut hits = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            if self.regex.is_match(line) != self.shown.inverted {
                hits.push(index);
                if query.files {
                    break;
                }
            }
        }
        if hits.is_empty() {
            return;
        }
        // All matches are counted, and only the first `--max` of them are shown.
        let max = query.max.filter(|_| !query.count).unwrap_or(usize::MAX);
        let room = max.saturating_sub(if query.files { self.files } else { self.total });
        self.files += 1;
        if self.shown.matches && !self.shown.inverted {
            let mut places = hits
                .iter()
                .flat_map(|&index| self.regex.find_iter(lines[index]).map(move |m| (index, m)));
            let text: Vec<String> = places
                .by_ref()
                .take(room)
                .map(|(index, found)| {
                    let found = clip_around(found.as_str(), 0, 0, query.chars);
                    format!("{}: {found}\n", index + 1)
                })
                .collect();
            self.total += text.len() + places.count();
            if let Some(name) = file.map(display).filter(|_| room > 0) {
                self.text.push_str(&format!("{name}\n"));
                self.heads.insert(name);
            }
            self.text.extend(text);
            return;
        }
        self.total += hits.len();
        if room == 0 {
            return;
        }
        // The context before the first match that is left out goes, too.
        let dropped = hits.get(room).copied();
        hits.truncate(room);
        let name = file.map(display);
        if query.files || query.count {
            let count = hits.len();
            self.text.push_str(&match (name, query.files) {
                (Some(name), true) => format!("{name}\n"),
                (None, true) => "-\n".into(),
                (Some(name), false) => format!("{name}: {count}\n"),
                (None, false) => format!("{count}\n"),
            });
            return;
        }
        if let Some(name) = name {
            self.text.push_str(&name);
            self.text.push('\n');
            self.heads.insert(name);
        }
        let mut next = 0;
        for (at, index) in hits.iter().enumerate() {
            let first = index.saturating_sub(query.before).max(next);
            // A later match prints its own line.
            let limit = hits.get(at + 1).copied().or(dropped).unwrap_or(lines.len());
            let last = (index + query.after + 1).min(limit);
            let end = last.max(index + 1);
            for (number, line) in (first..).zip(&lines[first..end]) {
                let (start, end) = self
                    .regex
                    .find(line)
                    .map_or((0, 0), |m| (m.start(), m.end()));
                let line = clip_around(line, start, end, query.chars);
                let mark = if number == *index { ':' } else { '-' };
                self.text
                    .push_str(&format!("{}{mark} {line}\n", number + 1));
            }
            next = end;
        }
    }

    fn body(mut self, partial: Option<String>) -> Body {
        let (found, what) = if self.query.files {
            (self.files, "files")
        } else {
            (self.total, "matches")
        };
        if let Some(max) = self
            .query
            .max
            .filter(|max| !self.query.count && found > *max)
        {
            self.text
                .push_str(&format!("(--max {max}: first {max} of {found} {what})\n"));
        }
        self.text.truncate(self.text.trim_end_matches('\n').len());
        Body {
            text: self.text,
            total: Some(self.total),
            partial,
            heads: self.heads,
            ..Default::default()
        }
    }
}
