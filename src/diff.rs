use crate::{process, Result};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

fn git(args: Vec<String>, paths: &[PathBuf]) -> Result<String> {
    let mut args = args;
    args.push("--".into());
    args.extend(paths.iter().map(|p| p.to_string_lossy().into_owned()));
    Ok(process::git(&args)?.text)
}

pub fn run(paths: &[PathBuf], file: Option<&Path>, staged: bool) -> Result<String> {
    if let Some(file) = file {
        let mut args = vec![
            "diff".into(),
            "--no-ext-diff".into(),
            "--no-textconv".into(),
            "--find-renames".into(),
        ];
        if staged {
            args.push("--cached".into());
        }
        return git(args, &[file.to_path_buf()]);
    }
    let status_args: Vec<String> = vec![
        "status".into(),
        "--porcelain=v1".into(),
        "-z".into(),
        "--untracked-files=all".into(),
    ];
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
