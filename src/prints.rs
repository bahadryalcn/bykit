//! Commands of `run` whose output is what was asked for: they print, search or list files.
//! This only decides how much of the output is shown, so an unknown part answers no.

use std::path::Path;

fn program_name(program: &str) -> String {
    let name = Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let name = if cfg!(windows) {
        name.to_ascii_lowercase()
    } else {
        name.to_owned()
    };
    name.strip_suffix(".exe").unwrap_or(&name).to_owned()
}

/// A search or listing program run directly: it prints whole whenever it fits the budget.
pub(crate) fn is_listing_command(args: &[String]) -> bool {
    let [program, rest @ ..] = args else {
        return false;
    };
    match program_name(program).as_str() {
        "rg" | "grep" | "ls" | "find" | "fd" | "dir" => true,
        "git" => matches!(
            git_command(rest.iter().map(String::as_str)),
            Some(("grep" | "ls-files", _))
        ),
        _ => false,
    }
}

/// A command that does nothing but print file contents, search or list, also as a script of
/// `powershell`, `pwsh`, `bash`, `sh` or `zsh`.
pub(crate) fn prints_files(args: &[String]) -> bool {
    let [program, rest @ ..] = args else {
        return false;
    };
    let words = || rest.iter().map(String::as_str);
    match program_name(program).as_str() {
        "cat" | "bat" | "type" | "head" | "tail" | "nl" | "jq" | "wc" => true,
        "sed" => sed_prints(words()),
        "git" => git_prints(words()),
        "powershell" | "pwsh" => powershell_script(rest).is_some_and(|s| script_prints(&s, true)),
        "bash" | "sh" | "zsh" => shell_script(rest).is_some_and(|s| script_prints(s, false)),
        _ => is_listing_command(args),
    }
}

/// The subcommand of `git` and what follows it.
fn git_command<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<(&'a str, Vec<&'a str>)> {
    while let Some(word) = words.next() {
        match word {
            "-C" | "-c" => {
                words.next();
            }
            flag if flag.starts_with('-') => {}
            command => return Some((command, words.collect())),
        }
    }
    None
}

fn git_prints<'a>(words: impl Iterator<Item = &'a str>) -> bool {
    match git_command(words) {
        Some(("grep" | "ls-files", _)) => true,
        // `REV:PATH` is a file; `:/text` is a commit found by its message.
        Some(("show", rest)) => {
            let mut names = rest.iter().filter(|word| !word.starts_with('-')).peekable();
            names.peek().is_some()
                && names.all(|word| word.contains(':') && !word.starts_with(":/"))
        }
        Some(("cat-file", rest)) => rest.contains(&"-p"),
        _ => false,
    }
}

/// `sed -n` whose script only prints: it edits no file and writes none.
fn sed_prints<'a>(words: impl Iterator<Item = &'a str>) -> bool {
    let mut quiet = false;
    let mut scripts = Vec::new();
    let mut expression = false;
    let mut first = None;
    let mut words = words;
    while let Some(word) = words.next() {
        match word {
            "--quiet" | "--silent" => quiet = true,
            "--regexp-extended" => {}
            "-e" => {
                expression = true;
                scripts.extend(words.next());
            }
            _ if word.starts_with('-') && word.len() > 1 => {
                if !word[1..]
                    .chars()
                    .all(|c| matches!(c, 'n' | 'E' | 'r' | 's'))
                {
                    return false;
                }
                quiet |= word.contains('n');
            }
            _ => {
                first.get_or_insert(word);
            }
        }
    }
    if !expression {
        scripts.extend(first);
    }
    let address = r"(\d+|\$|/(\\.|[^/\\])*/)";
    let step = format!(r"^\s*({address}(\s*,\s*\+?{address}|\s*,\s*\+\d+)?)?\s*!?\s*[pq=]\s*$");
    let Ok(step) = regex::Regex::new(&step) else {
        return false;
    };
    quiet
        && !scripts.is_empty()
        && scripts
            .iter()
            .all(|script| script.split(';').all(|part| step.is_match(part)))
}

/// The script of `powershell … -Command SCRIPT`.
fn powershell_script(args: &[String]) -> Option<String> {
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.to_ascii_lowercase().as_str() {
            "-command" | "-c" => {
                let rest: Vec<&str> = args.map(String::as_str).collect();
                return Some(rest.join(" "));
            }
            "-noprofile" | "-nop" | "-noninteractive" | "-noni" | "-nologo" | "-sta" | "-mta" => {}
            "-executionpolicy" | "-ep" | "-ex" | "-windowstyle" | "-outputformat" => {
                args.next();
            }
            _ => return None,
        }
    }
    None
}

/// The script of `bash -c SCRIPT`.
fn shell_script(args: &[String]) -> Option<&str> {
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-c" | "-lc" => return args.next().map(String::as_str),
            "-l" | "--login" | "--noprofile" | "--norc" => {}
            _ => return None,
        }
    }
    None
}

#[derive(Debug)]
enum Token {
    Word {
        text: String,
        /// Where in `text` the first quoted part begins.
        quote: Option<usize>,
    },
    /// `;` (also a line break, `&&`, `||`), `|`, `(`, `)`, `{`, `}` or `<`.
    Mark { mark: char, joined: bool },
}

/// Splits a script into words and marks. Nothing for what is not understood here: an unclosed
/// quote, a redirect into a file, `&`, a command inside a string.
fn tokens(script: &str, powershell: bool) -> Option<Vec<Token>> {
    // PowerShell also ends strings at typographic quotes.
    if script
        .chars()
        .any(|c| matches!(c, '\u{2018}'..='\u{201E}' | '\0'))
    {
        return None;
    }
    let chars: Vec<char> = script.chars().collect();
    let mut tokens = Vec::new();
    let mut text = String::new();
    let mut quote_at = None;
    let mut word = false;
    let mut joined = false;
    let mut at = 0;
    macro_rules! end_word {
        () => {
            if std::mem::take(&mut word) {
                tokens.push(Token::Word {
                    text: std::mem::take(&mut text),
                    quote: quote_at.take(),
                });
            }
        };
    }
    macro_rules! begin_word {
        () => {
            word = true;
            joined = true;
        };
    }
    macro_rules! mark {
        ($mark:expr) => {{
            end_word!();
            tokens.push(Token::Mark {
                mark: $mark,
                joined,
            });
            joined = false;
        }};
    }
    while at < chars.len() {
        let c = chars[at];
        let next = chars.get(at + 1).copied();
        at += 1;
        match c {
            ' ' | '\t' | '\r' => {
                end_word!();
                joined = false;
            }
            '\n' | ';' => mark!(';'),
            '|' => {
                if next == Some('|') {
                    at += 1;
                    mark!(';');
                } else if next == Some('&') {
                    return None;
                } else {
                    mark!('|');
                }
            }
            '&' => {
                if next != Some('&') {
                    return None;
                }
                at += 1;
                mark!(';');
            }
            '(' | ')' => mark!(c),
            '{' | '}' if powershell => mark!(c),
            '<' => {
                if powershell || matches!(next, Some('<' | '(' | '>')) {
                    return None;
                }
                mark!('<');
            }
            '>' => {
                // Only errors may go elsewhere: to the output or nowhere.
                if !(word && text == "2" && quote_at.is_none()) {
                    return None;
                }
                let rest: String = chars[at..].iter().take(16).collect();
                let spaces = rest.len() - rest.trim_start_matches(' ').len();
                let target = &rest[spaces..];
                let found = ["&1", "$null", "$Null", "$NULL", "/dev/null"]
                    .into_iter()
                    .find(|to| target.starts_with(to))?;
                at += spaces + found.len();
                if chars
                    .get(at)
                    .is_some_and(|c| !c.is_whitespace() && !";|)}&".contains(*c))
                {
                    return None;
                }
                text.clear();
                word = false;
                joined = false;
            }
            '#' if !word => {
                while at < chars.len() && chars[at] != '\n' {
                    at += 1;
                }
            }
            '`' => {
                // Only as PowerShell's line continuation.
                if !powershell || !matches!(next, Some('\n' | '\r')) {
                    return None;
                }
                end_word!();
                joined = false;
                at += 1;
                if next == Some('\r') && chars.get(at) == Some(&'\n') {
                    at += 1;
                }
            }
            '\\' if !powershell => {
                let escaped = next?;
                at += 1;
                if escaped != '\n' {
                    begin_word!();
                    quote_at.get_or_insert(text.len());
                    text.push(escaped);
                }
            }
            '\'' | '"' => {
                if powershell && word && text == "@" {
                    return None;
                }
                begin_word!();
                quote_at.get_or_insert(text.len());
                loop {
                    let inner = *chars.get(at)?;
                    let after = chars.get(at + 1).copied();
                    at += 1;
                    if inner == c {
                        if powershell && after == Some(c) {
                            text.push(c);
                            at += 1;
                            continue;
                        }
                        break;
                    }
                    if c == '"' {
                        if inner == '\\' && !powershell || inner == '`' && powershell {
                            text.push(inner);
                            text.push(after?);
                            at += 1;
                            continue;
                        }
                        if inner == '`' {
                            return None;
                        }
                        if inner == '$' && after == Some('(') {
                            // Only the value of a variable or its property.
                            let end = at + chars[at..].iter().position(|&c| c == ')')?;
                            let inside: String = chars[at + 1..end].iter().collect();
                            if !powershell
                                || !inside.starts_with('$')
                                || !inside[1..]
                                    .chars()
                                    .all(|c| c.is_alphanumeric() || "_.:".contains(c))
                            {
                                return None;
                            }
                        }
                    }
                    text.push(inner);
                }
            }
            _ => {
                begin_word!();
                text.push(c);
            }
        }
    }
    end_word!();
    Some(tokens)
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Reads,
    Other,
}

fn script_prints(script: &str, powershell: bool) -> bool {
    let Some(tokens) = tokens(script, powershell) else {
        return false;
    };
    let mut reads = false;
    let mut start = 0;
    // The mark before the current segment.
    let mut before = ';';
    for at in 0..=tokens.len() {
        let (mark, joined) = match tokens.get(at) {
            Some(Token::Mark { mark, joined }) => (*mark, *joined),
            Some(Token::Word { .. }) => continue,
            None => (';', false),
        };
        if powershell && mark == '(' && joined && at > 0 {
            if let Token::Word { text, .. } = &tokens[at - 1] {
                match method_call(text) {
                    Some(part) => reads |= part == Part::Reads,
                    None => return false,
                }
            }
        }
        let words: Vec<(&str, Option<usize>)> = tokens[start..at]
            .iter()
            .filter_map(|token| match token {
                Token::Word { text, quote, .. } => Some((text.as_str(), *quote)),
                Token::Mark { .. } => None,
            })
            // The file after `<` is no command.
            .skip(usize::from(before == '<'))
            .collect();
        let part = if powershell {
            powershell_part(&words, before)
        } else {
            shell_part(&words)
        };
        match part {
            Some(part) => reads |= part == Part::Reads,
            None => return false,
        }
        before = mark;
        start = at + 1;
    }
    reads
}

/// What calling `word` does; nothing for a method that may change something.
fn method_call(word: &str) -> Option<Part> {
    let lower = word.to_ascii_lowercase();
    if let Some((kind, method)) = lower.rsplit_once("::") {
        let kind = kind.rsplit('[').next()?.trim_end_matches(']');
        let kind = kind.strip_prefix("system.").unwrap_or(kind);
        return match kind {
            "io.file" if method.starts_with("read") => Some(Part::Reads),
            "string" | "math" | "io.path" | "int" | "regex" | "convert" => Some(Part::Other),
            _ => None,
        };
    }
    let Some((_, method)) = lower.rsplit_once('.') else {
        return Some(Part::Other);
    };
    matches!(
        method,
        "replace"
            | "substring"
            | "split"
            | "trim"
            | "trimstart"
            | "trimend"
            | "tostring"
            | "tolower"
            | "toupper"
            | "contains"
            | "startswith"
            | "endswith"
            | "indexof"
            | "lastindexof"
            | "padleft"
            | "padright"
            | "join"
    )
    .then_some(Part::Other)
}

/// One PowerShell pipeline element, after the mark `before`.
fn powershell_part(words: &[(&str, Option<usize>)], before: char) -> Option<Part> {
    let Some((&(word, quote), rest)) = words.split_first() else {
        return Some(Part::Other);
    };
    // A string is a value.
    if quote == Some(0) {
        return Some(Part::Other);
    }
    // Operators: `(-not …)`, `(…) -join ','`, `(…).Count`.
    if matches!(before, ')' | '}') && word.starts_with(['-', '.', '+', ',']) {
        return Some(Part::Other);
    }
    if word.starts_with(['-', '!']) && before == '(' {
        return powershell_part(rest, before);
    }
    if word.starts_with('$') || word.starts_with('[') {
        // `$a = COMMAND` and `foreach ($a in COMMAND)` run what follows.
        if let Some(at) = word.find('=') {
            let value = &word[at + 1..];
            if value.is_empty() {
                return powershell_part(rest, '=');
            }
            let mut assigned = vec![(value, quote.map(|q| q.saturating_sub(at + 1)))];
            assigned.extend_from_slice(rest);
            return powershell_part(&assigned, '=');
        }
        return match rest.first() {
            Some(&("=" | "+=" | "-=" | "in", None)) => powershell_part(&rest[1..], '='),
            Some(&(next, None)) if next.starts_with('=') => None,
            _ => Some(Part::Other),
        };
    }
    if word == "@" || word.starts_with(|c: char| c.is_ascii_digit()) {
        return Some(Part::Other);
    }
    let name = word.to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    let arguments = || rest.iter().map(|(word, _)| *word);
    match name {
        "get-content" | "gc" | "cat" | "type" | "get-childitem" | "gci" | "ls" | "dir"
        | "select-string" | "sls" | "rg" | "grep" | "findstr" | "get-item" => Some(Part::Reads),
        "git" => git_prints(arguments()).then_some(Part::Reads),
        "foreach-object" | "foreach" | "%" => {
            // `% Delete` and `-MemberName` call a method by its name.
            let by_name = rest.first().is_some_and(|(word, _)| !word.starts_with('-'))
                || arguments().any(|word| word.to_ascii_lowercase().starts_with("-m"));
            (!by_name).then_some(Part::Other)
        }
        "select-object" | "select" | "where-object" | "where" | "?" | "sort-object" | "sort"
        | "write-output" | "write-host" | "echo" | "out-string" | "resolve-path" | "join-path"
        | "split-path" | "measure-object" | "measure" | "format-table" | "ft" | "format-list"
        | "fl" | "test-path" | "cd" | "set-location" | "if" | "else" | "elseif" | "for"
        | "while" => Some(Part::Other),
        _ => None,
    }
}

/// One simple command of `sh`.
fn shell_part(words: &[(&str, Option<usize>)]) -> Option<Part> {
    let mut words = words;
    while let Some((&(word, quote), rest)) = words.split_first() {
        let assignment = word.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty()
                && quote.is_none_or(|at| at > name.len())
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        if assignment
            || matches!(
                word,
                "do" | "then" | "else" | "if" | "elif" | "while" | "!" | "{" | "}" | "done" | "fi"
            )
        {
            words = rest;
        } else {
            break;
        }
    }
    let Some((&(name, _), rest)) = words.split_first() else {
        return Some(Part::Other);
    };
    let arguments = || rest.iter().map(|(word, _)| *word);
    let has = |found: &dyn Fn(&str) -> bool| arguments().any(found);
    match name {
        "cat" | "head" | "tail" | "nl" | "rg" | "grep" | "ls" | "wc" | "jq" => Some(Part::Reads),
        "sed" => sed_prints(arguments()).then_some(Part::Reads),
        "git" => git_prints(arguments()).then_some(Part::Reads),
        "find" => (!has(&|word| {
            word.starts_with("-exec")
                || word.starts_with("-ok")
                || word.starts_with("-fprint")
                || word == "-fls"
                || word == "-delete"
        }))
        .then_some(Part::Reads),
        "fd" => (!has(&|word| {
            word.starts_with("--exec")
                || word.starts_with('-') && !word.starts_with("--") && word.contains(['x', 'X'])
        }))
        .then_some(Part::Reads),
        "sort" => (!has(&|word| word.starts_with("-o") || word.starts_with("--output")))
            .then_some(Part::Other),
        "uniq" | "cut" | "tr" | "echo" | "printf" | "cd" | "for" | "read" | "true" | "test"
        | "[" | "[[" => Some(Part::Other),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{is_listing_command, prints_files};

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    fn powershell(script: &str) -> bool {
        prints_files(&args(&["powershell", "-NoProfile", "-Command", script]))
    }

    fn bash(script: &str) -> bool {
        prints_files(&args(&["bash", "-lc", script]))
    }

    #[test]
    fn programs_run_directly() {
        for words in [
            &["rg", "x"][..],
            &["cat", "a b.txt"],
            &["bat", "a"],
            &["type", "a"],
            &["head", "-n", "5", "a"],
            &["tail", "a"],
            &["nl", "a"],
            &["jq", ".a", "a.json"],
            &["wc", "-l", "a"],
            &["sed", "-n", "1,20p", "a"],
            &["sed", "-nE", "/fn (a|b)/,+5p;$p", "a"],
            &["sed", "-n", "-e", "3p", "-e", "9q", "a"],
            &["git", "show", "HEAD:src/main.rs"],
            &["git", "-C", "x", "show", "abc123:a b.rs"],
            &["git", "cat-file", "-p", "HEAD"],
            &["git", "ls-files"],
            &["/usr/bin/cat", "a"],
        ] {
            assert!(prints_files(&args(words)), "{words:?}");
        }
        for words in [
            &["npm", "test"][..],
            &["sed", "s/a/b/", "a"],
            &["sed", "-n", "-i", "1p", "a"],
            &["sed", "-ni", "1p", "a"],
            &["sed", "-n", "--in-place", "1p", "a"],
            &["sed", "-n", "w out", "a"],
            &["sed", "-n", "s/a/b/w out", "a"],
            &["sed", "-n", "-f", "script", "a"],
            &["git", "show", "HEAD"],
            &["git", "show", ":/fix: a bug"],
            &["git", "show", "--format=%h:%s", "HEAD"],
            &["git", "log"],
            &["git", "cat-file", "-t", "HEAD"],
            &["node", "a.js"],
            &["cargo", "test"],
        ] {
            assert!(!prints_files(&args(words)), "{words:?}");
        }
        assert!(!is_listing_command(&args(&["cat", "a"])));
        assert!(is_listing_command(&args(&["git", "grep", "x"])));
    }

    #[test]
    fn powershell_scripts_that_print() {
        for script in [
            "Get-ChildItem src/modules/*/handlers.js | ForEach-Object { Write-Output $_.FullName; Get-Content $_.FullName }",
            "Get-Content a,b,c",
            "gc 'a;b|c.txt'",
            "Get-Content \"it's {odd} (name) > x\"",
            "gc 'it''s'",
            "gci -Recurse -Filter *.rs | ? { $_.Length -gt 100 } | select -First 5",
            "$files = gci src; foreach ($f in $files) { \"== $($f.Name)\"; gc $f }",
            "foreach ($f in Get-ChildItem src) { gc $f.FullName }",
            "$n=0; Get-Content a | % { $n++; \"{0}: {1}\" -f $n, $_ }",
            "(Get-Content a).Count",
            "(Get-Content a -Raw).Replace('x','y')",
            "Get-Content (Join-Path $PWD 'a.txt') 2>$null",
            "if (-not (Test-Path a)) { 'missing' } else { gc a }",
            "[IO.File]::ReadAllText('a')",
            "Select-String -Path *.js -Pattern 'Error|warn' | Out-String # a | comment; rm x",
            "rg foo src 2>&1 | sls bar\ngit show HEAD:a.txt",
            "Get-Content a `\n -Raw",
            "Set-Location src; dir",
        ] {
            assert!(powershell(script), "{script}");
        }
    }

    #[test]
    fn powershell_scripts_that_do_more() {
        for script in [
            "npm test",
            "Get-Content a; npm test",
            "gc a | node x.js",
            "gc a > out.txt",
            "gc a >> out.txt",
            "gc a 2> errors.txt",
            "gc a 2>$nullx",
            "gc a | Set-Content b",
            "gci | Remove-Item",
            "gci | % Delete",
            "gci | ForEach-Object -MemberName Delete",
            "gci | % { $_.Delete() }",
            "(Get-Item a).Delete()",
            "gc a; [IO.File]::Delete('a')",
            "gc a; [IO.File]::WriteAllText('a','')",
            "gc a; & $tool",
            "& 'C:/x.exe'",
            "gc a; . ./env.ps1",
            "gc a; .\\build.ps1",
            "gc a; Invoke-Expression $x",
            "gc a; iwr http://x",
            "gc a | % { npm $_ }",
            "$x = npm test; gc a",
            "$x=cargo build; gc a",
            "$x += node a; gc a",
            "foreach ($f in npm ls) { gc $f }",
            "gc (npm root)",
            "gc a \"$(Remove-Item b)\"",
            "gc a; git commit -m x",
            "gc \"unclosed",
            "gc 'unclosed",
            "gc @'\nx\n'@",
            "gc a --% > x",
            "gc \u{201C}a\u{201D}",
            "Write-Output hello",
            "",
        ] {
            assert!(!powershell(script), "{script}");
        }
    }

    #[test]
    fn shell_scripts() {
        for script in [
            "cat a b",
            "for f in src/*.rs; do echo \"== $f\"; cat \"$f\"; done",
            "cd x && sed -n '1,20p' a; grep -n 'a;b|c>d' a | head -5",
            "find . -name '*.js' | sort | uniq -c",
            "if [ -f a ]; then nl a; else ls; fi",
            "while read -r l; do printf '%s\\n' \"$l\"; done < list; wc -l list",
            "LC_ALL=C grep x a 2>/dev/null || true",
            "cat ${DIR}/a 2>&1",
            "ls $(find . -name x)",
            "git show HEAD:a | jq . # > not a redirect",
            "cat a \\\n b",
        ] {
            assert!(bash(script), "{script}");
        }
        for script in [
            "npm test",
            "cat a && npm test",
            "cat a; rm a",
            "cat a > b",
            "cat a >> b",
            "cat a &> b",
            "cat a & ",
            "cat a >/dev/null",
            "cat $(npm root)/a",
            "cat \"$(npm root)/a\"",
            "cat `which x`",
            "cat <(npm ls)",
            "cat <<EOF\nx\nEOF",
            "find . -name x -exec rm {} \\;",
            "find . -delete",
            "fd x -x rm",
            "sort -o a a",
            "sed -i s/a/b/ a",
            "X=1 npm test; cat a",
            "cat 'unclosed",
            "cat a; ./run.sh",
            "cat a; . ./env",
            "cat a; source env",
            "echo hi",
            "case x in *) cat a;; esac",
        ] {
            assert!(!bash(script), "{script}");
        }
    }

    #[test]
    fn shell_flags() {
        assert!(prints_files(&args(&[
            "pwsh",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-c",
            "gc",
            "a"
        ])));
        assert!(prints_files(&args(&["sh", "-c", "cat a"])));
        assert!(prints_files(&args(&["zsh", "-lc", "cat a"])));
        assert!(!prints_files(&args(&["pwsh", "-File", "a.ps1"])));
        assert!(!prints_files(&args(&[
            "powershell",
            "-EncodedCommand",
            "x"
        ])));
        assert!(!prints_files(&args(&["bash", "script.sh"])));
        assert!(!prints_files(&args(&["bash", "-c"])));
    }
}
