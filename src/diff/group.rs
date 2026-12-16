//! Share Git startup across ordinary file diffs from one batch. No state lives
//! beyond the request. Any ambiguity returns control to the single-file path.
use super::{
    at_repo_root, clean_index_here, from_root, git_specs, in_directory, known_answer,
    known_entries, patch_args, staged_note,
};
use std::{collections::HashMap, path::Path};

pub(crate) fn file_patches(cwd: Option<&Path>, files: &[&Path]) -> Option<Vec<String>> {
    // Even a literal pathspec can select multiple files with case folding.
    if files.len() < 2
        || std::env::var_os("BYKIT_GIT").is_some()
        || std::env::var_os("GIT_ICASE_PATHSPECS").is_some()
    {
        return None;
    }
    in_directory(cwd, || Ok(collect(files))).ok().flatten()
}

fn collect(files: &[&Path]) -> Option<Vec<String>> {
    // A subdirectory may have both a local and a top-level candidate. Only
    // the single-file implementation resolves that ambiguity.
    let clean_index = clean_index_here();
    if !clean_index && !at_repo_root() {
        return None;
    }
    let mut names = Vec::with_capacity(files.len());
    let mut specs = Vec::with_capacity(files.len());
    for file in files {
        let name = from_root(file)?;
        if name.is_empty()
            || name.contains(char::REPLACEMENT_CHARACTER)
            || !file.symlink_metadata().ok()?.is_file()
        {
            return None;
        }
        names.push(name);
        specs.push(format!(":(literal){}", file.to_str()?));
    }
    let specs: Vec<_> = specs.iter().map(String::as_str).collect();
    let read = |cached| {
        let mut args = patch_args(cached, None);
        args.extend(["--raw", "--no-abbrev", "-z", "--patch"]);
        git_specs(&args, &specs).ok()
    };
    let (work, staged) = if clean_index {
        (read(false), Some(String::new()))
    } else {
        std::thread::scope(|s| {
            let staged = s.spawn(|| read(true));
            (read(false), staged.join().expect("git thread panicked"))
        })
    };
    let (work, staged) = (work?, staged?);
    let work = split(&work, &names)?;
    let staged = split(&staged, &names)?;

    // Empty patches alone cannot distinguish tracked from untracked paths.
    let remaining: Vec<_> = names
        .iter()
        .zip(specs)
        .filter_map(|(name, spec)| {
            (!work.contains_key(name.as_str()) && !staged.contains_key(name.as_str()))
                .then_some(spec)
        })
        .collect();
    let known = if remaining.is_empty() {
        String::new()
    } else {
        known_entries(&remaining).ok()?
    };

    names
        .iter()
        .zip(files)
        .map(|(name, file)| {
            let cached = staged.get(name.as_str());
            if let Some(patch) = work.get(name.as_str()) {
                // A staged modification proves that HEAD exists.
                return Some(if cached.is_some() {
                    staged_note(file, true) + patch
                } else {
                    (*patch).to_owned()
                });
            }
            if let Some(patch) = cached {
                return Some((*patch).to_owned());
            }
            known_answer(
                known
                    .split_terminator('\0')
                    .filter(|entry| entry.get(2..) == Some(name.as_str())),
                file,
            )
        })
        .collect()
}

/// Git emits NUL-delimited raw records in patch order. Require a one-to-one
/// match with standard headers. A rename across two pathspecs, a conflict,
/// nonstandard prefixes or an unexpected path needs individual Git calls.
fn split<'a>(output: &'a str, requested: &[String]) -> Option<HashMap<&'a str, &'a str>> {
    let mut result = HashMap::new();
    if output.is_empty() {
        return Some(result);
    }
    let (raw, mut patches) = output.split_once("\0\0")?;
    let mut fields = raw.split('\0');
    while let Some(record) = fields.next() {
        let name = fields.next()?;
        if !record.starts_with(":100")
            || !record.ends_with(" M")
            || !requested.iter().any(|n| n == name)
            || !patches.starts_with(&format!("diff --git a/{name} b/{name}\n"))
        {
            return None;
        }
        // Diff body lines carry a context/addition/removal prefix.
        let end = patches.find("\ndiff ").map_or(patches.len(), |i| i + 1);
        let (patch, rest) = patches.split_at(end);
        if result.insert(name, patch).is_some() {
            return None;
        }
        patches = rest;
    }
    patches.is_empty().then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patches_require_unique_matching_raw_records_and_headers() {
        let names = ["a".to_owned(), "b".to_owned()];
        let raw = ":100644 100644 123 000 M\0a\0:100644 100644 456 000 M\0b\0\0";
        let a = "diff --git a/a b/a\n+diff --git a/b b/b\n";
        let b = "diff --git a/b b/b\n-context\n";
        let output = format!("{raw}{a}{b}");
        let patches = split(&output, &names).unwrap();
        assert_eq!(patches["a"], a);
        assert_eq!(patches["b"], b);
        for bad in [
            format!("{raw}{a}"),
            format!("{raw}{b}{a}"),
            format!("{raw}{a}{b}{a}"),
            output.replace(" M\0", " R100\0"),
            output.replace(" M\0", " U\0"),
            output.replace("diff --git a/", "diff --git i/"),
            output.replace('b', "a"),
        ] {
            assert!(split(&bad, &names).is_none());
        }
        assert!(split(&output, &names[..1]).is_none());
    }
}
