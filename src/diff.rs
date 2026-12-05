use crate::{
    files::{display, load_text},
    input,
    paging::Body,
    process, Error, Result,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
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

/// Like `git_plain`, but exit code 1 is an answer and not an error, so it is found without
/// reading what git printed on the error stream.
fn git_answer(args: &[&str]) -> Result<process::Captured> {
    let args: Vec<String> = args.iter().map(|arg| String::from(*arg)).collect();
    process::git_exit(&args, &[1])
}

/// Runs git for pathspecs that start with `:(…)`. `GIT_LITERAL_PATHSPECS` would make that a
/// part of the name, so it is turned off.
fn git_specs(args: &[&str], specs: &[&str]) -> Result<String> {
    let mut all = vec![String::from("--no-literal-pathspecs")];
    all.extend(args.iter().map(|arg| String::from(*arg)));
    let paths: Vec<PathBuf> = specs.iter().map(PathBuf::from).collect();
    git(all, &paths)
}

fn git_one(args: &[&str], spec: &str) -> Result<String> {
    git_specs(args, &[spec])
}

/// `base` is the full ID of a commit: the diff then compares it with the working tree, or with
/// the index if `staged`.
fn patch_args(staged: bool, base: Option<&str>) -> Vec<&str> {
    let mut args = vec![
        "diff",
        "--no-color",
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

/// Variables that move the repository, the root or the objects away from what a `.git` in the
/// current directory says. With one of them set, the folder alone cannot tell where the root is.
const ROOT_VARIABLES: [&str; 4] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
];

/// Whether `HEAD` in `gitdir` is one that Git accepts for a repository: `ref: refs/…` or an
/// object ID. Git skips a folder with any other `HEAD`.
fn head_valid(gitdir: &Path) -> bool {
    let mut head = Vec::new();
    let read = std::fs::File::open(gitdir.join("HEAD"))
        .and_then(|file| file.take(256).read_to_end(&mut head));
    if read.is_err() {
        return false;
    }
    match head.strip_prefix(b"ref:") {
        Some(target) => target.trim_ascii_start().starts_with(b"refs/"),
        None => head.len() >= 40 && head[..40].iter().all(u8::is_ascii_hexdigit),
    }
}

/// The common directory of `gitdir`, which holds the objects and refs: the one that the
/// `commondir` file of a linked worktree names (then `true`), or the folder itself.
fn common_dir(gitdir: &Path) -> (PathBuf, bool) {
    match std::fs::read_to_string(gitdir.join("commondir")) {
        Ok(text) => (gitdir.join(text.trim()), true),
        Err(_) => (gitdir.to_path_buf(), false),
    }
}

/// A value of a config file in the simple cases: without quotes it ends at a comment, and in
/// quotes at the closing quote.
fn config_value(value: &str) -> String {
    let value = value.trim();
    match value.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next().unwrap_or("").to_owned(),
        None => value
            .split(['#', ';'])
            .next()
            .unwrap_or("")
            .trim()
            .to_owned(),
    }
}

/// Whether `[core]` in `GITDIR/config` puts the root of the working tree somewhere else than
/// the current directory: `core.worktree` that names another folder (the one of a submodule
/// names its own), or `core.bare`. Includes are not followed, and a file that cannot be read
/// counts as moved: a mistake toward "yes" only costs more Git processes.
fn root_moved(gitdir: &Path) -> bool {
    let mut text = String::new();
    let read = std::fs::File::open(gitdir.join("config"))
        .and_then(|file| file.take(1 << 20).read_to_string(&mut text));
    match read {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return false,
        Err(_) => return true,
    }
    let mut in_core = false;
    for line in text.lines() {
        let mut line = line.trim();
        if let Some(header) = line.strip_prefix('[') {
            let (name, rest) = header.split_once(']').unwrap_or((header, ""));
            in_core = name.trim().eq_ignore_ascii_case("core");
            line = rest.trim();
        }
        if !in_core || line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        let (key, value) = match line.split_once('=') {
            Some((key, value)) => (key.trim(), Some(config_value(value))),
            None => (line, None),
        };
        if key.eq_ignore_ascii_case("worktree") {
            // Relative to the Git directory.
            let same = value.is_some_and(|value| {
                let target = gitdir.join(value).canonicalize();
                matches!((target, Path::new(".").canonicalize()), (Ok(a), Ok(b)) if a == b)
            });
            if !same {
                return true;
            }
        } else if key.eq_ignore_ascii_case("bare") {
            let off = value.as_deref().is_some_and(|value| {
                ["false", "no", "off", "0"]
                    .iter()
                    .any(|off| value.eq_ignore_ascii_case(off))
            });
            if !off {
                return true;
            }
        }
    }
    false
}

/// Whether the current directory holds a repository, a worktree or a submodule, as Git sees
/// it, with the current directory as the root of its working tree. Git skips an empty or old
/// `.git` and goes on to the folder above, so it is not enough that the name exists. A
/// mistake here toward "no" only costs more Git processes; toward "yes" it would turn off the
/// paths from the root.
fn repository_here() -> bool {
    let git = Path::new(".git");
    let Ok(meta) = std::fs::metadata(git) else {
        return false;
    };
    let gitdir = if meta.is_dir() {
        git.to_path_buf()
    } else {
        // A worktree or submodule: a file `gitdir: PATH`.
        let mut text = String::new();
        let read =
            std::fs::File::open(git).and_then(|file| file.take(4096).read_to_string(&mut text));
        let target = text
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("gitdir:"))
            .map(str::trim)
            .filter(|target| !target.is_empty());
        match (read, target) {
            (Ok(_), Some(target)) => PathBuf::from(target),
            _ => return false,
        }
    };
    let (common, linked) = common_dir(&gitdir);
    // The entries that Git needs to take a folder for a repository. Git ignores `core.worktree`
    // and `core.bare` in a linked worktree, which shares the objects and refs of another.
    head_valid(&gitdir)
        && common.join("objects").is_dir()
        && common.join("refs").is_dir()
        && (linked || !root_moved(&gitdir))
}

/// What is staged for `spec`: the diff of the index against HEAD.
fn staged_patch(spec: &str) -> Result<String> {
    git_one(&patch_args(true, None), spec)
}

/// What is staged below these pathspecs, in one Git process: a status, a NUL, a name and a
/// NUL for each file. Conflicts are in it, too.
fn staged_list(specs: &[&str]) -> Result<String> {
    let args = [
        "diff",
        "--cached",
        "--no-ext-diff",
        "--no-textconv",
        "--no-relative",
        "--no-renames",
        "--name-status",
        "-z",
    ];
    git_specs(&args, specs)
}

/// Whether a `staged_list` has more than conflicts.
fn has_staged(list: &str) -> bool {
    let mut statuses = list.split('\0').step_by(2);
    statuses.any(|status| !matches!(status, "" | "U"))
}

/// The line before an unstaged diff if `file` has staged changes, too.
fn staged_note(file: &Path) -> String {
    // Before the first commit, there is nothing to compare with.
    let all = match git_plain(&["rev-parse", "--verify", "--quiet", "HEAD"]) {
        Ok(_) => ", --base HEAD: all changes since HEAD",
        Err(_) => "",
    };
    let path = display(file);
    format!("note: {path} also has staged changes (--staged: only those{all})\n")
}

/// The answer for a path with an empty diff and nothing staged, or `None` if git does not
/// know the path.
fn known(spec: &str, file: &Path) -> Result<Option<String>> {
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
    Ok((!found.is_empty()).then(|| format!("untracked file, no diff: {}", display(file))))
}

/// The merge base that `--base` compares with.
struct Base {
    rev: String,
    /// The full ID of the merge base that `git merge-base` prints first.
    id: String,
    /// How many merge bases there are.
    count: usize,
}

impl Base {
    /// `ID8 (merge base of REV and HEAD)`, which also says if there are several merge bases.
    fn describe(&self) -> String {
        let short = self.id.get(..8).unwrap_or(self.id.as_str());
        let more = if self.count > 1 {
            format!("; the first of {} merge bases", self.count)
        } else {
            String::new()
        };
        format!(
            "{short} (merge base of {} and HEAD{more})",
            shown(&self.rev)
        )
    }
}

/// Whether `text` is the diff of one new file. Its first two lines do not hold a name, so
/// `diff.noprefix`, `diff.mnemonicPrefix` and quoted names do not matter.
fn is_new_file(text: &str) -> bool {
    let mut lines = text.lines();
    lines
        .next()
        .is_some_and(|line| line.starts_with("diff --git "))
        && lines
            .next()
            .is_some_and(|line| line.starts_with("new file mode "))
        && !text.contains("\ndiff --git ")
}

/// The path of `file`, which starts at the current directory, from the repository root, as
/// Git names it in a diff. Below the root, one `git rev-parse --show-prefix` says where the
/// current directory is. A path with `..` is resolved against it; an absolute one has to be
/// below the current directory. `None` for what cannot be placed.
fn here_from_root(file: &Path, at_root: bool) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    if !at_root {
        let text = git_plain(&["rev-parse", "--show-prefix"]).ok()?;
        let prefix = text.trim_end_matches(['\n', '\r']);
        names.extend(
            prefix
                .split('/')
                .filter(|name| !name.is_empty())
                .map(String::from),
        );
    }
    let relative = if file.is_absolute() {
        below_current(file)?
    } else {
        file.to_path_buf()
    };
    for part in relative.components() {
        match part {
            Component::Normal(name) => names.push(name.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                names.pop()?;
            }
            _ => return None,
        }
    }
    (!names.is_empty()).then(|| names.join("/"))
}

/// `file` relative to the current directory, if it is below it.
fn below_current(file: &Path) -> Option<PathBuf> {
    let below = |file: &Path, current: &Path| {
        file.strip_prefix(current)
            .ok()
            .map(|relative| relative.to_path_buf())
    };
    let current = std::env::current_dir().ok()?;
    below(file, &current).or_else(|| {
        // Links in either path hide that one is below the other.
        below(&file.canonicalize().ok()?, &current.canonicalize().ok()?)
    })
}

/// The diff of a new file against the merge base, as the rename that it is: a diff of a path
/// alone cannot pair the file with its old name, which is left out of the path. Only a file
/// that is new gets this, with one more process to find the old name (every rename of the
/// diff, so it reads the whole tree: a pathspec would hide the old name, and Git pairs files
/// only inside it) and one for the diff of both names. `place` gives the path of the new file
/// from the root; it can need a process, which then runs at the same time as the first. A first
/// line names the old name and the base; `git apply` and `patch` skip it, as they do the
/// `note:` of `--file`. Copies are not looked for, and a rename under git's similarity limit,
/// or one that git skips because there are too many files, stays a new file. Without an
/// answer, `None`.
fn renamed(
    staged: bool,
    base: &Base,
    place: impl FnOnce() -> Option<String> + Send,
) -> Option<String> {
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--raw",
        "-z",
        "--no-relative",
        "--find-renames",
        "--diff-filter=R",
    ];
    if staged {
        args.push("--cached");
    }
    args.push(base.id.as_str());
    let (list, new) = std::thread::scope(|s| {
        let new = s.spawn(place);
        let list = git_plain(&args);
        (list, new.join().expect("git thread panicked"))
    });
    let (list, new) = (list.ok()?, new?);
    // `:modes ids R100`, a NUL, the old path, a NUL, the new path, a NUL. The names are plain:
    // no prefix and no quotes.
    let mut fields = list.split('\0');
    let mut old = None;
    while let Some(field) = fields.next() {
        if field.starts_with(':') {
            let from = fields.next()?;
            if fields.next()? == new {
                old = Some(from);
                break;
            }
        }
    }
    let old = old?;
    let specs = [
        format!(":(top,literal){old}"),
        format!(":(top,literal){new}"),
    ];
    let args = patch_args(staged, Some(base.id.as_str()));
    let diff = git_specs(&args, &[specs[0].as_str(), specs[1].as_str()]).ok()?;
    diff.contains("\nrename from ").then(|| {
        format!(
            "note: renamed from {} since the base {}\n{diff}",
            shown(old),
            base.describe()
        )
    })
}

/// `text`, or with `--base` the rename that it is, see `renamed`. A folder can also have the
/// diff of one new file, so `place` gives the whole path of the file that was asked for, and
/// only a new file with that path is looked up.
fn with_rename(
    text: String,
    place: impl FnOnce() -> Option<String> + Send,
    staged: bool,
    base: Option<&Base>,
) -> String {
    let Some(base) = base.filter(|_| is_new_file(&text)) else {
        return text;
    };
    match renamed(staged, base, place) {
        Some(better) => better,
        None => text,
    }
}

/// A whole row of the list, `old -> new`, stands for the rename: the changes of both names, read
/// from the repository root as the list names them, in one diff against HEAD (the index with
/// `--staged`, the base with `--base`). Used only if no file has that name. A name that holds
/// ` -> ` itself is not split, and an answer that git cannot give is none.
fn row_diff(file: &Path, staged: bool, base: Option<&Base>) -> Option<String> {
    let text = file.to_string_lossy();
    let mut parts = text.split(" -> ");
    let (old, new, None) = (parts.next()?, parts.next()?, parts.next()) else {
        return None;
    };
    // Without a name, the pathspec would mean the whole repository.
    let spec = |name: &str| {
        let name = from_root(Path::new(name)).filter(|name| !name.is_empty())?;
        Some(format!(":(top,literal){name}"))
    };
    let specs = [spec(old)?, spec(new)?];
    let against = match (base, staged) {
        (Some(base), _) => Some(base.id.as_str()),
        (None, true) => None,
        (None, false) => Some("HEAD"),
    };
    let args = patch_args(staged, against);
    let diff = git_specs(&args, &[specs[0].as_str(), specs[1].as_str()]).ok()?;
    (!diff.is_empty()).then_some(diff)
}

/// `--file`: PATH starts at the current directory or, if git knows nothing there, at the
/// repository root, as the list prints it. Both are read as plain names, not as patterns.
///
/// Without `--staged`, the diff is the working tree against the index. If it is empty, what is
/// staged for the path is shown instead: tracked content in the working tree then equals the
/// index. A file that was only removed from the index still shows its staged deletion. If
/// neither is empty, a first line says that there are staged changes, too. With `base` (the merge base), the diff is that commit against the working tree, or the index
/// with `--staged`; it already holds what is staged.
fn file_diff(file: &Path, staged: bool, base: Option<&Base>) -> Result<String> {
    let in_diff = staged || base.is_some();
    let here = format!(":(literal){}", file.to_string_lossy());
    // With a repository here, both readings are the same, unless the caller chose another one.
    let at_root = ROOT_VARIABLES
        .iter()
        .all(|name| std::env::var_os(name).is_none())
        && repository_here();
    let top = from_root(file)
        .filter(|_| !at_root)
        .map(|path| format!(":(top,literal){path}"));
    let args = patch_args(staged, base.map(|base| base.id.as_str()));
    let args = args.as_slice();
    let specs: Vec<&str> = [here.as_str()].into_iter().chain(top.as_deref()).collect();
    // Below the root, changes of the other file matter for every answer, and so does what is
    // staged at either place, so all of this runs concurrently.
    let (text, other, list) = std::thread::scope(|s| {
        let list = (!in_diff).then(|| s.spawn(|| staged_list(&specs)));
        let other = top
            .as_deref()
            .map(|top| s.spawn(move || git_one(args, top)));
        let text = git_one(args, &here);
        (
            text,
            other.map(|thread| thread.join().expect("git thread panicked")),
            list.map(|thread| thread.join().expect("git thread panicked")),
        )
    });
    let text = text?;
    // Diffs name their file from the root, so equal ones are of the same file.
    let note_for = |answer: &str, other: &str| {
        if other.is_empty() || other == answer {
            return String::new();
        }
        let path = display(file);
        format!(
            "note: {path} was read from the current directory; {path} at the repository \
             root has changes (run there to see them)\n"
        )
    };
    if !text.is_empty() {
        let other = other.and_then(|other| other.ok()).unwrap_or_default();
        let mut note = note_for(&text, &other);
        let mut staged_too = matches!(&list, Some(Ok(list)) if has_staged(list));
        if staged_too && top.is_some() {
            // It can be at the other place.
            staged_too = staged_list(&[here.as_str()]).is_ok_and(|list| has_staged(&list));
        }
        if staged_too {
            note.push_str(&staged_note(file));
        }
        let text = with_rename(text, || here_from_root(file, at_root), staged, base);
        return Ok(format!("{note}{text}"));
    }
    let mut other = other.transpose()?.unwrap_or_default();
    // What is staged for the path, here and at the root. The list tells that nothing is.
    let list = list.transpose()?.unwrap_or_default();
    let (mut staged_here, mut staged_top) = (String::new(), String::new());
    if !list.is_empty() {
        staged_here = staged_patch(&here)?;
        if let Some(top) = &top {
            staged_top = staged_patch(top)?;
        }
    }
    let mut top_note = false;
    if other.is_empty() {
        other = staged_top;
    } else {
        // A conflict has no patch.
        top_note = staged_top
            .lines()
            .any(|line| line.starts_with("diff --git "));
    }
    let on_disk = std::fs::symlink_metadata(file).ok();
    let answer = if !staged_here.is_empty() {
        Some(staged_here)
    } else if on_disk.as_ref().is_some_and(|found| found.is_dir()) {
        Some(NO_CHANGES.into())
    } else {
        known(&here, file)?
    };
    if let Some(answer) = answer {
        return Ok(format!("{}{answer}", note_for(&answer, &other)));
    }
    if !other.is_empty() {
        // It was read from the root, so its whole name is known.
        let mut note = String::new();
        if top_note {
            note = staged_note(file);
        }
        return Ok(note + &with_rename(other, || from_root(file), staged, base));
    }
    if let Some(top) = &top {
        if let Some(answer) = known(top, file)? {
            return Ok(answer);
        }
    }
    // No file has this name, so a row of the list, patterns and pathspec magic keep working.
    if let Some(diff) = row_diff(file, staged, base) {
        return Ok(diff);
    }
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
        let range = format!("{}..HEAD", base.id);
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

/// Whether `rev` is `REV:path`, `:path` or `:N:path`: it names a file, a folder or a submodule
/// entry of a tree, never a revision. `:/text` is a search for a commit. A colon inside `{…}`
/// belongs to a date or a pattern, as in `HEAD@{yesterday 10:00}`; a name of a ref has none.
fn names_a_path(rev: &str) -> bool {
    if rev.starts_with(":/") {
        return false;
    }
    let mut depth = 0usize;
    for c in rev.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

/// How many objects a short ID matches, from `git rev-parse --disambiguate`, which does not
/// depend on the language or the version of git's messages. 0 if `rev` is no short ID.
fn short_id_matches(rev: &str) -> usize {
    // Git needs at least 4 digits, and a full ID is no prefix.
    if !(4..40).contains(&rev.len()) || !rev.bytes().all(|c| c.is_ascii_hexdigit()) {
        return 0;
    }
    let option = format!("--disambiguate={rev}");
    git_plain(&["rev-parse", option.as_str()]).map_or(0, |text| {
        text.lines().filter(|line| !line.trim().is_empty()).count()
    })
}

/// Why `rev` does not name a commit. Needs a few more git calls, which only an error pays.
fn unusable(rev: &str, error: Error) -> Error {
    // `rev-parse` accepts every full ID, also one of an object that is not here.
    let found = git_plain(&["rev-parse", "--verify", rev])
        .is_ok_and(|id| git_plain(&["cat-file", "-e", id.trim()]).is_ok());
    if found {
        return input(format!("{} is not a commit", shown(rev)));
    }
    let matches = short_id_matches(rev);
    if matches > 1 {
        return input(format!(
            "ambiguous short ID: {} matches {matches} objects",
            shown(rev)
        ));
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

/// The answer for `git merge-base` with exit code 1: no common history.
fn no_common_ancestor(rev: &str) -> Error {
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

/// The answer for a `git merge-base ID HEAD` that failed with another code than 1.
fn merge_base_failed(rev: &str, id: &str, error: Error) -> Error {
    let head = ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"];
    if git_plain(&head).is_err() {
        return input("HEAD has no commits yet");
    }
    // Whatever gave the ID, a commit is what git could not find.
    if git_plain(&["cat-file", "-t", id]).is_ok_and(|kind| kind.trim() != "commit") {
        return input(format!("{} is not a commit", shown(rev)));
    }
    error
}

/// The merge base of `rev` and HEAD. With several merge bases (after merges that cross), it is
/// the one `git merge-base` prints, which is the first line of `git merge-base --all`. Nothing
/// is fetched.
fn merge_base(rev: &str) -> Result<Base> {
    check_rev(rev)?;
    if names_a_path(rev) {
        // `^{commit}` would become a part of the path, and could find another file.
        return Err(match git_plain(&["rev-parse", "--verify", rev]) {
            Ok(_) => input(format!("{} is not a commit", shown(rev))),
            Err(error) => unusable(rev, error),
        });
    }
    // `:/text` takes everything after it as the text to search for, and finds commits only.
    let query = if rev.starts_with(":/") {
        rev.to_owned()
    } else {
        format!("{rev}^{{commit}}")
    };
    let id = git_plain(&["rev-parse", "--verify", query.as_str()])
        .map_err(|error| unusable(rev, error))?;
    let id = id.trim();
    // `^REV` excludes commits, and git prints `^ID` for it.
    if !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(input(format!(
            "unknown or ambiguous revision: {}",
            shown(rev)
        )));
    }
    let found = git_answer(&["merge-base", "--all", id, "HEAD"])
        .map_err(|error| merge_base_failed(rev, id, error))?;
    let mut ids = found
        .text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let Some(first) = ids.next().filter(|_| found.code == 0) else {
        return Err(no_common_ancestor(rev));
    };
    Ok(Base {
        rev: rev.to_owned(),
        id: first.to_owned(),
        count: 1 + ids.count(),
    })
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
/// tree (to the index with `staged`), one row per file with Git's one-letter status, as
/// `--staged` prints it. A line first names the merge base. Git runs for the status and the
/// changes at the same time.
fn base_list(paths: &[PathBuf], rev: &str, staged: bool) -> Result<String> {
    check_rev(rev)?;
    let (status, changes) = std::thread::scope(|s| {
        let status = s.spawn(|| git(status_command(), paths));
        let changes = merge_base(rev).and_then(|base| {
            let args = summary_args(staged, &base.id);
            Ok((git(args, paths)?, base))
        });
        (status.join().expect("git thread panicked"), changes)
    });
    let (changes, base) = changes?;
    let status = status?;
    let (untracked, conflicts) = untracked_and_conflicts(&status);
    let mut rows = summary_rows(&changes, &conflicts);
    rows.insert(0, format!("base: {}", base.describe()));
    rows.push(format!("untracked: {untracked}"));
    Ok(rows.join("\n"))
}

fn summary_args(staged: bool, rev: &str) -> Vec<String> {
    let mut args = patch_args(staged, None);
    args.extend(["--raw", "--numstat", "-z", rev]);
    args.into_iter().map(String::from).collect()
}

fn summary_rows(changes: &str, conflicts: &BTreeSet<&str>) -> Vec<String> {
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
    // Against the index, git may name a conflicted path once for each of its stages.
    rows.dedup();
    rows
}

/// Keep the existing positional path filters. Only the first argument can name a range.
pub fn split_range(paths: &[PathBuf]) -> (Option<&str>, &[PathBuf]) {
    if let Some((first, rest)) = paths.split_first() {
        if let Some(range) = first.to_str().filter(|arg| {
            arg.contains("..")
                && !["./", "../", ".\\", "..\\"]
                    .iter()
                    .any(|prefix| arg.starts_with(prefix))
                && !first.is_absolute()
                && !first.exists()
        }) {
            return (Some(range), rest);
        }
    }
    (None, paths)
}

pub fn range(range: &str, paths: &[PathBuf], file: Option<&Path>) -> Result<Body> {
    if range.starts_with('-') {
        return Err(input("a diff range cannot start with '-'"));
    }
    if let Some(file) = file {
        let args = patch_args(false, Some(range));
        let here = format!(":(literal){}", file.to_string_lossy());
        let mut text = git_one(&args, &here)?;
        if text.is_empty() {
            if let Some(top) = from_root(file) {
                text = git_one(&args, &format!(":(top,literal){top}"))?;
            }
        }
        return Ok(Body::text(if text.is_empty() {
            NO_CHANGES.into()
        } else {
            text
        }));
    }
    let changes = git(summary_args(false, range), paths)?;
    let rows = summary_rows(&changes, &BTreeSet::new());
    Ok(list_body(rows, "changed files", NO_CHANGES))
}

pub fn conflicts(paths: &[PathBuf], file: Option<&Path>) -> Result<Body> {
    let args = [
        "diff",
        "--no-relative",
        "--name-only",
        "--diff-filter=U",
        "-z",
    ];
    let names = if let Some(file) = file {
        git_one(&args, &format!(":(literal){}", file.to_string_lossy()))?
    } else {
        git(args.into_iter().map(String::from).collect(), paths)?
    };
    if names.is_empty() {
        return Ok(list_body(Vec::new(), "conflicted files", "no conflicts"));
    }
    let root = git_plain(&["rev-parse", "--show-toplevel"])?;
    let root = Path::new(root.trim_end_matches(['\r', '\n']));
    let rows = names
        .split_terminator('\0')
        .map(|name| {
            let path = root.join(name);
            let ranges = std::fs::symlink_metadata(&path)
                .ok()
                .filter(|meta| meta.is_file())
                .and_then(|_| load_text(&path).ok())
                .map_or_else(Vec::new, |text| marker_ranges(&text));
            let locations = if ranges.is_empty() {
                "no conflict markers".into()
            } else {
                ranges
                    .iter()
                    .map(|(start, end)| format!("L{start}-L{end}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let name = if name.chars().any(char::is_control) {
                format!("{name:?}")
            } else {
                name.into()
            };
            format!("{name}  U  {locations}")
        })
        .collect();
    Ok(list_body(rows, "conflicted files", "no conflicts"))
}

fn list_body(rows: Vec<String>, label: &str, empty: &str) -> Body {
    let count = rows.len();
    let text = if rows.is_empty() {
        empty.into()
    } else {
        rows.join("\n")
    };
    Body {
        text,
        summary: Some(format!("{count} {label}")),
        total: Some(count),
        ..Default::default()
    }
}

fn marker_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut open = Vec::new();
    let mut ranges = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line_no = index + 1;
        let Some(marker @ (b'<' | b'=' | b'>')) = line.bytes().next() else {
            continue;
        };
        let size = line.bytes().take_while(|&byte| byte == marker).count();
        if size < 7 {
            continue;
        }
        let rest = &line[size..];
        match marker {
            b'<' if rest.is_empty() || rest.starts_with(' ') => open.push((line_no, size, false)),
            b'=' if rest.is_empty() => {
                if let Some((_, _, separated)) =
                    open.last_mut().filter(|(_, width, _)| *width == size)
                {
                    *separated = true;
                }
            }
            b'>' if (rest.is_empty() || rest.starts_with(' '))
                && open.last().is_some_and(|(_, width, _)| *width == size) =>
            {
                let (start, _, separated) = open.pop().expect("matching opening marker");
                if separated {
                    ranges.push((start, line_no));
                }
            }
            _ => {}
        }
    }
    ranges.sort_unstable();
    ranges
}

/// `base` is the REV of `--base`: what changed since its merge base with HEAD, up to the
/// working tree, or up to the index with `staged`.
pub fn run(
    paths: &[PathBuf],
    file: Option<&Path>,
    staged: bool,
    base: Option<&str>,
) -> Result<String> {
    if let Some(rev) = base {
        let Some(file) = file else {
            return base_list(paths, rev, staged);
        };
        let base = merge_base(rev)?;
        return file_diff(file, staged, Some(&base));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_file_is_told_without_its_name() {
        let plain = "diff --git a/x b/x\nnew file mode 100644\nindex 0000000..1111111\n";
        assert!(is_new_file(plain));
        // Other prefixes and quoted names.
        assert!(is_new_file("diff --git x x\nnew file mode 100644\n"));
        assert!(is_new_file(
            "diff --git c/\"a\tb\" w/\"a\tb\"\nnew file mode 100644\n"
        ));
        assert!(!is_new_file(
            "diff --git a/x b/x\nindex 1111111..2222222 100644\n"
        ));
        assert!(!is_new_file(&format!(
            "{plain}diff --git a/y b/y\nnew file mode 100644\n"
        )));
        assert!(!is_new_file(""));
    }

    #[test]
    fn a_config_value_ends_at_a_comment_or_a_quote() {
        assert_eq!(config_value(" ../.. # up"), "../..");
        assert_eq!(config_value("\"a b\" ; c"), "a b");
        assert_eq!(config_value(""), "");
    }

    #[test]
    fn head_names_a_ref_or_an_id() {
        let dir = tempfile::tempdir().unwrap();
        let check = |text: &str| {
            std::fs::write(dir.path().join("HEAD"), text).unwrap();
            head_valid(dir.path())
        };
        assert!(check("ref: refs/heads/main\n"));
        assert!(check(&"a1".repeat(20)));
        assert!(!check(""));
        assert!(!check("garbage\n"));
        assert!(!check("ref: heads/main\n"));
        assert!(!head_valid(&dir.path().join("missing")));
    }

    #[test]
    fn a_worktree_setting_moves_the_root_unless_it_names_this_folder() {
        let dir = tempfile::tempdir().unwrap();
        let moved = |text: &str| {
            std::fs::write(dir.path().join("config"), text).unwrap();
            root_moved(dir.path())
        };
        assert!(!moved("[core]\n\tbare = false\n\tfilemode = true\n"));
        assert!(moved("[core]\n\tbare = true\n"));
        assert!(moved("[core]\n\tbare\n"));
        assert!(moved("[core]\n\tworktree = ../elsewhere\n"));
        // Only `[core]` counts.
        assert!(!moved(
            "[remote \"o\"]\n\tworktree = x\n[core]\n\tbare = no\n"
        ));
        let here = std::env::current_dir().unwrap();
        assert!(!moved(&format!(
            "[core]\nworktree = \"{}\"\n",
            here.display()
        )));
        assert!(!root_moved(&dir.path().join("missing")));
    }

    #[test]
    fn a_path_is_placed_from_the_root() {
        let place = |path: &str| here_from_root(Path::new(path), true);
        assert_eq!(place("a/b.txt").as_deref(), Some("a/b.txt"));
        assert_eq!(place("./a/../b.txt").as_deref(), Some("b.txt"));
        assert_eq!(place("../b.txt"), None);
        assert_eq!(place("."), None);
        let absolute = std::env::current_dir().unwrap().join("a").join("b.txt");
        assert_eq!(here_from_root(&absolute, true).as_deref(), Some("a/b.txt"));
    }
}
