use crate::{
    files::{display, load_text},
    input,
    paging::Body,
    process, Error, Result,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fmt::Write as _,
    io::Read,
    path::{Component, Path, PathBuf},
};

mod group;
mod index;
pub(crate) use group::file_patches;
pub(crate) mod semantic;

const NO_CHANGES: &str = "no changes";
const EMPTY_TREE_SHA1: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const EMPTY_TREE_SHA256: &str = "6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321";

fn git(args: Vec<String>, paths: &[PathBuf]) -> Result<String> {
    let mut all = Vec::with_capacity(args.len() + paths.len() + 2);
    all.push("--no-optional-locks".into());
    all.extend(args);
    all.push("--".into());
    all.extend(paths.iter().map(|p| p.to_string_lossy().into_owned()));
    Ok(process::git(&all)?.text)
}

/// Runs git without a `--` and without paths.
fn git_plain(args: &[&str]) -> Result<String> {
    let mut all = Vec::with_capacity(args.len() + 1);
    all.push("--no-optional-locks".into());
    all.extend(args.iter().map(|arg| String::from(*arg)));
    Ok(process::git(&all)?.text)
}

/// Like `git_plain`, but exit code 1 is an answer and not an error, so it is found without
/// reading what git printed on the error stream.
fn git_answer(args: &[&str]) -> Result<process::Captured> {
    let mut all = Vec::with_capacity(args.len() + 1);
    all.push("--no-optional-locks".into());
    all.extend(args.iter().map(|arg| String::from(*arg)));
    process::git_exit(&all, &[1])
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

#[derive(Debug, PartialEq)]
enum Head {
    Unresolved,
    Id(String),
}

fn head_id(bytes: &[u8]) -> Head {
    let trimmed = bytes.trim_ascii();
    if matches!(trimmed.len(), 40 | 64) && trimmed.iter().all(u8::is_ascii_hexdigit) {
        Head::Id(String::from_utf8_lossy(trimmed).into_owned())
    } else {
        Head::Unresolved
    }
}

/// Unborn, packed and reftable refs can be valid even without a loose ID.
/// An ID here is a hint. Git still resolves the authoritative merge base.
fn head_state(gitdir: &Path, common: &Path) -> Option<Head> {
    let mut head = Vec::new();
    std::fs::File::open(gitdir.join("HEAD"))
        .and_then(|file| file.take(256).read_to_end(&mut head))
        .ok()?;
    match head.strip_prefix(b"ref:") {
        Some(target) => {
            let target = target.trim_ascii();
            if !target.starts_with(b"refs/") {
                return None;
            }
            let loose = std::str::from_utf8(target)
                .ok()
                .filter(|rel| {
                    Path::new(rel)
                        .components()
                        .all(|part| matches!(part, Component::Normal(_)))
                })
                .and_then(|rel| {
                    let mut oid = Vec::new();
                    std::fs::File::open(common.join(rel))
                        .and_then(|file| file.take(128).read_to_end(&mut oid))
                        .ok()
                        .map(|_| head_id(&oid))
                })
                .unwrap_or(Head::Unresolved);
            Some(loose)
        }
        None => (head.len() >= 40 && head[..40].iter().all(u8::is_ascii_hexdigit))
            .then(|| head_id(&head)),
    }
}

/// Whether `HEAD` in `gitdir` is one that Git accepts for a repository: `ref: refs/…` or an
/// object ID. Git skips a folder with any other `HEAD`.
#[cfg(test)]
fn head_valid(gitdir: &Path) -> bool {
    head_state(gitdir, gitdir).is_some()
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

enum RepoHere {
    No,
    Yes {
        gitdir: PathBuf,
        common: PathBuf,
        head_commit: Head,
    },
}

impl RepoHere {
    fn is_here(&self) -> bool {
        matches!(self, Self::Yes { .. })
    }

    fn has_head_commit(&self) -> bool {
        matches!(
            self,
            Self::Yes {
                head_commit: Head::Id(_),
                ..
            }
        )
    }

    fn index_matches_head(&self) -> bool {
        match self {
            Self::Yes {
                gitdir,
                common,
                head_commit: Head::Id(oid),
            } => index::matches_head(gitdir, common, oid),
            _ => false,
        }
    }
}

/// Whether the current directory holds a repository, a worktree or a submodule, as Git sees
/// it, with the current directory as the root of its working tree. Git skips an empty or old
/// `.git` and goes on to the folder above, so it is not enough that the name exists. A
/// mistake here toward "no" only costs more Git processes; toward "yes" it would turn off the
/// paths from the root.
fn repository_state_here() -> RepoHere {
    let git = Path::new(".git");
    let Ok(meta) = std::fs::metadata(git) else {
        return RepoHere::No;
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
            _ => return RepoHere::No,
        }
    };
    let (common, linked) = common_dir(&gitdir);
    // The entries that Git needs to take a folder for a repository. Git ignores `core.worktree`
    // and `core.bare` in a linked worktree, which shares the objects and refs of another.
    let Some(head_commit) = head_state(&gitdir, &common) else {
        return RepoHere::No;
    };
    if common.join("objects").is_dir()
        && common.join("refs").is_dir()
        && (linked || !root_moved(&gitdir))
    {
        RepoHere::Yes {
            gitdir,
            common,
            head_commit,
        }
    } else {
        RepoHere::No
    }
}

/// Whether the current directory is safely known to be the root of the active Git working tree.
pub(crate) fn at_repo_root() -> bool {
    ROOT_VARIABLES
        .iter()
        .all(|name| std::env::var_os(name).is_none())
        && repository_state_here().is_here()
}

/// Whether we are at the repo root and `.git/index` is proven identical to `HEAD`'s tree.
fn clean_index_here() -> bool {
    ROOT_VARIABLES
        .iter()
        .all(|name| std::env::var_os(name).is_none())
        && repository_state_here().index_matches_head()
}

/// What is staged for `spec`: the diff of the index against HEAD.
fn staged_patch(spec: &str) -> Result<String> {
    git_one(&patch_args(true, None), spec)
}

/// What is staged for a single non-directory `spec`: `--raw --no-abbrev --patch` in one Git
/// process so a staged-only file needs no second `git diff --cached` call, while an unchanged
/// file still writes nothing.
fn staged_raw_patch(spec: &str) -> Result<String> {
    let mut args = patch_args(true, None);
    args.extend(["--raw", "--no-abbrev", "--patch"]);
    git_one(&args, spec)
}

/// Splits `git diff --raw --no-abbrev --patch` output into its leading `:` raw header lines and
/// the exact unified diff patch that follows the blank separator line.
fn split_raw_patch(output: &str) -> (&str, &str) {
    if output.is_empty() {
        return ("", "");
    }
    let bytes = output.as_bytes();
    let mut at = 0;
    while at < bytes.len() && bytes[at] == b':' {
        match bytes[at..].iter().position(|&b| b == b'\n') {
            Some(len) => at += len + 1,
            None => return (output, ""),
        }
    }
    let raw = &output[..at];
    let rest = &output[at..];
    let patch = rest
        .strip_prefix("\n")
        .or_else(|| rest.strip_prefix("\r\n"))
        .unwrap_or(rest);
    (raw, patch)
}

/// `None` when `raw` (from `git diff --cached --raw --no-abbrev --patch`) has no staged changes
/// besides conflicts. Otherwise `Some(true)` if any status proves HEAD exists.
fn staged_raw_head(raw: &str) -> Option<bool> {
    let mut found = false;
    let mut needs_head = false;
    for line in raw.lines() {
        let Some((head, _)) = line.split_once('\t') else {
            continue;
        };
        let Some(status) = head.rsplit(' ').next().and_then(|code| code.chars().next()) else {
            continue;
        };
        if status == 'U' {
            continue;
        }
        found = true;
        needs_head |= matches!(status, 'M' | 'D' | 'T' | 'R' | 'C');
    }
    found.then_some(needs_head)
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

/// `None` when there are no staged changes besides conflicts. A change other than an
/// addition proves there is a HEAD: before the first commit, the diff uses an empty tree.
fn staged_head(list: &str) -> Option<bool> {
    let mut statuses = list
        .split_terminator('\0')
        .step_by(2)
        .filter(|status| *status != "U");
    let first = statuses.next()?;
    let needs_head = |status| matches!(status, "M" | "D" | "T" | "R" | "C");
    Some(needs_head(first) || statuses.any(needs_head))
}

#[derive(Default)]
struct StagedClass {
    /// Non-conflict staged status for `here` when unambiguous.
    here_head: Option<bool>,
    /// Set when an entry could belong to either `here` or `top`, requiring a `here`-only probe.
    here_ambiguous: bool,
    /// Whether `staged_patch(&here)` can be non-empty.
    need_here_patch: bool,
    /// Whether `staged_patch(top)` can be non-empty.
    need_top_patch: bool,
    /// Non-conflict staged status for `top` (`Some(head_known)` if staged changes exist).
    top_head: Option<bool>,
}

/// Classifies NUL-separated `(status, repo_relative_path)` pairs from a combined
/// `staged_list(&[here, top])` against `root_path`. When `cwd_is_subdir` is true, an exact
/// match to `root_path` belongs exclusively to `top`.
fn classify_staged_list(list: &str, root_path: &str, cwd_is_subdir: bool) -> StagedClass {
    let mut out = StagedClass::default();
    let mut fields = list.split_terminator('\0');
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        let exact_top = path == root_path;
        let under_top = path
            .strip_prefix(root_path)
            .is_some_and(|rest| rest.starts_with('/'));
        let is_conflict = status == "U";
        let needs_head = matches!(status, "M" | "D" | "T" | "R" | "C");
        if exact_top || under_top {
            out.need_top_patch = true;
            if !is_conflict {
                out.top_head = Some(out.top_head.unwrap_or(false) || needs_head);
            }
        }
        if !exact_top && !under_top {
            out.need_here_patch = true;
            if !is_conflict {
                out.here_head = Some(out.here_head.unwrap_or(false) || needs_head);
            }
        } else if under_top || !cwd_is_subdir {
            out.need_here_patch = true;
            if !is_conflict {
                out.here_ambiguous = true;
            }
        }
    }
    out
}

enum StagedProbe {
    RawPatch(String),
    NameStatus(String),
}

/// The line before an unstaged diff if `file` has staged changes, too.
fn staged_note(file: &Path, head_known: bool) -> String {
    // Before the first commit, there is nothing to compare with.
    let all = if head_known || git_plain(&["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok() {
        ", --base HEAD: all changes since HEAD"
    } else {
        ""
    };
    let path = display(file);
    format!("note: {path} also has staged changes (--staged: only those{all})\n")
}

/// Evaluates `ls-files -t -z --cached --others --directory` entries for one path.
fn known_answer<'a>(entries: impl Iterator<Item = &'a str>, file: &Path) -> Option<String> {
    let mut any = false;
    for entry in entries {
        any = true;
        // `?` marks what is untracked or ignored, and a final `/` a whole directory of it.
        if !entry.starts_with('?') || entry.ends_with('/') {
            return Some(NO_CHANGES.into());
        }
    }
    any.then(|| format!("untracked file, no diff: {}", display(file)))
}

/// The answer for a path with an empty diff and nothing staged, or `None` if git does not
/// know the path.
fn known(spec: &str, file: &Path) -> Result<Option<String>> {
    let found = known_entries(&[spec])?;
    Ok(known_answer(
        found.split('\0').filter(|entry| !entry.is_empty()),
        file,
    ))
}

fn known_entries(specs: &[&str]) -> Result<String> {
    let list = [
        "ls-files",
        "-t",
        "-z",
        "--cached",
        "--others",
        "--directory",
    ];
    git_specs(&list, specs)
}

/// Probes both `here` and `top` in one `git ls-files` call, returning `here`'s answer first so
/// a local untracked/tracked file still wins over a repository-root file of the same name.
fn known_here_or_top(
    here: &str,
    top: &str,
    root_path: &str,
    file: &Path,
) -> Result<Option<String>> {
    let found = known_entries(&[here, top])?;
    if found.is_empty() {
        return Ok(None);
    }
    let mut here_entries = Vec::new();
    let mut top_entries = Vec::new();
    for entry in found.split('\0').filter(|entry| !entry.is_empty()) {
        let path = entry.get(2..).unwrap_or("");
        let is_here = path == root_path
            || path
                .strip_prefix(root_path)
                .is_some_and(|rest| rest.starts_with('/'));
        if is_here {
            here_entries.push(entry);
        } else {
            top_entries.push(entry);
        }
    }
    if let Some(answer) = known_answer(here_entries.into_iter(), file) {
        return Ok(Some(answer));
    }
    Ok(known_answer(top_entries.into_iter(), file))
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

/// Overlap ls-files for files older than the last HEAD update. The index
/// timestamp also advances on git add, so it would penalize staged-only
/// changes. This hint never determines whether a file is tracked or clean.
fn prefetch_known(meta: &std::fs::Metadata) -> bool {
    if !meta.is_file()
        || std::env::var_os("BYKIT_GIT").is_some()
        || std::env::var_os("GIT_INDEX_FILE").is_some()
    {
        return false;
    }
    let log = std::fs::metadata(".git/logs/HEAD").and_then(|m| m.modified());
    matches!((meta.modified(), log), (Ok(file), Ok(log)) if file < log)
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
    let args = patch_args(staged, base.map(|base| base.id.as_str()));
    let args = args.as_slice();
    // The current-directory patch does not depend on repository discovery. Start Git before
    // checking .git so those filesystem reads are off the patch's startup path.
    let mut prefetched = None;
    let (text, other, staged_probe, repo_here, on_disk, root_path, top) = std::thread::scope(|s| {
        let text = s.spawn(|| git_one(args, &here));
        let root_path = from_root(file);
        let check_repo = root_path.is_some() || base.is_some() || !in_diff;
        let repo_here = if check_repo
            && ROOT_VARIABLES
                .iter()
                .all(|name| std::env::var_os(name).is_none())
        {
            repository_state_here()
        } else {
            RepoHere::No
        };
        let at_root = repo_here.is_here();
        let top = root_path
            .as_deref()
            .filter(|_| !at_root)
            .map(|path| format!(":(top,literal){path}"));
        let other = top.clone().map(|top| s.spawn(move || git_one(args, &top)));
        let on_disk = std::fs::symlink_metadata(file).ok();
        let lookup = (!in_diff && at_root && on_disk.as_ref().is_some_and(prefetch_known))
            .then(|| s.spawn(|| known(&here, file)));
        let clean_index = !in_diff && top.is_none() && repo_here.index_matches_head();
        let staged_probe = (!in_diff && !clean_index).then(|| {
            if top.is_none() && !on_disk.as_ref().is_some_and(std::fs::Metadata::is_dir) {
                staged_raw_patch(&here).map(StagedProbe::RawPatch)
            } else {
                let specs: Vec<&str> = [here.as_str()].into_iter().chain(top.as_deref()).collect();
                staged_list(&specs).map(StagedProbe::NameStatus)
            }
        });
        prefetched = lookup.map(|thread| thread.join().expect("git thread panicked"));
        (
            text.join().expect("git thread panicked"),
            other.map(|thread| thread.join().expect("git thread panicked")),
            staged_probe,
            repo_here,
            on_disk,
            root_path,
            top,
        )
    });
    let at_root = repo_here.is_here();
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
        let (other_ok, other) = match other {
            Some(Ok(other)) => (true, other),
            Some(Err(_)) => (false, String::new()),
            None => (true, String::new()),
        };
        let mut note = note_for(&text, &other);
        let head_known = match staged_probe.and_then(Result::ok) {
            Some(StagedProbe::RawPatch(raw_patch)) => {
                let (raw, _) = split_raw_patch(&raw_patch);
                staged_raw_head(raw)
            }
            Some(StagedProbe::NameStatus(list)) => {
                if top.is_none() {
                    staged_head(&list)
                } else if !other_ok {
                    staged_head(&list).and_then(|_| {
                        staged_head(&staged_list(&[here.as_str()]).unwrap_or_default())
                    })
                } else {
                    let root_name = root_path.as_deref().unwrap_or("");
                    let class = classify_staged_list(&list, root_name, other != text);
                    if class.here_ambiguous {
                        staged_head(&staged_list(&[here.as_str()]).unwrap_or_default())
                    } else {
                        class.here_head
                    }
                }
            }
            None => None,
        };
        if let Some(head_known) = head_known {
            note.push_str(&staged_note(
                file,
                head_known || repo_here.has_head_commit(),
            ));
        }
        let text = with_rename(text, || here_from_root(file, at_root), staged, base);
        return Ok(format!("{note}{text}"));
    }
    let mut other = other.transpose()?.unwrap_or_default();
    // What is staged for the path, here and at the root. The probe tells when nothing is.
    let (mut staged_here, mut staged_top) = (String::new(), String::new());
    let mut top_note_head: Option<bool> = None;
    match staged_probe.transpose()? {
        Some(StagedProbe::RawPatch(raw_patch)) => {
            let (_, patch) = split_raw_patch(&raw_patch);
            staged_here = patch.to_owned();
        }
        Some(StagedProbe::NameStatus(list)) if !list.is_empty() => {
            if let (Some(top), Some(root_name)) = (&top, root_path.as_deref()) {
                let cwd_is_subdir = !other.is_empty();
                let class = classify_staged_list(&list, root_name, cwd_is_subdir);
                let need_here = class.need_here_patch;
                let need_top = other.is_empty() && class.need_top_patch;
                if !other.is_empty() {
                    top_note_head = class.top_head;
                }
                match (need_here, need_top) {
                    (true, true) => {
                        let (here_res, top_res) = std::thread::scope(|s| {
                            let here_res = s.spawn(|| staged_patch(&here));
                            let top_res = staged_patch(top);
                            (here_res.join().expect("git thread panicked"), top_res)
                        });
                        staged_here = here_res?;
                        staged_top = top_res?;
                    }
                    (true, false) => staged_here = staged_patch(&here)?,
                    (false, true) => staged_top = staged_patch(top)?,
                    (false, false) => {}
                }
            } else {
                staged_here = staged_patch(&here)?;
            }
        }
        Some(StagedProbe::NameStatus(_)) | None => {}
    }
    if other.is_empty() {
        other = staged_top;
    } else if top_note_head.is_none()
        && staged_top
            .lines()
            .any(|line| line.starts_with("diff --git "))
    {
        top_note_head = Some(false);
    }
    let answer = if !staged_here.is_empty() {
        Some(staged_here)
    } else if on_disk.as_ref().is_some_and(|found| found.is_dir()) {
        Some(NO_CHANGES.into())
    } else if other.is_empty() {
        if let (Some(top), Some(root_name)) = (&top, root_path.as_deref()) {
            known_here_or_top(&here, top, root_name, file)?
        } else {
            prefetched.unwrap_or_else(|| known(&here, file))?
        }
    } else {
        known(&here, file)?
    };
    if let Some(answer) = answer {
        return Ok(format!("{}{answer}", note_for(&answer, &other)));
    }
    if !other.is_empty() {
        // It was read from the root, so its whole name is known.
        let mut note = String::new();
        if let Some(head_known) = top_note_head {
            note = staged_note(file, head_known || repo_here.has_head_commit());
        }
        return Ok(note + &with_rename(other, || from_root(file), staged, base));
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
        let specs: Vec<&str> = [here.as_str()].into_iter().chain(top.as_deref()).collect();
        if !git_specs(&args, &specs)?.trim().is_empty() {
            return Ok(NO_CHANGES.into());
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
    // Happy path: resolve `query` and compute its merge base(s) with HEAD in one Git process.
    // `^REV` is handled below so exclusion syntax never bypasses validation.
    if !rev.starts_with('^') {
        if let Ok(found) = git_answer(&["merge-base", "--all", query.as_str(), "HEAD"]) {
            let mut ids = found
                .text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty());
            let Some(first) = ids.next().filter(|_| found.code == 0) else {
                return Err(no_common_ancestor(rev));
            };
            return Ok(Base {
                rev: rev.to_owned(),
                id: first.to_owned(),
                count: 1 + ids.count(),
            });
        }
    }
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

/// HEAD is its own merge base. Overlap the diff against a loose, full ID
/// with Git's resolution. A concurrent checkout, stale ref or error must
/// never pair a patch with the wrong base. Other revisions stay serial.
fn against_base<T>(rev: &str, query: impl Fn(&Base) -> Result<T>) -> Result<(T, Base)> {
    if rev == "HEAD"
        && std::env::var_os("BYKIT_GIT").is_none()
        && ROOT_VARIABLES
            .iter()
            .all(|name| std::env::var_os(name).is_none())
    {
        if let RepoHere::Yes {
            head_commit: Head::Id(id),
            ..
        } = repository_state_here()
        {
            let hint = Base {
                rev: rev.to_owned(),
                id,
                count: 1,
            };
            let (base, answer) = std::thread::scope(|s| {
                let confirmed = s.spawn(|| merge_base(rev));
                let answer = query(&hint);
                (confirmed.join().expect("git thread panicked"), answer)
            });
            let base = base?;
            let answer = if base.id == hint.id && base.count == hint.count {
                answer
            } else {
                query(&base)
            };
            return Ok((answer?, base));
        }
    }
    let base = merge_base(rev)?;
    Ok((query(&base)?, base))
}

/// What a list adds to the diff, in one `git ls-files`: `? PATH` for each untracked file, as
/// `git status --untracked-files=all` counts them, and `M MODE ID STAGE TAB PATH` for each stage
/// of a conflict, named from the root. It walks the folders as the status does, but it does not
/// check the tracked files again, which the diff already does.
fn others(paths: &[PathBuf]) -> Result<String> {
    let args = [
        "ls-files",
        "-t",
        "-z",
        "--others",
        "--unmerged",
        "--exclude-standard",
        "--full-name",
    ];
    if paths.is_empty() {
        // Without a path, ls-files stays below the current directory; the diff does not.
        git_specs(&args, &[":/"])
    } else {
        git(args.into_iter().map(String::from).collect(), paths)
    }
}

/// The number of untracked files and the paths with conflicts in `others` output.
fn untracked_and_conflicts(others: &str) -> (usize, HashSet<&str>) {
    let mut untracked = 0;
    let mut conflicts: HashSet<&str> = HashSet::new();
    for record in others.split('\0') {
        if record.starts_with("? ") {
            untracked += 1;
        } else if let Some((_, path)) = record.strip_prefix("M ").and_then(|r| r.split_once('\t')) {
            conflicts.insert(path);
        }
    }
    (untracked, conflicts)
}

/// The list for `--base`: what changed from the merge base of `rev` and HEAD to the working
/// tree (to the index with `staged`), as the list without `--base` prints it, after a line that
/// names the merge base. Git runs for the untracked files and the changes at the same time.
fn base_list(paths: &[PathBuf], rev: &str, staged: bool) -> Result<Body> {
    check_rev(rev)?;
    let (others, changes) = std::thread::scope(|s| {
        let others = s.spawn(|| others(paths));
        let changes = against_base(rev, |base| git(summary_args(staged, Some(&base.id)), paths));
        (others.join().expect("git thread panicked"), changes)
    });
    let (changes, base) = changes?;
    Ok(summary(&changes, &others?, Some(&base)))
}

/// `rev` is what the diff compares with; without it, the index is compared with HEAD.
fn summary_args(staged: bool, rev: Option<&str>) -> Vec<String> {
    let mut args = patch_args(staged, None);
    // We never display the raw object IDs. Full IDs avoid Git resolving unique abbreviations.
    args.extend(["--raw", "--no-abbrev", "--numstat", "-z"]);
    args.extend(rev);
    args.into_iter().map(String::from).collect()
}

/// A changed file of a list.
#[derive(PartialEq)]
struct Change<'a> {
    /// Git's one-letter status.
    state: char,
    /// The old name of a rename.
    old: Option<&'a str>,
    path: &'a str,
    add: usize,
    remove: usize,
}

/// Numstat uses a blank path followed by two NUL-delimited names for a
/// rename or copy. A binary change has "-" instead of each line count.
fn numstats(text: &str) -> impl Iterator<Item = (&str, usize, usize)> {
    let mut fields = text
        .split_terminator('\0')
        .filter(|field| !field.is_empty());
    std::iter::from_fn(move || {
        let mut parts = fields.next()?.splitn(3, '\t');
        let add = parts.next()?.parse().unwrap_or(0);
        let remove = parts.next()?.parse().unwrap_or(0);
        let mut path = parts.next()?;
        if path.is_empty() {
            fields.next()?;
            path = fields.next()?;
        }
        Some((path, add, remove))
    })
}

/// The changed files in `git diff --raw --numstat -z` output, by folder and name.
fn changes<'a>(mut text: &'a str, conflicts: &HashSet<&'a str>) -> Vec<Change<'a>> {
    let mut listed = Vec::new();
    while text.starts_with(':') {
        let Some((head, rest)) = text.split_once('\0') else {
            break;
        };
        let state = head
            .rsplit(' ')
            .next()
            .and_then(|s| s.chars().next())
            .unwrap_or('M');
        let Some((first, rest)) = rest.split_once('\0') else {
            break;
        };
        let (old, path) = if matches!(state, 'R' | 'C') {
            let Some((new, rest)) = rest.split_once('\0') else {
                break;
            };
            text = rest;
            (Some(first), new)
        } else {
            text = rest;
            (None, first)
        };
        listed.push(Change {
            state,
            old,
            path,
            add: 0,
            remove: 0,
        });
    }

    // Both sections normally walk the same diff queue. Check every name
    // before relying on that order, including the destination of a rename.
    let mut stats = numstats(text);
    let aligned = conflicts.is_empty()
        && listed.iter_mut().all(|row| {
            let Some((path, add, remove)) = stats.next() else {
                return false;
            };
            row.add = add;
            row.remove = remove;
            row.path == path
        })
        && stats.next().is_none();

    if !conflicts.is_empty() {
        // A conflict can be absent from a diff against HEAD.
        let mut missing = conflicts.clone();
        for row in &mut listed {
            if conflicts.contains(row.path) {
                row.state = 'U';
                missing.remove(row.path);
            }
        }
        listed.extend(missing.into_iter().map(|path| Change {
            state: 'U',
            old: None,
            path,
            add: 0,
            remove: 0,
        }));
    }
    listed.sort_unstable_by_key(|c| (folder(c.path), c.path, c.old, c.state));
    // Repeated names (including lossy UTF-8) must receive the same total.
    if !aligned || listed.windows(2).any(|w| w[0].path == w[1].path) {
        let mut counts: HashMap<&str, (usize, usize)> = HashMap::new();
        for (path, add, remove) in numstats(text) {
            let entry = counts.entry(path).or_default();
            entry.0 += add;
            entry.1 += remove;
        }
        for row in &mut listed {
            (row.add, row.remove) = counts.get(row.path).copied().unwrap_or_default();
        }
        listed.dedup();
    }
    listed
}

/// The folder of a path from the root, empty for a file at the root.
fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Whether `path` can stand in a list as it is: a control character, a `, ` or a ` -> ` in it,
/// a `/ ` that would seem to end its folder, or a last word that looks like a status letter
/// (`Plan B`), would make the list ambiguous.
fn plain(path: &str) -> bool {
    let letter = path
        .rsplit_once(' ')
        .is_some_and(|(_, last)| last.len() == 1 && last.bytes().all(|b| b.is_ascii_uppercase()));
    !letter
        && !path.chars().any(char::is_control)
        && ![", ", " -> ", "/ "].iter().any(|s| path.contains(s))
}

/// `path`, quoted if it is not `plain`.
fn shown_path(path: &str) -> String {
    if plain(path) {
        path.to_owned()
    } else {
        format!("{path:?}")
    }
}

/// A line of a list holds no more characters than this, unless one file needs more, so that
/// pages, which end between lines, seldom split a folder.
const LINE: usize = 120;

/// The lines of a list. Files are grouped by folder, which starts the line once for all of
/// them: `src/app/ main.rs +2 -1, new.rs A +3 -0`. Files at the root have no folder, and a
/// rename or a path that is not `plain` has a line of its own with whole paths. `M`, the
/// most common status, is left out.
fn list_lines(changes: &[Change]) -> Vec<String> {
    fn push_counts(out: &mut String, change: &Change) {
        if change.state != 'M' {
            out.push(' ');
            out.push(change.state);
        }
        let _ = write!(out, " +{} -{}", change.add, change.remove);
    }
    let mut lines = Vec::new();
    let mut entry = String::new();
    let mut rest = changes;
    while let Some(first) = rest.first() {
        let dir = folder(first.path);
        let size = rest.iter().take_while(|c| folder(c.path) == dir).count();
        let (group, after) = rest.split_at(size);
        rest = after;
        let head = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/ ")
        };
        let head_chars = head.chars().count();
        let skip = if dir.is_empty() { 0 } else { dir.len() + 1 };
        let mut line = head.clone();
        let mut line_chars = head_chars;
        let mut alone = Vec::new();
        for change in group {
            if change.old.is_some() || !plain(change.path) {
                let mut row = String::new();
                if let Some(old) = change.old {
                    row.push_str(&shown_path(old));
                    row.push_str(" -> ");
                }
                row.push_str(&shown_path(change.path));
                push_counts(&mut row, change);
                alone.push(row);
                continue;
            }
            entry.clear();
            entry.push_str(&change.path[skip..]);
            push_counts(&mut entry, change);
            let entry_chars = entry.chars().count();
            if line.len() > head.len() {
                if line_chars + 2 + entry_chars > LINE {
                    lines.push(std::mem::replace(&mut line, head.clone()));
                    line_chars = head_chars;
                } else {
                    line.push_str(", ");
                    line_chars += 2;
                }
            }
            line.push_str(&entry);
            line_chars += entry_chars;
        }
        if line.len() > head.len() {
            lines.push(line);
        }
        lines.extend(alone);
    }
    lines
}

/// The list of `changes` (`git diff --raw --numstat -z`) with what `others` adds: the files,
/// after a line for the merge base of `--base`, and a last line with the untracked count.
fn summary(changes: &str, others: &str, base: Option<&Base>) -> Body {
    let (untracked, conflicts) = untracked_and_conflicts(others);
    summary_with_counts(changes, untracked, &conflicts, base)
}

fn summary_with_counts(
    changes: &str,
    untracked: usize,
    conflicts: &HashSet<&str>,
    base: Option<&Base>,
) -> Body {
    let changes = self::changes(changes, conflicts);
    let mut lines: Vec<String> = base
        .map(|base| format!("base: {}", base.describe()))
        .into_iter()
        .collect();
    lines.extend(list_lines(&changes));
    lines.push(format!("untracked: {untracked}"));
    Body {
        text: lines.join("\n"),
        summary: Some(crate::search::plural(changes.len(), "changed file")),
        ..Default::default()
    }
}

#[derive(Default)]
struct StatusCounts {
    staged: usize,
    unstaged: usize,
    untracked: usize,
    conflicted: usize,
    renamed: usize,
    copied: usize,
}

impl StatusCounts {
    fn record(&mut self, kind: u8, xy: &[u8]) {
        match kind {
            b'?' => self.untracked += 1,
            b'u' => self.conflicted += 1,
            _ => {
                self.staged += usize::from(xy[0] != b'.');
                self.unstaged += usize::from(xy[1] != b'.');
                self.renamed += usize::from(xy.contains(&b'R'));
                self.copied += usize::from(xy.contains(&b'C'));
            }
        }
    }

    fn describe(&self) -> String {
        [
            (self.staged, "staged"),
            (self.unstaged, "unstaged"),
            (self.untracked, "untracked"),
            (self.conflicted, "conflicted"),
            (self.renamed, "renamed"),
            (self.copied, "copied"),
        ]
        .into_iter()
        .filter(|(n, _)| *n != 0)
        .map(|(n, label)| format!("{n} {label}"))
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

/// Branch and folder totals from one Git process, including staged and unstaged
/// changes which cancel each other in HEAD-to-worktree diff.
pub fn status(paths: &[PathBuf]) -> Result<Body> {
    let args = [
        "--no-optional-locks",
        "status",
        "--porcelain=v2",
        "-z",
        "--branch",
        "--ahead-behind",
        "--renames",
        "--untracked-files=all",
        "--",
    ];
    let args: Vec<_> = args
        .into_iter()
        .map(str::to_owned)
        .chain(paths.iter().map(|path| path.to_string_lossy().into_owned()))
        .collect();
    status_body(&process::git(&args)?.into_bytes())
}

fn status_body(raw: &[u8]) -> Result<Body> {
    let invalid = || crate::failed("git status returned an invalid porcelain record");
    let mut branch: &[u8] = b"(unknown)";
    let mut oid: &[u8] = b"";
    let mut ahead_behind = None;
    let mut records = raw.split(|&byte| byte == 0);
    let mut total = StatusCounts::default();
    let mut folders = BTreeMap::<&[u8], StatusCounts>::new();
    let mut special = Vec::new();
    let mut count = 0;
    while let Some(record) = records.next() {
        let [kind, b' ', rest @ ..] = record else {
            if record.is_empty() {
                continue;
            }
            return Err(invalid());
        };
        if *kind == b'#' {
            if let Some(head) = rest.strip_prefix(b"branch.head ") {
                branch = head;
            } else if let Some(id) = rest.strip_prefix(b"branch.oid ") {
                oid = id;
            } else if let Some(ab) = rest.strip_prefix(b"branch.ab ") {
                let ab = std::str::from_utf8(ab).map_err(|_| invalid())?;
                ahead_behind = Some(ab.split_once(' ').ok_or_else(invalid)?);
            }
            continue;
        }
        // Git's NUL form leaves paths verbatim, including spaces and newlines.
        let field_count = match kind {
            b'?' => 1,
            b'1' => 8,
            b'2' => 9,
            b'u' => 10,
            _ => return Err(invalid()),
        };
        let mut fields = rest.splitn(field_count, |&byte| byte == b' ');
        let (xy, path) = if *kind == b'?' {
            (b"..".as_slice(), rest)
        } else {
            let xy = fields
                .next()
                .filter(|xy| xy.len() == 2)
                .ok_or_else(invalid)?;
            let path = fields.nth(field_count - 2).ok_or_else(invalid)?;
            (xy, path)
        };
        if path.is_empty() {
            return Err(invalid());
        }
        if *kind == b'2' {
            let previous = records
                .next()
                .filter(|path| !path.is_empty())
                .ok_or_else(invalid)?;
            let name = if xy.contains(&b'R') { "rename" } else { "copy" };
            special.push(format!(
                "{name}: {} -> {}",
                shown_path(&String::from_utf8_lossy(previous)),
                shown_path(&String::from_utf8_lossy(path))
            ));
        } else if *kind == b'u' {
            special.push(format!(
                "conflict: {}",
                shown_path(&String::from_utf8_lossy(path))
            ));
        }
        let directory = path
            .iter()
            .rposition(|&byte| byte == b'/')
            .map_or(b"".as_slice(), |at| &path[..at]);
        folders.entry(directory).or_default().record(*kind, xy);
        total.record(*kind, xy);
        count += 1;
    }

    let mut headline = if branch == b"(detached)" {
        format!(
            "detached HEAD {}",
            String::from_utf8_lossy(&oid[..oid.len().min(12)])
        )
    } else {
        format!("branch {}", shown_path(&String::from_utf8_lossy(branch)))
    };
    if oid == b"(initial)" {
        headline.push_str(" (no commits)");
    }
    if let Some((ahead, behind)) = ahead_behind {
        // Include tracking information only when Git reports comparable endpoints.
        for (value, label) in [
            (ahead.strip_prefix('+'), "ahead"),
            (behind.strip_prefix('-'), "behind"),
        ] {
            let value: usize = value.and_then(|n| n.parse().ok()).ok_or_else(invalid)?;
            if value != 0 {
                headline.push_str(&format!(" · {label} {value}"));
            }
        }
    }
    headline.push_str(" · ");
    if count == 0 {
        headline.push_str(NO_CHANGES);
        return Ok(Body::text(headline));
    }
    headline.push_str(&total.describe());
    let mut rows: Vec<_> = folders
        .into_iter()
        .map(|(folder, counts)| {
            let name = if folder.is_empty() {
                ".".to_owned()
            } else {
                shown_path(&format!("{}/", String::from_utf8_lossy(folder)))
            };
            format!("{name} {}", counts.describe())
        })
        .collect();
    rows.extend(special);
    Ok(Body {
        text: rows.join("\n"),
        summary: Some(headline),
        summary_first: true,
        total: Some(count),
        ..Default::default()
    })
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
            if let Some(top) = from_root(file).filter(|_| !at_repo_root()) {
                text = git_one(&args, &format!(":(top,literal){top}"))?;
            }
        }
        return Ok(Body::text(if text.is_empty() {
            NO_CHANGES.into()
        } else {
            text
        }));
    }
    let text = git(summary_args(false, Some(range)), paths)?;
    let changes = changes(&text, &HashSet::new());
    let lines = list_lines(&changes);
    Ok(list_body(lines, changes.len(), "changed files", NO_CHANGES))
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
        return Ok(list_body(Vec::new(), 0, "conflicted files", "no conflicts"));
    }
    let root_buf = if at_repo_root() {
        PathBuf::from(".")
    } else {
        let root = git_plain(&["rev-parse", "--show-toplevel"])?;
        PathBuf::from(root.trim_end_matches(['\r', '\n']))
    };
    let root = root_buf.as_path();
    let rows: Vec<String> = names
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
    let count = rows.len();
    Ok(list_body(rows, count, "conflicted files", "no conflicts"))
}

/// `count` files in `rows`, which can hold several on a line.
fn list_body(rows: Vec<String>, count: usize, label: &str, empty: &str) -> Body {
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

/// The empty tree, which the list compares with before the first commit, if that is why HEAD
/// cannot be read. Its ID depends on the object format of the repository.
fn unborn_tree() -> Option<String> {
    let (head, format) = std::thread::scope(|s| {
        let format = s.spawn(|| git_plain(&["rev-parse", "--show-object-format"]));
        let head = git_plain(&["rev-parse", "--verify", "--quiet", "HEAD"]);
        (head, format.join().expect("git thread panicked"))
    });
    if head.is_ok() {
        return None;
    }
    if let Ok(format) = format {
        match format.trim() {
            "sha1" => return Some(EMPTY_TREE_SHA1.to_owned()),
            "sha256" => return Some(EMPTY_TREE_SHA256.to_owned()),
            _ => {}
        }
    } else if git_plain(&["rev-parse", "--git-dir"]).is_err() {
        return None;
    }
    // The standard input is empty.
    let id = git_plain(&["hash-object", "-t", "tree", "--stdin"]).ok()?;
    Some(id.trim().to_owned())
}

/// Untracked files only, when the index is already proven clean and unconflicted at the repo root.
fn untracked_only(paths: &[PathBuf]) -> Result<String> {
    let args = ["ls-files", "-z", "--others", "--exclude-standard"];
    if paths.is_empty() {
        git_plain(&args)
    } else {
        git(args.into_iter().map(String::from).collect(), paths)
    }
}

/// The list without `--base`: what changed from HEAD to the working tree, or with `staged` to
/// the index, in two Git processes at the same time, one diff for the changes and their counts
/// and one `ls-files` for the untracked files and the conflicts.
fn list(paths: &[PathBuf], staged: bool) -> Result<Body> {
    if clean_index_here() {
        if staged && paths.is_empty() {
            let untracked = untracked_only(paths)?;
            let count = untracked.split('\0').filter(|p| !p.is_empty()).count();
            return Ok(summary_with_counts("", count, &HashSet::new(), None));
        }
        if !staged {
            let (untracked, changes) = std::thread::scope(|s| {
                let untracked = s.spawn(|| untracked_only(paths));
                let changes = git(summary_args(false, None), paths);
                (untracked.join().expect("git thread panicked"), changes)
            });
            let untracked = untracked?;
            let changes = changes?;
            let count = untracked.split('\0').filter(|p| !p.is_empty()).count();
            return Ok(summary_with_counts(&changes, count, &HashSet::new(), None));
        }
    }
    let rev = (!staged).then_some("HEAD");
    let (others, changes) = std::thread::scope(|s| {
        let others = s.spawn(|| others(paths));
        let changes = git(summary_args(staged, rev), paths);
        (others.join().expect("git thread panicked"), changes)
    });
    // Outside a repository, `git diff` would speak of `--no-index`; ls-files says what is wrong.
    let others = others?;
    let changes = match changes {
        Ok(changes) => changes,
        Err(error) => match unborn_tree().filter(|_| !staged) {
            Some(empty) => git(summary_args(false, Some(&empty)), paths)?,
            None => return Err(error),
        },
    };
    Ok(summary(&changes, &others, None))
}

/// Match Git's index boundary and path quoting. Avoid counting lines or walking
/// untracked files when only tracked names were requested.
pub fn names(paths: &[PathBuf], staged: bool) -> Result<Body> {
    let mut args = patch_args(staged, None);
    args.push("--name-only");
    git(args.into_iter().map(String::from).collect(), paths).map(Body::text)
}

/// Fold consecutive paths only. Git can have a custom order, and a quoted
/// record is already escaped as a whole path, not as individual components.
pub(crate) fn name_tree(flat: &str) -> Option<String> {
    let paths: Vec<_> = flat.lines().collect();
    if paths.len() < 2 || paths.iter().any(|p| p.starts_with(' ') || p.contains("/ ")) {
        return None;
    }
    let mut out = String::with_capacity(flat.len());
    write_branches(&paths, 0, "", &mut out);
    out.pop(); // final newline
    (out.len() < flat.trim_end_matches('\n').len()).then_some(out)
}

fn write_branches(mut paths: &[&str], skip: usize, indent: &str, out: &mut String) {
    // Bound nesting even for adversarially deep trees. Each pass examines at
    // most the input size and single-child directory chains share one heading.
    const SPACES: &str = "                ";
    while let Some(first) = paths.first() {
        let name = &first[skip..];
        if indent.len() < SPACES.len() && !first.starts_with('"') {
            if let Some(slash) = name.find('/') {
                let dir = &name[..=slash];
                let mut common = name.len();
                let mut count = 1;
                for path in &paths[1..] {
                    let next = &path[skip..];
                    if !next.starts_with(dir) {
                        break;
                    }
                    common = name
                        .bytes()
                        .zip(next.bytes())
                        .take(common)
                        .take_while(|(a, b)| a == b)
                        .count();
                    count += 1;
                }
                if count > 1 {
                    // A common byte prefix can end inside a UTF-8 character.
                    let end = name.as_bytes()[..common]
                        .iter()
                        .rposition(|&b| b == b'/')
                        .unwrap()
                        + 1;
                    let start = out.len();
                    let _ = writeln!(out, "{indent}{}", &name[..end]);
                    write_branches(
                        &paths[..count],
                        skip + end,
                        &SPACES[..indent.len() + 2],
                        out,
                    );
                    if indent.is_empty() {
                        compact_heading(out, start, &name[..end]);
                    }
                    paths = &paths[count..];
                    continue;
                }
            }
        }
        let _ = writeln!(out, "{indent}{name}");
        paths = &paths[1..];
    }
}

/// A two-space indent can cost as much as a short prefix like `src/`. Only
/// the first level adds an indentation token. Keep deeper groups intact.
fn compact_heading(out: &mut String, start: usize, dir: &str) {
    use crate::runners::tokens;
    let branch = &out[start..];
    let (heading, children) = branch.split_at(dir.len() + 1);
    if !heading.is_ascii() {
        return;
    }
    let mut old = tokens(heading);
    let mut new = 0;
    let mut direct = 0usize;
    let mut lifted = String::with_capacity(branch.len());
    for line in children.split_inclusive('\n') {
        let child = &line[2..];
        if child.starts_with(' ') {
            lifted.push_str(child);
            continue;
        }
        // Avoid estimating merges at non-ASCII path boundaries.
        if !child.is_ascii() {
            return;
        }
        let at = lifted.len();
        lifted.push_str(dir);
        lifted.push_str(child);
        direct += 1;
        old += tokens(line);
        new += tokens(&lifted[at..]);
    }
    // The estimate treats "/word" as one piece, but the slash may split.
    // Require a margin for repeated slashes and avoid expanding long prefixes
    // by more than four bytes per estimated token saved.
    let saved = old.saturating_sub(new);
    if saved >= direct.div_ceil(2).max(2) && lifted.len() <= branch.len() + 4 * saved {
        out.truncate(start);
        out.push_str(&lifted);
    }
}

/// `base` is the REV of `--base`: what changed since its merge base with HEAD, up to the
/// working tree, or up to the index with `staged`. A list has the summary `N changed files`.
pub fn run(
    paths: &[PathBuf],
    file: Option<&Path>,
    staged: bool,
    base: Option<&str>,
) -> Result<Body> {
    if let Some(rev) = base {
        let Some(file) = file else {
            return base_list(paths, rev, staged);
        };
        return against_base(rev, |base| file_diff(file, staged, Some(base)))
            .map(|(text, _)| Body::text(text));
    }
    match file {
        Some(file) => file_diff(file, staged, None).map(Body::text),
        None => list(paths, staged),
    }
}

/// Serializes `run_in` calls that move the working directory.
static CWD_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `run`, inside `cwd` when one is given. The diff code reads the repository, its paths and
/// git's output relative to the process working directory, so this moves that directory for
/// the call and moves it back after. Callers must not run other relative-path work at the same
/// time: `batch` runs these requests on their own, after the rest of a plan.
pub fn run_in(
    cwd: Option<&Path>,
    paths: &[PathBuf],
    file: Option<&Path>,
    staged: bool,
    base: Option<&str>,
) -> Result<Body> {
    in_directory(cwd, || run(paths, file, staged, base))
}

fn in_directory<T>(cwd: Option<&Path>, work: impl FnOnce() -> Result<T>) -> Result<T> {
    let Some(dir) = cwd else {
        return work();
    };
    let meta = std::fs::metadata(dir).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            input(format!("cwd {}: directory not found", display(dir)))
        } else {
            input(format!("cwd {}: {error}", display(dir)))
        }
    })?;
    if !meta.is_dir() {
        return Err(input(format!("cwd {}: not a directory", display(dir))));
    }
    let _lock = CWD_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    /// Moves the working directory back, also when the diff panics.
    struct Back(PathBuf);
    impl Drop for Back {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.0);
        }
    }
    let _back = Back(std::env::current_dir()?);
    std::env::set_current_dir(dir)
        .map_err(|error| input(format!("cwd {}: {error}", display(dir))))?;
    work()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `git diff --raw --numstat -z` output for `(status, path, add, remove)`.
    fn raw(files: &[(&str, &str, usize, usize)]) -> String {
        let mut text = String::new();
        for (state, path, _, _) in files {
            text.push_str(&format!(":100644 100644 1111111 0000000 {state}\0{path}\0"));
        }
        for (_, path, add, remove) in files {
            text.push_str(&format!("{add}\t{remove}\t{path}\0"));
        }
        text
    }

    fn listed(files: &[(&str, &str, usize, usize)]) -> Vec<String> {
        list_lines(&changes(&raw(files), &HashSet::new()))
    }

    #[test]
    fn tree_keeps_quoted_paths_duplicates_and_utf8_boundaries() {
        let quoted = r#""a/b\tc""#;
        let input = format!("folder/é.rs\nfolder/ê.rs\nfolder/ê.rs\n{quoted}\nroot.rs\n");
        assert_eq!(
            name_tree(&input).unwrap(),
            format!("folder/\n  é.rs\n  ê.rs\n  ê.rs\n{quoted}\nroot.rs")
        );
        for flat in [
            "",
            "one/file",
            "a/b\na/c",
            "folder/ a\nfolder/b",
            "  a\nfolder/a\nfolder/b",
        ] {
            assert!(name_tree(flat).is_none(), "{flat:?}");
        }
    }

    #[test]
    fn a_list_names_each_folder_once() {
        let files = [
            ("M", "src/app/main.rs", 2, 1),
            ("M", "README.md", 1, 1),
            ("A", "src/app/new.rs", 3, 0),
            ("M", "src/lib.rs", 4, 0),
            ("D", "src/app/old/gone.rs", 0, 9),
            ("M", "Cargo.toml", 1, 0),
        ];
        // The root comes first, a folder's files sort by name, and `M` is left out.
        assert_eq!(
            listed(&files),
            [
                "Cargo.toml +1 -0, README.md +1 -1",
                "src/ lib.rs +4 -0",
                "src/app/ main.rs +2 -1, new.rs A +3 -0",
                "src/app/old/ gone.rs D +0 -9",
            ]
        );
    }

    #[test]
    fn numstat_joins_by_destination_and_falls_back_for_repeated_or_missing_names() {
        let raw = ":100644 100644 a b R100\0old\0new\0:100644 100644 a b M\0a\tb\0";
        for stats in [
            "2\t3\t\0old\0new\0-\t-\ta\tb\0",
            "-\t-\ta\tb\x002\t3\t\0old\0new\0",
        ] {
            let text = format!("{raw}{stats}");
            let rows = changes(&text, &HashSet::new());
            assert_eq!(rows.len(), 2);
            assert_eq!((rows[0].path, rows[0].add, rows[0].remove), ("a\tb", 0, 0));
            assert_eq!(
                (rows[1].old, rows[1].path, rows[1].add, rows[1].remove),
                (Some("old"), "new", 2, 3)
            );
        }
        assert_eq!(listed(&[("M", "a", 1, 2), ("M", "a", 3, 4)]), ["a +4 -6"]);
        let text = format!("{raw}7\t3\ta\tb\0");
        let rows = changes(&text, &HashSet::new());
        assert_eq!((rows[0].add, rows[1].add), (7, 0));
    }

    #[test]
    fn a_long_folder_takes_several_lines() {
        let names: Vec<String> = (10..40).map(|n| format!("src/app/file{n}.rs")).collect();
        let files: Vec<_> = names.iter().map(|n| ("M", n.as_str(), 1, 0)).collect();
        let lines = listed(&files);
        assert!(lines.len() > 1, "{lines:?}");
        for line in &lines {
            assert!(line.starts_with("src/app/ file"), "{line}");
            assert!(line.chars().count() <= LINE, "{line}");
        }
        let joined = lines
            .iter()
            .map(|line| &line["src/app/ ".len()..])
            .collect::<Vec<_>>()
            .join(", ");
        let all: Vec<String> = (10..40).map(|n| format!("file{n}.rs +1 -0")).collect();
        assert_eq!(joined, all.join(", "));
        // A file longer than a line still has one.
        let long = format!("{}.rs", "x".repeat(LINE));
        assert_eq!(listed(&[("M", &long, 1, 0)]), [format!("{long} +1 -0")]);
    }

    #[test]
    fn renames_and_unusual_names_have_lines_of_their_own() {
        let mut text = String::from(":100644 100644 1111111 2222222 R090\0a/old.rs\0b/new.rs\0");
        text.push_str(&raw(&[
            ("M", "b/plain.rs", 1, 0),
            ("M", "b/one, two.rs", 1, 0),
            ("M", "b/Plan B", 1, 0),
            ("M", "b/tab\there", 1, 0),
        ]));
        text.push_str("2\t1\t\0a/old.rs\0b/new.rs\0");
        assert_eq!(
            list_lines(&changes(&text, &HashSet::new())),
            [
                "b/ plain.rs +1 -0",
                "\"b/Plan B\" +1 -0",
                "a/old.rs -> b/new.rs R +2 -1",
                "\"b/one, two.rs\" +1 -0",
                "\"b/tab\\there\" +1 -0",
            ]
        );
    }

    #[test]
    fn conflicts_come_from_ls_files() {
        let others = "? new.txt\0? sub/new.txt\0M 100644 1111111 1\tboth.txt\0\
                      M 100644 2222222 2\tboth.txt\0M 100644 3333333 3\tsub/gone.txt\0";
        let (untracked, conflicts) = untracked_and_conflicts(others);
        assert_eq!(untracked, 2);
        let mut sorted: Vec<_> = conflicts.into_iter().collect();
        sorted.sort_unstable();
        assert_eq!(sorted, ["both.txt", "sub/gone.txt"]);
        // A conflict is `U`, also one that the diff does not show, and is listed once.
        let text = raw(&[("U", "both.txt", 0, 0), ("M", "both.txt", 3, 1)]);
        let conflicts = HashSet::from(["both.txt", "sub/gone.txt"]);
        assert_eq!(
            list_lines(&changes(&text, &conflicts)),
            ["both.txt U +3 -1", "sub/ gone.txt U +0 -0"]
        );
    }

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

    #[test]
    fn split_raw_patch_handles_empty_single_multi_and_conflict() {
        assert_eq!(split_raw_patch(""), ("", ""));
        let single = ":100644 100644 1111111 2222222 M\ta.txt\n\ndiff --git a/a.txt b/a.txt\n+x\n";
        let (raw, patch) = split_raw_patch(single);
        assert_eq!(raw, ":100644 100644 1111111 2222222 M\ta.txt\n");
        assert_eq!(patch, "diff --git a/a.txt b/a.txt\n+x\n");
        let multi = ":100644 000000 111 000 D\td/a.txt\n:100644 000000 222 000 D\td/b.txt\n\ndiff --git a/d/a.txt b/d/a.txt\n";
        let (raw, patch) = split_raw_patch(multi);
        assert_eq!(raw.lines().count(), 2);
        assert_eq!(patch, "diff --git a/d/a.txt b/d/a.txt\n");
        let conflict = ":100644 000000 111 000 U\ta.txt\n\n* Unmerged path a.txt\n";
        let (raw, patch) = split_raw_patch(conflict);
        assert_eq!(staged_raw_head(raw), None);
        assert_eq!(patch, "* Unmerged path a.txt\n");
    }

    #[test]
    fn staged_raw_head_distinguishes_statuses_and_conflicts() {
        assert_eq!(staged_raw_head(""), None);
        assert_eq!(staged_raw_head(":100644 000000 111 000 U\ta.txt\n"), None);
        assert_eq!(
            staged_raw_head(":000000 100644 000 111 A\tnew.txt\n"),
            Some(false)
        );
        assert_eq!(
            staged_raw_head(":100644 100644 111 222 M\ta.txt\n"),
            Some(true)
        );
        assert_eq!(
            staged_raw_head(":100644 100644 111 222 R100\told.txt\tnew.txt\n"),
            Some(true)
        );
        assert_eq!(
            staged_raw_head(":100644 000000 111 000 U\tc.txt\n:000000 100644 000 222 A\ta.txt\n"),
            Some(false)
        );
    }

    #[test]
    fn classify_staged_list_disambiguates_here_and_top() {
        // In a subdirectory, exact match to root_path is strictly `top`.
        let top_only = classify_staged_list("M\0a.txt\0", "a.txt", true);
        assert_eq!(top_only.here_head, None);
        assert!(!top_only.here_ambiguous);
        assert!(!top_only.need_here_patch);
        assert!(top_only.need_top_patch);
        assert_eq!(top_only.top_head, Some(true));

        // Subdir path outside root_path is strictly `here`.
        let here_only = classify_staged_list("A\0sub/a.txt\0", "a.txt", true);
        assert_eq!(here_only.here_head, Some(false));
        assert!(!here_only.here_ambiguous);
        assert!(here_only.need_here_patch);
        assert!(!here_only.need_top_patch);
        assert_eq!(here_only.top_head, None);

        // Nested prefix (`cwd = a/`, `file = a`, path `a/b.txt`) is marked ambiguous.
        let nested = classify_staged_list("M\0a/b.txt\0", "a", true);
        assert!(nested.here_ambiguous);
        assert!(nested.need_here_patch);
        assert!(nested.need_top_patch);
        assert_eq!(nested.top_head, Some(true));

        // Conflict on top does not set top_head.
        let conflict = classify_staged_list("U\0a.txt\0", "a.txt", true);
        assert_eq!(conflict.top_head, None);
        assert!(conflict.need_top_patch);
    }

    #[test]
    fn head_state_proves_loose_and_detached_commits_and_stays_conservative() {
        let dir = tempfile::tempdir().unwrap();
        let oid = "a1".repeat(20);
        // Unborn branch: valid HEAD, commit not proven locally.
        std::fs::write(dir.path().join("HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(head_state(dir.path(), dir.path()), Some(Head::Unresolved));
        // Loose ref with OID proves HEAD has a commit.
        std::fs::create_dir_all(dir.path().join("refs/heads")).unwrap();
        std::fs::write(dir.path().join("refs/heads/main"), format!("{oid}\n")).unwrap();
        assert_eq!(
            head_state(dir.path(), dir.path()),
            Some(Head::Id(oid.clone()))
        );
        // Detached OID proves HEAD has a commit.
        std::fs::write(dir.path().join("HEAD"), format!("{oid}\n")).unwrap();
        assert_eq!(head_state(dir.path(), dir.path()), Some(Head::Id(oid)));
        // Invalid HEAD is rejected.
        std::fs::write(dir.path().join("HEAD"), "not-a-head\n").unwrap();
        assert_eq!(head_state(dir.path(), dir.path()), None);
    }
}
