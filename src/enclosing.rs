//! `find --enclosing`: each match with the declaration around it, so the agent does not have
//! to read the file after the search.

use crate::{files::load_text, read, search::clip_around};
use std::{collections::BTreeMap, path::Path};

/// A declaration of at most this many lines is shown whole.
pub const WHOLE: usize = 50;
/// Lines shown before and after each match inside a longer declaration, and around a match
/// outside of every declaration, unless `-B`/`-A`/`-C` set them.
pub const WINDOW: u8 = 3;
/// A declaration's first line and the lines that continue its signature, up to the one that
/// opens the body, are shown if they are at most this many.
const HEADER: usize = 6;

/// The lines `find --enclosing` shows for one file.
pub struct Shown {
    pub lines: Vec<String>,
    /// Indexes in `lines` where a unit starts: a declaration or a group of context lines.
    /// A page should not start inside one that fits on a page.
    pub starts: Vec<usize>,
    /// A shown line was longer than the width.
    pub clipped: bool,
    pub context_only: bool,
    /// The names of the declarations that `lines` show, the outer ones.
    pub declares: Vec<String>,
}

/// One part of the output: a declaration with its matches, or lines around matches outside of
/// every declaration. Lines are 0-based, `end` is the line after it.
struct Unit {
    first: usize,
    end: usize,
    /// The declaration, if any: its name line and name.
    decl: Option<(usize, String)>,
    hits: Vec<usize>,
    /// Matched inner declarations absorbed into this unit, without duplicate lines.
    nested: Vec<(usize, usize, usize)>,
}

/// The output for the matches of one file. `matches` holds the lines that the search shows for
/// them (`12: text`); they are kept as they are. `before`/`after` are the window around a match
/// in a long declaration and outside of declarations.
pub fn show(
    path: &Path,
    name: &str,
    matches: Vec<String>,
    before: usize,
    after: usize,
    chars: usize,
) -> Shown {
    let numbered: BTreeMap<usize, String> = matches
        .iter()
        .filter_map(|line| {
            let (digits, _) = line.split_once(": ")?;
            let number: usize = digits.parse().ok()?;
            (number > 0).then(|| (number - 1, line.clone()))
        })
        .collect();
    // Bound the extra work performed after the normal search deadline.
    const MAX_SOURCE_BYTES: u64 = 256 * 1024;
    let text = std::fs::metadata(path)
        .ok()
        .filter(|meta| meta.is_file() && meta.len() <= MAX_SOURCE_BYTES)
        .and_then(|_| load_text(path).ok());
    let Some(text) = text else {
        // The file went away after the search: the matching lines are all there is.
        let starts = if matches.is_empty() { vec![] } else { vec![0] };
        return Shown {
            lines: matches,
            starts,
            clipped: false,
            context_only: true,
            declares: Vec::new(),
        };
    };
    let lines: Vec<&str> = text.lines().collect();
    let hits: Vec<usize> = numbered.keys().copied().collect();
    if hits.last().is_some_and(|&hit| hit >= lines.len()) {
        return Shown {
            lines: matches,
            starts: vec![],
            clipped: false,
            context_only: true,
            declares: Vec::new(),
        };
    }
    let blocks = read::enclosing_blocks(&lines, path, &hits);
    let units = units(&hits, &blocks, lines.len(), before, after);
    let mut out = Out {
        lines: &lines,
        numbered: &numbered,
        chars,
        shown: Vec::new(),
        starts: Vec::new(),
        clipped: false,
        last: None,
    };
    for unit in &units {
        out.unit(unit, name, before, after);
    }
    Shown {
        lines: out.shown,
        starts: out.starts,
        clipped: out.clipped,
        context_only: false,
        declares: units
            .into_iter()
            .filter_map(|unit| Some(unit.decl?.1))
            .collect(),
    }
}

/// The units for `hits` (0-based, sorted) and the block around each.
fn units(
    hits: &[usize],
    blocks: &[read::BlockAt],
    count: usize,
    before: usize,
    after: usize,
) -> Vec<Unit> {
    let mut decls: Vec<Unit> = Vec::new();
    let mut loose = Vec::new();
    for (&hit, block) in hits.iter().zip(blocks) {
        match block.block.as_ref() {
            Some(block) => decls.push(Unit {
                first: block.first,
                end: block.end,
                decl: Some((block.line, block.name.clone())),
                hits: vec![hit],
                nested: Vec::new(),
            }),
            None => loose.push((hit, block.floor, block.ceiling)),
        }
    }
    // The widest first, so a declaration takes in the ones inside it that also hold a match:
    // no line is shown twice.
    decls.sort_by_key(|unit| (unit.first, std::cmp::Reverse(unit.end)));
    let mut merged: Vec<Unit> = Vec::new();
    for unit in decls {
        match merged.last_mut() {
            Some(last) if unit.first < last.end => {
                if let Some((line, _)) = unit.decl {
                    let span = (unit.first, line, unit.end);
                    if (unit.first, unit.end) != (last.first, last.end)
                        && last.nested.last() != Some(&span)
                    {
                        last.nested.push(span);
                    }
                }
                last.end = last.end.max(unit.end);
                last.hits.extend(unit.hits);
            }
            _ => merged.push(unit),
        }
    }
    // A match outside of every declaration gets the lines around it, up to the declarations
    // next to it.
    let mut plain: Vec<Unit> = Vec::new();
    for (hit, floor, ceiling) in loose {
        let floor = merged
            .partition_point(|unit| unit.end <= hit)
            .checked_sub(1)
            .map_or(floor, |at| floor.max(merged[at].end));
        let ceiling = merged
            .get(merged.partition_point(|unit| unit.first <= hit))
            .map_or(ceiling, |unit| ceiling.min(unit.first));
        let first = hit.saturating_sub(before).max(floor);
        let end = (hit + after + 1).min(count).min(ceiling).max(hit + 1);
        match plain.last_mut() {
            Some(last) if first <= last.end => {
                last.end = last.end.max(end);
                last.hits.push(hit);
            }
            _ => plain.push(Unit {
                first,
                end,
                decl: None,
                hits: vec![hit],
                nested: Vec::new(),
            }),
        }
    }
    merged.append(&mut plain);
    merged.sort_by_key(|unit| unit.first);
    for unit in &mut merged {
        unit.hits.sort_unstable();
        unit.hits.dedup();
    }
    merged
}

struct Out<'a> {
    lines: &'a [&'a str],
    numbered: &'a BTreeMap<usize, String>,
    chars: usize,
    shown: Vec<String>,
    starts: Vec<usize>,
    clipped: bool,
    /// The last line shown, 0-based.
    last: Option<usize>,
}

impl Out<'_> {
    /// The shown form of line `at`: a match as the search showed it, any other line as
    /// context, `41- text`.
    fn line(&mut self, at: usize) {
        if let Some(line) = self.numbered.get(&at) {
            self.shown.push(line.clone());
        } else {
            let text = self.lines.get(at).copied().unwrap_or_default();
            let text = if text.len() <= self.chars {
                text.to_owned()
            } else {
                if text.chars().count() > self.chars {
                    self.clipped = true;
                }
                clip_around(text, 0, 0, self.chars)
            };
            self.shown.push(format!("{}- {text}", at + 1));
        }
        self.last = Some(at);
    }

    /// A unit, after a `--` line if it does not continue the lines above it.
    fn unit(&mut self, unit: &Unit, name: &str, before: usize, after: usize) {
        let end = unit.end.min(self.lines.len()).max(unit.first + 1);
        let keep = self.kept(unit, end, before, after);
        let first = keep.first().copied().unwrap_or(unit.first);
        if self.last.is_some_and(|last| first > last + 1) {
            self.shown.push("--".into());
        }
        self.starts.push(self.shown.len());
        let total = end - unit.first;
        if let (Some((_, decl)), true) = (&unit.decl, keep.len() < total) {
            let range = format!("{}-{}", unit.first + 1, end);
            let separator = if name.starts_with('-') { "-- " } else { "" };
            let argument = quoted(&format!("{name}:{range}"));
            self.shown.push(format!(
                "({decl}, lines {range}: {} of {total} shown; all: bykit read {separator}{argument})",
                keep.len()
            ));
        }
        let mut previous: Option<usize> = None;
        for &at in &keep {
            if let Some(previous) = previous.filter(|&p| at > p + 1) {
                let gap = at - previous - 1;
                self.shown
                    .push(format!("… {gap} line{}", if gap == 1 { "" } else { "s" }));
            }
            self.line(at);
            previous = Some(at);
        }
    }

    /// The lines of `unit` to show: all of a short one, else its header and the lines around
    /// its matches. A gap of one line is shown, as the line costs no more than saying so.
    fn kept(&self, unit: &Unit, end: usize, before: usize, after: usize) -> Vec<usize> {
        let Some((line, _)) = unit.decl.as_ref() else {
            return (unit.first..end).collect();
        };
        if end - unit.first <= WHOLE {
            return (unit.first..end).collect();
        }
        let mut keep = std::collections::BTreeSet::new();
        // The name line and the lines that continue the signature; the name line alone when
        // no body opens soon.
        let signature = |line: usize, end: usize| {
            let limit = (line + HEADER).min(end);
            let header = (line..limit)
                .find(|&at| opens_body(self.lines.get(at).copied().unwrap_or_default()))
                .unwrap_or(line);
            line..=header
        };
        keep.extend(signature(*line, end));
        for &(first, line, limit) in &unit.nested {
            if limit - first <= WHOLE {
                keep.extend(first..limit.min(end));
            } else {
                keep.extend(signature(line, limit.min(end)));
            }
        }
        for &hit in &unit.hits {
            for at in hit.saturating_sub(before).max(unit.first)..(hit + after + 1).min(end) {
                keep.insert(at);
            }
        }
        let mut kept: Vec<usize> = Vec::new();
        for at in keep {
            if let Some(&last) = kept.last() {
                if at == last + 2 {
                    kept.push(last + 1);
                }
            }
            kept.push(at);
        }
        // Little left out: the whole declaration is clearer.
        if end - unit.first - kept.len() <= 3 {
            return (unit.first..end).collect();
        }
        kept
    }
}

/// Whether a declaration's line ends its signature: it opens the body or ends the line as a
/// signature does.
fn opens_body(line: &str) -> bool {
    let line = line.trim_end();
    line.contains('{')
        || line.ends_with(':')
        || line.ends_with("=>")
        || line.ends_with('=')
        || line.ends_with(';')
}

/// `name` as a shell word: quoted when it has characters a shell would read.
fn quoted(name: &str) -> String {
    if name
        .chars()
        .all(|c| c.is_alphanumeric() || "._/\\-:@+,".contains(c))
    {
        name.to_owned()
    } else {
        format!("'{}'", name.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(first: usize, end: usize, hits: &[usize]) -> Unit {
        Unit {
            first,
            end,
            decl: Some((first, "f".into())),
            hits: hits.to_vec(),
            nested: Vec::new(),
        }
    }

    #[test]
    fn a_short_declaration_shows_whole_and_a_long_one_its_header_and_windows() {
        let lines: Vec<String> = (0..120).map(|n| format!("line {n}")).collect();
        let mut lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        lines[10] = "fn long() {";
        let numbered = BTreeMap::from([(60, "61: hit".to_owned())]);
        let out = Out {
            lines: &lines,
            numbered: &numbered,
            chars: 200,
            shown: Vec::new(),
            starts: Vec::new(),
            clipped: false,
            last: None,
        };
        assert_eq!(out.kept(&unit(0, 20, &[5]), 20, 3, 3).len(), 20);
        let kept = out.kept(&unit(10, 110, &[60]), 110, 3, 3);
        assert_eq!(kept, vec![10, 57, 58, 59, 60, 61, 62, 63]);
    }

    #[test]
    fn nested_declarations_with_matches_merge_into_the_outer_one() {
        let blocks: Vec<read::BlockAt> = vec![
            Some(read::Block {
                first: 0,
                end: 100,
                line: 0,
                name: "S".into(),
            }),
            Some(read::Block {
                first: 10,
                end: 20,
                line: 10,
                name: "S.f".into(),
            }),
            None,
        ]
        .into_iter()
        .map(|block| read::BlockAt {
            block,
            floor: 0,
            ceiling: usize::MAX,
        })
        .collect();
        let units = units(&[2, 12, 150], &blocks, 200, 3, 3);
        assert_eq!(units.len(), 2);
        assert_eq!((units[0].first, units[0].end), (0, 100));
        assert_eq!(units[0].hits, vec![2, 12]);
        let lines = vec!["..."; 200];
        let numbered = BTreeMap::new();
        let mut out = Out {
            lines: &lines,
            numbered: &numbered,
            chars: 200,
            shown: Vec::new(),
            starts: Vec::new(),
            clipped: false,
            last: None,
        };
        out.unit(&units[0], "a.rs", 0, 0);
        assert!(out.shown[0].contains("bykit read a.rs:1-100"));
        for n in 11..=20 {
            assert_eq!(
                out.shown
                    .iter()
                    .filter(|s| **s == format!("{n}- ..."))
                    .count(),
                1
            );
        }
        assert_eq!((units[1].first, units[1].end), (147, 154));
    }

    #[test]
    fn context_outside_declarations_stops_at_them() {
        let blocks: Vec<read::BlockAt> = vec![
            None,
            Some(read::Block {
                first: 5,
                end: 9,
                line: 5,
                name: "f".into(),
            }),
        ]
        .into_iter()
        .map(|block| read::BlockAt {
            block,
            floor: 0,
            ceiling: usize::MAX,
        })
        .collect();
        let units = units(&[3, 6], &blocks, 20, 3, 3);
        assert_eq!((units[0].first, units[0].end), (0, 5));
        assert_eq!((units[1].first, units[1].end), (5, 9));
    }

    #[test]
    fn names_with_spaces_are_quoted() {
        assert_eq!(quoted("src/a b.ts"), "'src/a b.ts'");
        assert_eq!(quoted("C:/src/a.rs"), "C:/src/a.rs");
    }
}
