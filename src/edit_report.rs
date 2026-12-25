//! The result of a successful or checked `bykit edit`: where each file changed, in the
//! file as it is now, and on request (or for a small edit) the changed lines with a few
//! lines around them, in the form `bykit read` prints.
//!
//! ```text
//! src/a.rs:12-13  +2 -1 lines
//! src/a.rs:40  +0 -3 lines
//!
//! ==> src/a.rs:11-14 <==
//! 11: fn start() {
//! 12:     let x = 1;
//! 13:     let y = 2;
//! 14: }
//! ```
use crate::paging::Body;
use serde_json::{json, Value};

/// How much of the changed text the result shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Show {
    /// Small edits of existing files show their lines with one line around them.
    #[default]
    Auto,
    /// Every changed place, with `SHOW_CONTEXT` lines around it, within the budget.
    All,
    /// Locations only.
    None,
}

/// What the caller asked for and how much room the result has.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub show: Show,
    /// Check only: nothing is written.
    pub check: bool,
    pub budget: usize,
    /// `--all`: no budget for the shown lines.
    pub all: bool,
    pub json: bool,
}

/// Lines around each place for `--show`.
pub const SHOW_CONTEXT: usize = 3;
/// Lines around each place when a small edit is shown without `--show`.
const AUTO_CONTEXT: usize = 1;
/// A small edit, shown without `--show`: at most this many places and new lines in all.
const AUTO_PLACES: usize = 3;
const AUTO_LINES: usize = 6;
/// Places listed one per line for a file; more are summed up in one more line.
const LISTED: usize = 5;

/// One contiguous change: lines `start..start + added` of the new text (0-based) took the
/// place of `removed` old lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub start: usize,
    pub added: usize,
    pub removed: usize,
}

/// The changed places of one file, in order.
pub fn places(old: &str, new: &str) -> Vec<Place> {
    let diff = similar::TextDiff::from_lines(old, new);
    let mut found: Vec<Place> = Vec::new();
    let mut open: Option<Place> = None;
    for op in diff.ops() {
        let (tag, _, new_range) = op.as_tag_tuple();
        let old_len = op.old_range().len();
        if tag == similar::DiffTag::Equal {
            found.extend(open.take());
            continue;
        }
        let place = open.get_or_insert(Place {
            start: new_range.start,
            added: 0,
            removed: 0,
        });
        place.added += new_range.len();
        place.removed += old_len;
    }
    found.extend(open);
    found
}

/// One written (or checked) file.
pub struct FileChange {
    pub path: String,
    /// The new text, with LF line ends.
    pub text: String,
    /// The file did not exist before.
    pub created: bool,
    pub places: Vec<Place>,
    /// Lines (0-based) of hunks that gave only a part of a line.
    pub cut: Vec<usize>,
}

impl FileChange {
    pub fn new(path: String, old: &str, new: String, created: bool) -> Self {
        let places = places(old, &new);
        Self {
            path,
            text: new,
            created,
            places,
            cut: Vec::new(),
        }
    }
    /// The places nearest to the lines of `cut`.
    fn cut_places(&self) -> std::collections::BTreeSet<usize> {
        let distance = |place: &Place, line: usize| {
            let last = place.start + place.added.saturating_sub(1);
            place.start.saturating_sub(line) + line.saturating_sub(last)
        };
        self.cut
            .iter()
            .filter_map(|&line| {
                (0..self.places.len()).min_by_key(|&at| distance(&self.places[at], line))
            })
            .collect()
    }
    fn totals(&self) -> (usize, usize) {
        self.places
            .iter()
            .fold((0, 0), |(a, r), p| (a + p.added, r + p.removed))
    }
    fn line_count(&self) -> usize {
        self.text.lines().count()
    }
}

/// The 1-based lines a place covers now: its new lines, or for a removal the line that now
/// stands where the removed ones were (the last line when they were at the end). `None` for
/// an empty file.
fn span(place: &Place, lines: usize) -> Option<(usize, usize)> {
    if place.added > 0 {
        return Some((place.start + 1, place.start + place.added));
    }
    (lines > 0).then(|| {
        let at = (place.start + 1).min(lines);
        (at, at)
    })
}

/// `path:A-B`, `path:A`, or `path` when there is no line.
fn location(path: &str, span: Option<(usize, usize)>) -> String {
    match span {
        Some((a, b)) if a == b => format!("{path}:{a}"),
        Some((a, b)) => format!("{path}:{a}-{b}"),
        None => path.to_owned(),
    }
}

fn counts(added: usize, removed: usize) -> String {
    format!("+{added} -{removed} lines")
}

/// The location lines of one file: one per place, at most `LISTED`, the rest summed up.
fn listed(file: &FileChange) -> Vec<String> {
    let lines = file.line_count();
    if file.places.is_empty() {
        return vec![format!("{}  {}", file.path, counts(0, 0))];
    }
    let shown = if file.places.len() > LISTED {
        LISTED - 1
    } else {
        LISTED
    };
    const CUT: &str = " (part of the line)";
    let cut = file.cut_places();
    let mut out: Vec<String> = file
        .places
        .iter()
        .take(shown)
        .enumerate()
        .map(|(at, place)| {
            format!(
                "{}  {}{}",
                location(&file.path, span(place, lines)),
                counts(place.added, place.removed),
                if cut.contains(&at) { CUT } else { "" }
            )
        })
        .collect();
    let rest = &file.places[shown.min(file.places.len())..];
    if !rest.is_empty() {
        let first = span(&rest[0], lines).map(|s| s.0);
        let last = span(rest.last().expect("not empty"), lines).map(|s| s.1);
        let (added, removed) = rest
            .iter()
            .fold((0, 0), |(a, r), p| (a + p.added, r + p.removed));
        let range = first.zip(last);
        out.push(format!(
            "{}  {} in {} more places{}",
            location(&file.path, range),
            counts(added, removed),
            rest.len(),
            if cut.iter().any(|&at| at >= shown) {
                CUT
            } else {
                ""
            }
        ));
    }
    out
}

/// Line windows (1-based, inclusive) around the places of a file, merged where they touch.
fn windows(file: &FileChange, context: usize) -> Vec<(usize, usize)> {
    let lines = file.line_count();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for place in &file.places {
        let Some((a, b)) = span(place, lines) else {
            continue;
        };
        let (a, b) = (a.saturating_sub(context).max(1), (b + context).min(lines));
        match out.last_mut() {
            Some(last) if a <= last.1 + 1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// The result text and, for `--json`, its fields.
pub fn report(files: &[FileChange], options: &Options) -> Body {
    let mut out: Vec<String> = files.iter().flat_map(listed).collect();
    let all_places: usize = files.iter().map(|f| f.places.len()).sum();
    let all_added: usize = files.iter().map(|f| f.totals().0).sum();
    let context = match options.show {
        Show::All => Some(SHOW_CONTEXT),
        Show::None => None,
        // A new file is all new: there is nothing around it to check.
        Show::Auto => (all_places <= AUTO_PLACES
            && all_added <= AUTO_LINES
            && files.iter().all(|f| !f.created))
        .then_some(AUTO_CONTEXT),
    };
    let tail = options
        .check
        .then(|| "nothing written (--check)".to_owned());
    if let Some(context) = context {
        let blocks: Vec<(&FileChange, (usize, usize))> = files
            .iter()
            .flat_map(|file| windows(file, context).into_iter().map(move |w| (file, w)))
            .collect();
        let cost = |text: &str| {
            if options.json {
                crate::output::json_chars(text) + 2
            } else {
                text.chars().count() + 1
            }
        };
        // Room for the paging frame and the omission note.
        let mut used: usize =
            out.iter().map(|l| cost(l)).sum::<usize>() + tail.as_deref().map_or(0, cost) + 160;
        let budget = options.budget;
        let mut omitted: Vec<String> = Vec::new();
        for (file, (a, b)) in blocks {
            let mut block = vec![String::new(), format!("==> {}:{a}-{b} <==", file.path)];
            block.extend(
                file.text
                    .lines()
                    .enumerate()
                    .skip(a - 1)
                    .take(b + 1 - a)
                    .map(|(i, line)| format!("{}: {line}", i + 1)),
            );
            let size: usize = block.iter().map(|l| cost(l)).sum();
            if options.all || omitted.is_empty() && used + size <= budget {
                used += size;
                out.extend(block);
            } else {
                omitted.push(format!("{}:{a}-{b}", file.path));
            }
        }
        if let Some(first) = omitted.first() {
            out.push(String::new());
            out.push(if omitted.len() == 1 {
                format!("(1 place not shown within the budget: bykit read {first})")
            } else {
                format!(
                    "({} places not shown within the budget, the first: bykit read {first})",
                    omitted.len()
                )
            });
        }
    }
    out.extend(tail);
    let fields = json!({
        "written": !options.check,
        "files": files.iter().map(|file| {
            let (added, removed) = file.totals();
            let lines = file.line_count();
            let cut = file.cut_places();
            json!({
                "path": file.path,
                "added": added,
                "removed": removed,
                "created": file.created,
                "places": file.places.iter().enumerate().map(|(at, place)| {
                    let (start, end) = span(place, lines).unwrap_or((0, 0));
                    let mut row = json!({"start": start, "end": end, "added": place.added, "removed": place.removed});
                    if cut.contains(&at) {
                        row["partOfLine"] = true.into();
                    }
                    row
                }).collect::<Vec<Value>>(),
            })
        }).collect::<Vec<Value>>(),
    });
    let mut body = Body::text(out.join("\n"));
    if let Value::Object(map) = fields {
        body.fields = Some(map);
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(old: &str, new: &str) -> FileChange {
        FileChange::new("a.txt".into(), old, new.into(), false)
    }
    fn opts(show: Show) -> Options {
        Options {
            show,
            check: false,
            budget: 4000,
            all: false,
            json: false,
        }
    }

    #[test]
    fn a_replaced_line_is_one_place() {
        let places = places("a\nb\nc\n", "a\nB\nc\n");
        assert_eq!(
            places,
            [Place {
                start: 1,
                added: 1,
                removed: 1
            }]
        );
    }

    #[test]
    fn a_small_edit_shows_its_lines_by_default() {
        let body = report(&[change("a\nb\nc\nd\n", "a\nB\nc\nd\n")], &opts(Show::Auto));
        assert_eq!(
            body.text,
            "a.txt:2  +1 -1 lines\n\n==> a.txt:1-3 <==\n1: a\n2: B\n3: c"
        );
    }

    #[test]
    fn a_removal_names_the_line_now_in_its_place() {
        let body = report(&[change("a\nb\nc\n", "a\nc\n")], &opts(Show::None));
        assert_eq!(body.text, "a.txt:2  +0 -1 lines");
        let body = report(&[change("a\nb\nc\n", "a\nb\n")], &opts(Show::None));
        assert_eq!(body.text, "a.txt:2  +0 -1 lines");
        let body = report(&[change("a\n", "")], &opts(Show::None));
        assert_eq!(body.text, "a.txt  +0 -1 lines");
    }

    #[test]
    fn many_places_are_summed_up_after_the_first_four() {
        let old: String = (0..40).map(|i| format!("{i}\n")).collect();
        let new: String = (0..40)
            .map(|i| {
                if i % 5 == 0 {
                    format!("x{i}\n")
                } else {
                    format!("{i}\n")
                }
            })
            .collect();
        let body = report(&[change(&old, &new)], &opts(Show::Auto));
        assert_eq!(
            body.text,
            "a.txt:1  +1 -1 lines\na.txt:6  +1 -1 lines\na.txt:11  +1 -1 lines\n\
             a.txt:16  +1 -1 lines\na.txt:21-36  +4 -4 lines in 4 more places"
        );
    }

    #[test]
    fn shown_places_that_do_not_fit_are_named() {
        let old: String = (0..400).map(|i| format!("line {i}\n")).collect();
        let new = old.replace("line 10\n", "x\n").replace("line 300\n", "y\n");
        let mut options = opts(Show::All);
        options.budget = 300;
        let body = report(&[change(&old, &new)], &options);
        assert!(body.text.contains("==> a.txt:8-14 <=="), "{}", body.text);
        assert!(
            body.text
                .ends_with("(1 place not shown within the budget: bykit read a.txt:298-304)"),
            "{}",
            body.text
        );
    }

    #[test]
    fn windows_that_touch_are_merged() {
        let file = change("a\nb\nc\nd\ne\nf\n", "A\nb\nc\nD\ne\nf\n");
        assert_eq!(windows(&file, 1), [(1, 5)]);
    }
}
