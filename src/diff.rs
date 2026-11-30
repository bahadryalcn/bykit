use crate::{files::display, input, process, Error, Result};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
};

const NO_CHANGES: &str = "no changes";

fn git(args: Vec<String>, paths: &[PathBuf]) -> Result<String> {
    let mut args = args;
    args.push("--".into());
    args.extend(paths.iter().map(|p| p.to_string_lossy().into_owned()));
    Ok(process::git(&args)?.text)
}

/// Runs git without a `--` and without paths.
fn git_plain(args: &[&str]) -> Result<String> {
    let args: Vec<String> = args.iter().map(|arg| String::from(*arg)).collect();
    Ok(process::git(&args)?.text)
}

/// Runs git for one pathspec that starts with `:(…)`. `GIT_LITERAL_PATHSPECS` would make
/// that a part of the name, so it is turned off.
fn git_one(args: &[&str], spec: &str) -> Result<String> {
    let mut all = vec![String::from("--no-literal-pathspecs")];
    all.extend(args.iter().map(|arg| String::from(*arg)));
    git(all, &[PathBuf::from(spec)])
}

/// `base` is the full ID of a commit: the diff then compares it with the working tree.
fn patch_args(staged: bool, base: Option<&str>) -> Vec<&str> {
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-relative",
        "--find-renames",
    ];
    if staged {
        args.push("--cached");
    }
    args.extend(base);
    args
}

/// `file` as the list would print it, if it can be such a path: it is relative and has no
/// `..` and no leading `.`, which always start at the current directory.
fn from_root(file: &Path) -> Option<String> {
    let names: Option<Vec<_>> = file
        .components()
        .map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy()),
            _ => None,
        })
        .collect();
    Some(names?.join("/"))
}

/// The diff of a deletion that is only in the index, so the working-tree diff lacks it.
fn staged_deletion(spec: &str, staged: bool) -> Result<String> {
    if staged {
        return Ok(String::new());
    }
    let mut args = patch_args(true, None);
    args.push("--diff-filter=D");
    git_one(&args, spec)
}

/// The answer for a path with an empty diff, or `None` if git does not know the path.
/// `deleted` finds its staged deletion.
fn without_diff(
    spec: &str,
    file: &Path,
    deleted: impl FnOnce() -> Result<String>,
) -> Result<Option<String>> {
    let list = [
        "ls-files",
        "-t",
        "-z",
        "--cached",
        "--others",
        "--directory",
    ];
    let found = git_one(&list, spec)?;
    // `?` marks what is untracked or ignored, and a final `/` a whole directory of it.
    let mut entries = found.split('\0').filter(|entry| !entry.is_empty());
    if entries.any(|entry| !entry.starts_with('?') || entry.ends_with('/')) {
        return Ok(Some(NO_CHANGES.into()));
    }
    let deleted = deleted()?;
    if !deleted.is_empty() {
        return Ok(Some(deleted));
    }
    Ok((!found.is_empty()).then(|| format!("untracked file, no diff: {}", display(file))))
}

/// `--file`: PATH starts at the current directory or, if git knows nothing there, at the
/// repository root, as the list prints it. Both are read as plain names, not as patterns.
///
/// With `base` (the full ID of the merge base), the diff is that commit against the working
/// tree. That diff already holds a deletion that is only in the index, so it is not looked up.
fn file_diff(file: &Path, staged: bool, base: Option<&str>) -> Result<String> {
    let no_lookup = staged || base.is_some();
    let here = format!(":(literal){}", file.to_string_lossy());
    // With `.git` here, both readings are the same, unless the caller chose another repository.
    let at_root = Path::new(".git").exists()
        && std::env::var_os("GIT_DIR").is_none()
        && std::env::var_os("GIT_WORK_TREE").is_none();
    let top = from_root(file)
        .filter(|_| !at_root)
        .map(|path| format!(":(top,literal){path}"));
    let args = patch_args(staged, base);
    let args = args.as_slice();
    // Below the root, changes of the other file matter for every answer, so both diffs run
    // concurrently.
    let (text, other) = std::thread::scope(|s| {
        let other = top
            .as_deref()
            .map(|top| s.spawn(move || git_one(args, top)));
        let text = git_one(args, &here);
        (
            text,
            other.map(|thread| thread.join().expect("git thread panicked")),
        )
    });
    let text = text?;
    // Diffs name their file from the root, so equal ones are of the same file.
    let noted = |answer: String, other: &str| {
        if other.is_empty() || other == answer {
            return answer;
        }
        let path = display(file);
        format!(
            "note: {path} was read from the current directory; {path} at the repository \
             root has changes (run there to see them)\n{answer}"
        )
    };
    if !text.is_empty() {
        let other = other.and_then(|other| other.ok()).unwrap_or_default();
        return Ok(noted(text, &other));
    }
    let mut other = other.transpose()?.unwrap_or_default();
    if let (true, Some(top)) = (other.is_empty(), &top) {
        other = staged_deletion(top, no_lookup)?;
    }
    let on_disk = std::fs::symlink_metadata(file).ok();
    let answer = if on_disk.as_ref().is_some_and(|found| found.is_dir()) {
        Some(NO_CHANGES.into())
    } else {
        without_diff(&here, file, || staged_deletion(&here, no_lookup))?
    };
    if let Some(answer) = answer {
        return Ok(noted(answer, &other));
    }
    if !other.is_empty() {
        return Ok(other);
    }
    if let Some(top) = &top {
        // `other` is empty, so there is no staged deletion.
        if let Some(answer) = without_diff(top, file, || Ok(String::new()))? {
            return Ok(answer);
        }
    }
    // No file has this name, so patterns and pathspec magic keep working.
    let pattern = file.to_string_lossy();
    if pattern.starts_with(':') || pattern.contains(['*', '?', '[']) {
        let paths = [file.to_path_buf()];
        let args = args.iter().map(|arg| String::from(*arg)).collect();
        if let Ok(text) = git(args, &paths) {
            if !text.is_empty() {
                return Ok(text);
            }
            if !git(vec!["ls-files".into(), "-z".into()], &paths)?.is_empty() {
                return Ok(NO_CHANGES.into());
            }
        }
    }
    // Added and deleted again on this side of the merge base: the file is in no tree that is
    // compared, but it is not unknown either, and nothing changed since the base.
    if let Some(base) = base {
        let range = format!("{base}..HEAD");
        // Without `--full-history`, a merge can hide the side branch that had the file.
        let args = [
            "rev-list",
            "--max-count=1",
            "--full-history",
            range.as_str(),
        ];
        for spec in std::iter::once(&here).chain(top.as_ref()) {
            if !git_one(&args, spec)?.trim().is_empty() {
                return Ok(NO_CHANGES.into());
            }
        }
    }
    let hint = if on_disk.is_some() {
        " (it is on disk: check upper and lower case, or run inside its submodule)"
    } else {
        ""
    };
    Err(input(format!(
        "file not found in this Git repository: {}{hint}",
        display(file)
    )))
}

fn status_command() -> Vec<String> {
    vec![
        "status".into(),
        "--porcelain=v1".into(),
        "-z".into(),
        "--untracked-files=all".into(),
    ]
}

/// `rev` as text for a message: a revision name has no line breaks or other control characters
/// in it, but this one comes from the command line.
fn shown(rev: &str) -> String {
    rev.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// What decides how git reads `rev`. It comes from the user, so it must never become an
/// option: a leading `-` is refused here, and git later gets only `REV^{commit}` and then a
/// full commit ID.
fn check_rev(rev: &str) -> Result<()> {
    if rev.is_empty() {
        return Err(input("--base needs a revision"));
    }
    if rev.starts_with('-') {
        return Err(input(format!(
            "--base {}: a revision cannot start with '-'",
            shown(rev)
        )));
    }
    if rev.contains("..") {
        return Err(input(format!(
            "--base {}: give one revision, not a range",
            shown(rev)
        )));
    }
    Ok(())
}

/// Why `rev` does not name a commit. Needs a few more git calls, which only an error pays.
fn unusable(rev: &str, error: Error) -> Error {
    // `rev-parse` accepts every full ID, also one of an object that is not here.
    let found = git_plain(&["rev-parse", "--verify", rev])
        .is_ok_and(|id| git_plain(&["cat-file", "-e", id.trim()]).is_ok());
    if found {
        return input(format!("{} is not a commit", shown(rev)));
    }
    if git_plain(&["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok() {
        return input(format!("unknown or ambiguous revision: {}", shown(rev)));
    }
    // Without a repository, or without a first commit, nothing is there to compare.
    if git_plain(&["rev-parse", "--git-dir"]).is_ok() {
        return input("HEAD has no commits yet");
    }
    error
}

/// The answer for a failed `git merge-base REV HEAD`.
fn no_merge_base(rev: &str, error: Error) -> Error {
    // No common ancestor is exit code 1 without a message. Any other failure has one.
    if error.message.trim_end() != "git exit 1:" {
        let head = ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"];
        return if git_plain(&head).is_err() {
            input("HEAD has no commits yet")
        } else {
            error
        };
    }
    let shallow = git_plain(&["rev-parse", "--is-shallow-repository"])
        .is_ok_and(|text| text.trim() == "true");
    let hint = if shallow {
        " (shallow clone: the common history may be missing)"
    } else {
        ""
    };
    input(format!(
        "no common ancestor of {} and HEAD{hint}",
        shown(rev)
    ))
}

/// The full ID of the merge base of `rev` and HEAD. With several merge bases (after merges that
/// cross), it is the one `git merge-base` prints. Nothing is fetched.
fn merge_base(rev: &str) -> Result<String> {
    check_rev(rev)?;
    let peeled = format!("{rev}^{{commit}}");
    let id = git_plain(&["rev-parse", "--verify", peeled.as_str()])
        .map_err(|error| unusable(rev, error))?;
    let id = id.trim();
    // `^REV` excludes commits, and git prints `^ID` for it.
    if !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(input(format!(
            "unknown or ambiguous revision: {}",
            shown(rev)
        )));
    }
    let base = git_plain(&["merge-base", id, "HEAD"]).map_err(|error| no_merge_base(rev, error))?;
    Ok(base.trim().to_owned())
}

/// The number of untracked files and the paths with conflicts in
/// `git status --porcelain=v1 -z` output.
fn untracked_and_conflicts(status: &str) -> (usize, BTreeSet<&str>) {
    let mut records = status.split('\0');
    let mut untracked = 0;
    let mut conflicts: BTreeSet<&str> = BTreeSet::new();
    while let Some(record) = records.next().filter(|s| !s.is_empty()) {
        let state = record.get(..2).unwrap_or("");
        if state == "??" {
            untracked += 1;
        } else if state.contains('U') || matches!(state, "AA" | "DD") {
            conflicts.extend(record.get(3..));
        } else if state.contains(['R', 'C']) {
            records.next();
        }
    }
    (untracked, conflicts)
}

/// The list for `--base`: what changed from the merge base of `rev` and HEAD to the working
/// tree, one row per file with Git's one-letter status, as `--staged` prints it. A line first
/// names the merge base. Git runs for the status and the changes at the same time.
fn base_list(paths: &[PathBuf], rev: &str) -> Result<String> {
    check_rev(rev)?;
    let (status, changes) = std::thread::scope(|s| {
        let status = s.spawn(|| git(status_command(), paths));
        let changes = merge_base(rev).and_then(|id| {
            let mut args: Vec<String> = [
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--raw",
                "--numstat",
                "--no-relative",
                "-z",
                "--find-renames",
            ]
            .iter()
            .map(|arg| String::from(*arg))
            .collect();
            args.push(id.clone());
            Ok((git(args, paths)?, id))
        });
        (status.join().expect("git thread panicked"), changes)
    });
    let (changes, id) = changes?;
    let status = status?;
    // `--raw` records come first: `:modes ids STATUS`, a NUL, the path (an old and a new one
    // for a rename), a NUL. Then the `--numstat` records: `add TAB remove TAB path`, or with
    // an empty path, the old and the new one in the next two fields.
    let mut counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut listed: Vec<(char, Option<&str>, &str)> = Vec::new();
    let mut fields = changes.split('\0');
    while let Some(field) = fields.next() {
        if let Some(head) = field.strip_prefix(':') {
            let state = head.rsplit(' ').next().and_then(|code| code.chars().next());
            let state = state.unwrap_or('M');
            let old = if matches!(state, 'R' | 'C') {
                fields.next()
            } else {
                None
            };
            listed.push((state, old, fields.next().unwrap_or("")));
        } else if !field.is_empty() {
            let mut parts = field.splitn(3, '\t');
            let add = parts.next().unwrap_or("0").parse::<usize>().unwrap_or(0);
            let remove = parts.next().unwrap_or("0").parse::<usize>().unwrap_or(0);
            let mut path = parts.next().unwrap_or("");
            if path.is_empty() {
                fields.next();
                path = fields.next().unwrap_or("");
            }
            let entry = counts.entry(path).or_default();
            entry.0 += add;
            entry.1 += remove;
        }
    }
    // The diff against a commit does not show conflicts, and it leaves out a file that is
    // the same as in that commit.
    let (untracked, conflicts) = untracked_and_conflicts(&status);
    let missing: Vec<(char, Option<&str>, &str)> = conflicts
        .iter()
        .filter(|path| !listed.iter().any(|(_, _, listed)| listed == *path))
        .map(|path| ('U', None, *path))
        .collect();
    listed.extend(missing);
    let mut rows: Vec<String> = listed
        .into_iter()
        .map(|(state, old, path)| {
            let state = if conflicts.contains(path) { 'U' } else { state };
            let (add, remove) = counts.get(path).copied().unwrap_or_default();
            let name = old
                .map(|old| format!("{old} -> {path}"))
                .unwrap_or_else(|| path.into());
            format!("{name}  {state}  +{add} -{remove}")
        })
        .collect();
    rows.sort();
    let short = id.get(..8).unwrap_or(id.as_str());
    rows.insert(
        0,
        format!("base: {short} (merge base of {} and HEAD)", shown(rev)),
    );
    rows.push(format!("untracked: {untracked}"));
    Ok(rows.join("\n"))
}

/// `base` is the REV of `--base`: what changed since its merge base with HEAD, up to the
/// working tree. It cannot be used with `staged`.
pub fn run(
    paths: &[PathBuf],
    file: Option<&Path>,
    staged: bool,
    base: Option<&str>,
) -> Result<String> {
    if let Some(rev) = base {
        let Some(file) = file else {
            return base_list(paths, rev);
        };
        let id = merge_base(rev)?;
        return file_diff(file, false, Some(id.as_str()));
    }
    if let Some(file) = file {
        return file_diff(file, staged, None);
    }
    let status_args: Vec<String> = status_command();
    let numstat_args = |base: Option<&str>, renames: bool| {
        let mut args: Vec<String> = vec![
            "diff".into(),
            "--no-ext-diff".into(),
            "--no-textconv".into(),
            "--numstat".into(),
            "--no-relative".into(),
            "-z".into(),
            if renames {
                "--find-renames".into()
            } else {
                "--no-renames".into()
            },
        ];
        args.extend(base.map(String::from));
        args
    };
    // Status and one numstat run concurrently. Unstaged mode asks for the whole change
    // against HEAD without rename detection; that equals "index + working tree" counts unless
    // a file changed in both columns or the status has a rename/copy (a staged addition could
    // pair with an unstaged deletion), which is detected and re-counted the exact way.
    let (status, numbers) = std::thread::scope(|s| {
        let status = s.spawn(|| git(status_args, paths));
        let base = if staged { "--cached" } else { "HEAD" };
        let numbers = s.spawn(|| git(numstat_args(Some(base), staged), paths));
        (
            status.join().expect("git thread panicked"),
            numbers.join().expect("git thread panicked"),
        )
    });
    let status = status?;
    let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut add_counts = |numbers: &str| {
        let mut records = numbers.split('\0');
        while let Some(record) = records.next().filter(|s| !s.is_empty()) {
            let mut parts = record.splitn(3, '\t');
            let add = parts.next().unwrap_or("0").parse::<usize>().unwrap_or(0);
            let remove = parts.next().unwrap_or("0").parse::<usize>().unwrap_or(0);
            let mut path = parts.next().unwrap_or("");
            if path.is_empty() {
                records.next();
                path = records.next().unwrap_or("");
            }
            let entry = counts.entry(path.into()).or_default();
            entry.0 += add;
            entry.1 += remove;
        }
    };
    if staged {
        add_counts(&numbers?);
    } else {
        let mixed = status.split('\0').any(|record| {
            let state = record.as_bytes().get(..2).unwrap_or(b"  ");
            state != b"??"
                && ((state[0] != b' ' && state[1] != b' ')
                    || state.iter().any(|c| matches!(c, b'R' | b'C')))
        });
        match numbers {
            Ok(numbers) if !mixed => add_counts(&numbers),
            // A file changed in both columns, or no HEAD yet: count index and tree separately.
            _ => {
                let (unstaged, cached) = std::thread::scope(|s| {
                    let unstaged = s.spawn(|| git(numstat_args(None, true), paths));
                    let cached = s.spawn(|| git(numstat_args(Some("--cached"), true), paths));
                    (
                        unstaged.join().expect("git thread panicked"),
                        cached.join().expect("git thread panicked"),
                    )
                });
                add_counts(&unstaged?);
                add_counts(&cached?);
            }
        }
    }
    let mut rows = Vec::new();
    let mut untracked = 0;
    let mut records = status.split('\0');
    while let Some(record) = records.next().filter(|s| !s.is_empty()) {
        let Some(path) = record.get(3..) else {
            continue;
        };
        let state = &record[..2];
        let renamed = state.contains(['R', 'C']);
        let old = if renamed { records.next() } else { None };
        if state == "??" {
            untracked += 1;
            continue;
        }
        if staged && state.starts_with(' ') {
            continue;
        }
        let (add, remove) = counts.get(path).copied().unwrap_or_default();
        let name = old
            .map(|old| format!("{old} -> {path}"))
            .unwrap_or_else(|| path.into());
        let state = if staged { &state[..1] } else { state };
        rows.push(format!("{name}  {state}  +{add} -{remove}"));
    }
    rows.sort();
    rows.push(format!("untracked: {untracked}"));
    Ok(rows.join("\n"))
}
