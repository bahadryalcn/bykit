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
    let cached_modes: &[bool] = if staged { &[true] } else { &[false, true] };
    let numstat_args = |cached: bool| {
        let mut args: Vec<String> = vec![
            "diff".into(),
            "--no-ext-diff".into(),
            "--no-textconv".into(),
            "--numstat".into(),
            "--no-relative".into(),
            "-z".into(),
            "--find-renames".into(),
        ];
        if cached {
            args.push("--cached".into());
        }
        args
    };
    // Run all git calls concurrently; results are consumed in fixed order.
    let (status, outputs) = std::thread::scope(|s| {
        let status = s.spawn(|| git(status_args, paths));
        let handles: Vec<_> = cached_modes
            .iter()
            .map(|&cached| {
                let args = numstat_args(cached);
                s.spawn(move || git(args, paths))
            })
            .collect();
        let join = |h: std::thread::ScopedJoinHandle<'_, Result<String>>| {
            h.join().expect("git thread panicked")
        };
        let status = join(status);
        let outputs: Vec<_> = handles.into_iter().map(join).collect();
        (status, outputs)
    });
    let status = status?;
    let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for numbers in outputs {
        let numbers = numbers?;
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
