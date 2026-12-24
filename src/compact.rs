//! Lossless compaction of what the model sees after shell and search calls (Claude Code, Grok,
//! OpenCode): every path, line number and text stays, in the original order.

use crate::runners::strip_ansi;
use serde_json::{json, Value};

/// A reply must save this many characters, and one in twenty of the text.
const MIN_SAVED: usize = 200;
/// Fewer neighbouring paths stay one per line.
const MIN_PATHS: usize = 6;

/// A `PostToolUse` reply, with the sizes before and after in bytes.
pub struct Compacted {
    pub reply: Value,
    pub raw: u64,
    pub shown: usize,
}

/// Any surprise in the event gives `None`: the agent then sees the output as it is.
pub fn reply(event: &Value) -> Option<Compacted> {
    let response = event["tool_response"].as_object()?;
    let tool = event["tool_name"].as_str()?;
    // The model gets a preview of an output that was saved to a file, not this text.
    if response.contains_key("persistedOutputPath") {
        return None;
    }
    let (field, command) = match tool {
        "Bash" | "PowerShell" => {
            if response.get("interrupted") != Some(&Value::Bool(false))
                || response.get("isImage") != Some(&Value::Bool(false))
                || !response.get("stderr")?.is_string()
            {
                return None;
            }
            ("stdout", Some(event["tool_input"]["command"].as_str()?))
        }
        "Grep" if response.get("mode")? == "content" => ("content", None),
        _ => return None,
    };
    let text = response.get(field)?.as_str()?;
    let short = compact(text, command.map_or((false, true), programs))?;
    let (raw, shown) = (text.len() as u64, short.len());
    let mut output = response.clone();
    output.insert(field.into(), short.into());
    Some(updated(output.into(), raw, shown))
}

fn updated(output: Value, raw: u64, shown: usize) -> Compacted {
    Compacted {
        reply: json!({"hookSpecificOutput": {
            "hookEventName": "PostToolUse",
            "updatedToolOutput": output,
        }}),
        raw,
        shown,
    }
}

/// Grok's `PostToolUse` for its shell tool. A string replaces the text its model reads.
pub fn grok(event: &Value) -> Option<Compacted> {
    if event["tool_name"] != "Bash" || event["isBackgrounded"] == true {
        return None;
    }
    let result = &event["toolResult"];
    // A result that is too large for the event arrives as the model's text itself.
    let text = result
        .as_str()
        .or_else(|| result["output_for_prompt"].as_str())?;
    let short = compact(text, programs(event["tool_input"]["command"].as_str()?))?;
    let (raw, shown) = (text.len() as u64, short.len());
    Some(updated(short.into(), raw, shown))
}

/// What the OpenCode plugin sends after a call: the model's text in `output`.
pub fn opencode(event: &Value) -> Option<Compacted> {
    let text = event["output"].as_str()?;
    let kind = if event["tool"] == "glob" {
        (true, false)
    } else {
        programs(event["command"].as_str()?)
    };
    let short = compact(text, kind)?;
    let (raw, shown) = (text.len() as u64, short.len());
    Some(Compacted {
        reply: json!({ "output": short }),
        raw,
        shown,
    })
}

/// `lists` and `searches` say what the output can hold: paths, search results or both.
fn compact(text: &str, (lists, searches): (bool, bool)) -> Option<String> {
    // A shorter text cannot save enough.
    if text.len() < MIN_SAVED {
        return None;
    }
    let plain = strip_ansi(text);
    let mut lines: Vec<String> = plain.split('\n').map(str::to_owned).collect();
    let last = lines.len() - 1;
    for line in &mut lines[..last] {
        if line.ends_with('\r') {
            line.pop();
        }
    }
    if lists {
        lines = group_paths(lines);
    }
    if searches {
        lines = group_matches(&lines);
    }
    let short = lines.join("\n");
    let before = text.chars().count();
    let saved = before.saturating_sub(short.chars().count());
    (saved >= MIN_SAVED && saved * 20 >= before).then_some(short)
}

/// The words of each simple command, without what the quotes hold apart.
fn segments(command: &str) -> Vec<Vec<String>> {
    let mut segments = vec![Vec::new()];
    let mut word = String::new();
    let mut quote = None;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && quote != Some('\'') {
            if let Some(next) = chars.next_if(|n| "\"';|&()\r\n".contains(*n)) {
                if !matches!(next, '\r' | '\n') {
                    word.push(next);
                }
                continue;
            }
        }
        if let Some(open) = quote {
            if c == open {
                quote = None;
            } else {
                word.push(c);
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '#' if word.is_empty() => while chars.next_if(|n| *n != '\n').is_some() {},
            ' ' | '\t' | '\r' | '\n' | ';' | '|' | '&' | '(' | ')' | '{' | '}' | '`' => {
                let words: &mut Vec<String> = segments.last_mut().expect("never empty");
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                if !matches!(c, ' ' | '\t' | '\r') && !words.is_empty() {
                    segments.push(Vec::new());
                }
            }
            _ => word.push(c),
        }
    }
    if !word.is_empty() {
        segments.last_mut().expect("never empty").push(word);
    }
    segments
}

/// Whether the command runs a program that lists paths, and one that searches text.
fn programs(command: &str) -> (bool, bool) {
    // A heredoc body is data, and its words are no commands.
    if command.contains("<<") {
        return (false, false);
    }
    let (mut lists, mut searches) = (false, false);
    for words in segments(command) {
        let mut starts = vec![command_word(&words)];
        starts.extend(
            (0..words.len())
                .filter(|&i| matches!(words[i].as_str(), "-exec" | "-execdir"))
                .map(|i| i + 1),
        );
        for start in starts {
            let Some(first) = words.get(start) else {
                continue;
            };
            let name = first.rsplit(['/', '\\']).next().unwrap_or(first);
            let name = name.to_ascii_lowercase();
            let name = name.strip_suffix(".exe").unwrap_or(&name);
            let args = &words[start + 1..];
            let long = |flag: &str| args.iter().any(|a| a == flag);
            let short = |flag: char| {
                args.iter().take_while(|a| *a != "--").any(|a| {
                    a.strip_prefix('-').is_some_and(|f| {
                        f.chars().all(|c| c.is_ascii_alphanumeric()) && f.contains(flag)
                    })
                })
            };
            let only_names = || short('l') || long("--files-with-matches");
            match name {
                "find" | "fd" | "ls" | "get-childitem" | "gci" => lists = true,
                "rg" => {
                    searches = true;
                    lists |= only_names() || long("--files");
                }
                "grep" => {
                    searches = true;
                    lists |= only_names();
                }
                "select-string" | "findstr" => searches = true,
                "git" => {
                    let mut at = 0;
                    while args.get(at).is_some_and(|a| a.starts_with('-')) {
                        at += 1 + usize::from(args[at] == "-C" || args[at] == "-c");
                    }
                    match args.get(at).map(String::as_str) {
                        Some("ls-files") => lists = true,
                        Some("diff" | "show" | "log") => lists |= long("--name-only"),
                        Some("grep") => {
                            searches = true;
                            lists |= only_names() || long("--name-only");
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    (lists, searches)
}

/// The index of the program in a simple command, past assignments, keywords and wrappers.
fn command_word(words: &[String]) -> usize {
    let mut at = 0;
    while let Some(word) = words.get(at) {
        match word.as_str() {
            "do" | "then" | "else" | "elif" | "if" | "while" | "until" | "!" | "time"
            | "command" | "exec" | "nohup" | "sudo" | "env" => at += 1,
            "xargs" | "timeout" | "nice" => {
                at += 1;
                while words.get(at).is_some_and(|w| {
                    w.starts_with('-') || w.starts_with(|c: char| c.is_ascii_digit())
                }) {
                    at += 1;
                }
            }
            // `$files = Get-ChildItem`
            w if w.starts_with('$') && words.get(at + 1).is_some_and(|w| w == "=") => at += 2,
            w if w
                .split_once('=')
                .is_some_and(|(k, _)| k.chars().all(|c| c.is_alphanumeric() || c == '_')) =>
            {
                at += 1
            }
            _ => break,
        }
    }
    at
}

fn drive(line: &str) -> usize {
    match line.as_bytes() {
        [letter, b':', b'\\' | b'/', ..] if letter.is_ascii_alphabetic() => 2,
        _ => 0,
    }
}

/// `folder/` and `name` of a line that can be one path with a folder part.
fn path_parts(line: &str) -> Option<(&str, &str)> {
    if line.trim() != line
        || line[drive(line)..].contains(|c: char| c.is_control() || ":*?<>|".contains(c))
    {
        return None;
    }
    let (folder, name) = line.split_at(line.rfind(['/', '\\'])? + 1);
    (!name.is_empty()).then_some((folder, name))
}

fn group_paths(lines: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut at = 0;
    while at < lines.len() {
        let run: Vec<_> = lines[at..]
            .iter()
            .map_while(|line| path_parts(line))
            .collect();
        if run.is_empty() {
            out.push(lines[at].clone());
            at += 1;
            continue;
        }
        let end = at + run.len();
        // A space or quote in one name would make a line of names ambiguous.
        let plain = lines[at..end]
            .iter()
            .all(|line| !line.contains(|c: char| c.is_whitespace() || c == '\'' || c == '"'));
        if run.len() < MIN_PATHS || !plain {
            out.extend_from_slice(&lines[at..end]);
        } else {
            let mut folder = "";
            for (next, name) in run {
                if next != folder {
                    out.push(format!("{next} {name}"));
                    folder = next;
                } else {
                    let line = out.last_mut().expect("a folder line");
                    line.push(' ');
                    line.push_str(name);
                }
            }
        }
        at = end;
    }
    out
}

/// Whether `rest` is digits followed by `separator`.
fn numbered(rest: &str, separator: char) -> bool {
    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    after.len() < rest.len() && after.starts_with(separator)
}

/// PATH of a `PATH:LINE:TEXT` line.
fn match_path(line: &str) -> Option<&str> {
    let start = drive(line);
    let colon = start + line[start..].find(':')?;
    let path = &line[..colon];
    if !numbered(&line[colon + 1..], ':') || path.is_empty() || path.trim() != path {
        return None;
    }
    // Neither a line number of one file nor the hour of a time stamp is a path.
    let head = path.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = head.is_empty() || (head.len() < path.len() && head.ends_with([' ', 'T']));
    let context = path
        .trim_start_matches(|c: char| c.is_ascii_digit())
        .strip_prefix('-')
        .is_some_and(|rest| rest.starts_with(char::is_whitespace));
    (!number && !context).then_some(path)
}

/// Whether `line` is a `PATH-LINE-TEXT` context line of `path`.
fn context_of(line: &str, path: &str) -> bool {
    line.strip_prefix(path)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|rest| numbered(rest, '-'))
}

/// Writes neighbouring results of one file under its path, like `rg --heading`.
fn group_matches(lines: &[String]) -> Vec<String> {
    // Which file each line belongs to. Only a `:` line names one.
    let mut owner: Vec<Option<&str>> = Vec::with_capacity(lines.len());
    let mut current: Option<&str> = None;
    for line in lines {
        current = current
            .filter(|path| context_of(line, path))
            .or_else(|| match_path(line));
        owner.push(current);
    }
    let mut next: Option<&str> = None;
    for (at, line) in lines.iter().enumerate().rev() {
        if let Some(path) = next.filter(|path| context_of(line, path)) {
            owner[at] = Some(path);
        }
        next = owner[at];
    }
    let mut out = Vec::with_capacity(lines.len());
    let mut at = 0;
    while at < lines.len() {
        let mut end = at + 1;
        while end < lines.len() && owner[at].is_some() && owner[end] == owner[at] {
            end += 1;
        }
        match owner[at] {
            Some(path) if end - at > 1 => {
                out.push(path.to_owned());
                out.extend(
                    lines[at..end]
                        .iter()
                        .map(|line| line[path.len() + 1..].to_owned()),
                );
                // Another line right below must not read as part of the group.
                let apart = lines.get(end).is_some_and(|line| {
                    let group = owner[end].is_some() && owner.get(end + 1) == Some(&owner[end]);
                    !(group || line.is_empty() || line == "--" || match_path(line).is_some())
                });
                if apart {
                    out.push(String::new());
                }
            }
            _ => out.extend_from_slice(&lines[at..end]),
        }
        at = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(text: &str) -> String {
        group_paths(text.split('\n').map(str::to_owned).collect()).join("\n")
    }

    fn matches(text: &str) -> String {
        group_matches(&text.split('\n').map(str::to_owned).collect::<Vec<_>>()).join("\n")
    }

    #[test]
    fn path_lists_group_neighbours_of_one_folder() {
        assert_eq!(
            paths("src/a/one.js\nsrc/a/two.js\nsrc/a/b/three.js\nsrc/a/four.js\nsrc/c/x\nsrc/c/y\nREADME.md\nsrc/c/z"),
            "src/a/ one.js two.js\nsrc/a/b/ three.js\nsrc/a/ four.js\nsrc/c/ x y\nREADME.md\nsrc/c/z"
        );
        assert_eq!(
            paths(
                "src\\m\\a.js\nsrc\\m\\b.js\nsrc\\m\\c.js\nC:\\w\\d.js\nC:\\w\\e.js\nC:\\w\\f.js"
            ),
            "src\\m\\ a.js b.js c.js\nC:\\w\\ d.js e.js f.js"
        );
    }

    #[test]
    fn path_lists_that_could_be_read_two_ways_stay() {
        for odd in ["a/my file", "a/it's", "a/\"q\""] {
            let text = format!("a/1\na/2\na/3\n{odd}\na/4\na/5\na/6");
            assert_eq!(paths(&text), text);
        }
        for text in [
            "a/1\na/2\na/3\na/4\na/5",
            "a/1\na/2\na/3\nroot\na/4\na/5\na/6",
            "a/b:1\na/b:2\na/b:3\na/b:4\na/b:5\na/b:6",
        ] {
            assert_eq!(paths(text), text);
        }
    }

    #[test]
    fn matches_go_under_their_path() {
        assert_eq!(
            matches("a.js:1:x\na.js:9:y:2:z\nb.js:3:w\nC:\\a\\b.js:12:t\nC:\\a\\b.js:13:u"),
            "a.js\n1:x\n9:y:2:z\nb.js:3:w\nC:\\a\\b.js\n12:t\n13:u"
        );
    }

    #[test]
    fn context_lines_join_the_file_a_match_names() {
        assert_eq!(
            matches("src/a-b.js-4-at \"10:12:00\"\nsrc/a-b.js:5:hit\nsrc/a-b.js-6-after\n--\nsrc/a-b.js-20-before\nsrc/a-b.js:21:hit\n--\nc.js-1-alone"),
            "src/a-b.js\n4-at \"10:12:00\"\n5:hit\n6-after\n--\nsrc/a-b.js\n20-before\n21:hit\n--\nc.js-1-alone"
        );
    }

    #[test]
    fn a_line_of_another_kind_is_kept_apart_from_a_group() {
        assert_eq!(
            matches("a:1:x\na:2:y\nDone\na:1:x\na:2:y\nb:1:z\nb:2:z"),
            "a\n1:x\n2:y\n\nDone\na\n1:x\n2:y\nb\n1:z\n2:z"
        );
    }

    #[test]
    fn numbers_and_time_stamps_are_no_paths() {
        for text in [
            "12:30:one\n12:30:two",
            "2026-12-22T10:00:01 a\n2026-12-22T10:00:02 b",
            "Dec 22 10:00:01 a\nDec 22 10:00:02 b",
            "7-  x.js:3:a\n7-  x.js:4:b",
        ] {
            assert_eq!(matches(text), text);
        }
    }

    #[test]
    fn only_a_command_word_counts() {
        for (command, expected) in [
            ("cat a.js", (false, false)),
            ("echo 'grep ls' && cat grep.txt # ls", (false, false)),
            ("cd x && grep -rn foo src", (false, true)),
            ("grep -rl foo src", (true, true)),
            ("git -C x ls-files | head", (true, false)),
            ("git diff --name-only", (true, false)),
            ("git diff", (false, false)),
            ("git grep -n foo", (false, true)),
            ("rg --files", (true, true)),
            (
                "LC_ALL=C /usr/bin/find . -exec grep -n x {} \\;",
                (true, true),
            ),
            ("ls src | xargs -n 1 grep -n x", (true, true)),
            ("$f = Get-ChildItem -r; $f | Select-String x", (true, true)),
            ("cat <<EOF\ngrep\nEOF", (false, false)),
        ] {
            assert_eq!(programs(command), expected, "{command}");
        }
    }

    fn results(path: &str, lines: usize) -> String {
        (1..=lines)
            .map(|n| format!("{path}:{n}:value\r\n"))
            .collect()
    }

    #[test]
    fn source_text_without_a_search_keeps_its_lines() {
        let text = results("a", 60);
        let shown = compact(&text, programs("cat a.txt"));
        // Only the carriage returns go, and 60 of them are not enough.
        assert_eq!(shown, None);
        let text = results("a", 260);
        assert_eq!(
            compact(&text, programs("cat a.txt")).unwrap(),
            text.replace('\r', "")
        );
    }

    #[test]
    fn a_reply_needs_enough_saving() {
        let long = results("src/modules/billing/view.js", 20);
        let shown = compact(
            &format!("\x1b[32m{long}\x1b[0m"),
            programs("grep -rn value ."),
        )
        .unwrap();
        assert!(
            shown.starts_with("src/modules/billing/view.js\n1:value\n2:value\n"),
            "{shown}"
        );
        assert!(!shown.contains(['\r', '\x1b']), "{shown}");
        let few = results("src/modules/billing/view.js", 5);
        assert_eq!(compact(&few, programs("grep -rn value .")), None);
        // Enough characters, but under five percent.
        let padded = format!("{long}{}", "x".repeat(20_000));
        assert_eq!(compact(&padded, programs("grep -rn value .")), None);
    }

    #[test]
    fn other_shapes_get_no_reply() {
        let stdout = results("src/modules/billing/view.js", 20);
        let base = json!({"tool_name":"Bash","tool_input":{"command":"grep -rn value ."},
            "tool_response":{"stdout":stdout,"stderr":"","interrupted":false,"isImage":false,"noOutputExpected":false}});
        assert!(reply(&base).is_some());
        for (key, value) in [
            ("interrupted", json!(true)),
            ("isImage", json!(true)),
            ("persistedOutputPath", json!("x")),
            ("stdout", json!(1)),
            ("stderr", Value::Null),
        ] {
            let mut event = base.clone();
            event["tool_response"][key] = value;
            assert!(reply(&event).is_none(), "{key}");
        }
        // Other fields pass through as they are.
        let mut event = base.clone();
        event["tool_response"]["bashEditDiff"] = json!([{"filePath":"a"}]);
        let output = &reply(&event).unwrap().reply["hookSpecificOutput"]["updatedToolOutput"];
        assert_eq!(output["bashEditDiff"], json!([{"filePath":"a"}]));
        let mut event = base.clone();
        event["tool_response"] = json!("Error: exit 1");
        assert!(reply(&event).is_none());
        let grep = json!({"tool_name":"Grep","tool_response":{"mode":"files_with_matches",
            "content":stdout,"numFiles":1,"filenames":[]}});
        assert!(reply(&grep).is_none());
    }
}
