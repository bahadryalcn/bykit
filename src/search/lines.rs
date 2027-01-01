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
        // As for files: a total for each pattern.
        let mut totals = Vec::new();
        let mut total = 0;
        for pattern in patterns {
            let mut found = Found::new(query, std::slice::from_ref(pattern), shown)?;
            found.add(None, &text);
            total += found.total;
            totals.push(format!("{pattern}: {}", found.total));
        }
        return Ok(Body {
            total: Some(total),
            ..Body::text(totals.join("\n"))
        });
    }
    let mut out = Found::new(query, patterns, shown)?;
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
        if out.full() {
            break;
        }
        match std::fs::read(&file) {
            // As everywhere: a file with a NUL byte is no text.
            Ok(bytes) if bytes.contains(&0) => {}
            Ok(bytes) => out.add(Some(&file), &String::from_utf8_lossy(&bytes)),
            Err(error) => skipped.add_path(&file, error),
        }
    }
    partial.extend(skipped.note());
    Ok(out.body((!partial.is_empty()).then(|| partial.join("; "))))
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

    fn full(&self) -> bool {
        let max = self.query.max;
        max.is_some_and(|max| if self.query.files { self.files } else { self.total } >= max)
    }

    /// Adds the matches in `source`, under the name of its file.
    fn add(&mut self, file: Option<&Path>, source: &str) {
        let query = self.query;
        let lines: Vec<&str> = source.lines().collect();
        let mut hits = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            if self.regex.is_match(line) != self.shown.inverted {
                hits.push(index);
                if query.files || !query.count && query.max == Some(self.total + hits.len()) {
                    break;
                }
            }
        }
        if hits.is_empty() {
            return;
        }
        self.files += 1;
        self.total += hits.len();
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
        if self.shown.matches && !self.shown.inverted {
            for index in hits {
                for found in self.regex.find_iter(lines[index]) {
                    let found = clip_around(found.as_str(), 0, 0, query.chars);
                    self.text.push_str(&format!("{}: {found}\n", index + 1));
                }
            }
            return;
        }
        let mut next = 0;
        for (at, index) in hits.iter().enumerate() {
            let first = index.saturating_sub(query.before).max(next);
            // A later match prints its own line.
            let limit = hits.get(at + 1).copied().unwrap_or(lines.len());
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
