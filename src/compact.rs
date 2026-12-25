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
    let short = compact(text, command.map_or(Kind::SEARCH, kind))?;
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
    let short = compact(text, kind(event["tool_input"]["command"].as_str()?))?;
    let (raw, shown) = (text.len() as u64, short.len());
    Some(updated(short.into(), raw, shown))
}

/// What the OpenCode plugin sends after a call: the model's text in `output`.
pub fn opencode(event: &Value) -> Option<Compacted> {
    let text = event["output"].as_str()?;
    let kind = if event["tool"] == "glob" {
        Kind::LIST
    } else {
        kind(event["command"].as_str()?)
    };
    let short = compact(text, kind)?;
    let (raw, shown) = (text.len() as u64, short.len());
    Some(Compacted {
        reply: json!({ "output": short }),
        raw,
        shown,
    })
}

/// What an output can hold.
#[derive(Clone, Copy, Default)]
struct Kind {
    /// Lists of paths, and no line of a file.
    lists: bool,
    /// Results of a search.
    searches: bool,
    /// Lines of a file, which can look like either.
    prints: bool,
}

impl Kind {
    const LIST: Self = Self {
        lists: true,
        searches: false,
        prints: false,
    };
    const SEARCH: Self = Self {
        lists: false,
        searches: true,
        prints: false,
    };
}

fn compact(text: &str, kind: Kind) -> Option<String> {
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
    if kind.lists {
        lines = group_paths(lines);
    }
    if kind.searches {
        lines = group_matches(&lines, kind.prints);
    }
    let short = lines.join("\n");
    let before = text.chars().count();
    let saved = before.saturating_sub(short.chars().count());
    (saved >= MIN_SAVED && saved * 20 >= before).then_some(short)
}

/// One command of a script.
#[derive(Default)]
struct Simple {
    /// It reads the output of the one before.
    piped: bool,
    /// What it prints goes into a word of another command or into a file.
    hidden: bool,
    /// It is in a `$(...)` that is not printed, so a variable may hold what it prints.
    kept: bool,
    /// It starts with a quoted text, which PowerShell prints.
    quoted: bool,
    words: Vec<String>,
}

impl Simple {
    /// Whether a `$(...)` in the word that comes next is printed, as by `echo`.
    fn shows_words(&self, word: &str) -> bool {
        match self.words.get(command_word(&self.words)) {
            Some(first) => matches!(
                program(first).as_str(),
                "echo" | "printf" | "write-host" | "write-output" | "write"
            ),
            None => self.quoted || (self.words.is_empty() && word.is_empty()),
        }
    }
}

/// The commands of a script in the syntax that shells and PowerShell share.
struct Script<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    commands: Vec<Simple>,
    /// A command or a loop reads a file with `<`.
    reads_file: bool,
    /// `\` takes the meaning of the next character, as in every shell but PowerShell.
    escapes: bool,
}

impl Script<'_> {
    /// `None` if it nests too deeply.
    fn read(command: &str, escapes: bool) -> Option<Script<'_>> {
        let mut script = Script {
            chars: command.chars().peekable(),
            commands: Vec::new(),
            reads_file: false,
            escapes,
        };
        script.commands_until_end(false, false, 0)?;
        Some(script)
    }

    fn end_word(word: &mut String, now: &mut Simple) {
        if !word.is_empty() {
            now.words.push(std::mem::take(word));
        }
    }

    fn end_command(&mut self, word: &mut String, now: &mut Simple, hidden: bool) {
        Self::end_word(word, now);
        if !now.words.is_empty() {
            let next = Simple {
                hidden,
                kept: hidden,
                ..Default::default()
            };
            self.commands.push(std::mem::replace(now, next));
        }
    }

    /// Skips to the end of `open` brackets, past quoted texts.
    fn skip(&mut self, mut open: usize, (start, end): (char, char)) {
        let mut quote = None;
        for c in self.chars.by_ref() {
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '\'' || c == '"' => quote = Some(c),
                None if c == start => open += 1,
                None if c == end => {
                    open -= 1;
                    if open == 0 {
                        return;
                    }
                }
                None => {}
            }
        }
    }

    /// `{a,b}` or `{}` in a word, and no block of commands.
    fn braces(&mut self) -> Option<String> {
        let mut text = String::from("{");
        for c in self.chars.clone().take(256) {
            if c.is_whitespace() || c == ';' {
                return None;
            }
            text.push(c);
            if c == '}' {
                self.chars.nth(text.chars().count() - 2);
                return Some(text);
            }
        }
        None
    }

    /// Reads to the end, or with `inner` to the `)` of a `$(...)`.
    fn commands_until_end(&mut self, inner: bool, hidden: bool, depth: usize) -> Option<()> {
        if depth > 8 {
            return None;
        }
        let mut now = Simple {
            hidden,
            kept: hidden,
            ..Default::default()
        };
        let mut word = String::new();
        let mut quote = None;
        let mut groups = 0usize;
        while let Some(c) = self.chars.next() {
            if c == '\\' && quote != Some('\'') {
                let escapes = self.escapes;
                let taken =
                    |n: &char| matches!(n, '\r' | '\n') || (escapes && "\"';|&()<>\\".contains(*n));
                if let Some(next) = self.chars.next_if(taken) {
                    if !matches!(next, '\r' | '\n') {
                        word.push(next);
                    }
                    continue;
                }
            }
            if c == '$' && quote != Some('\'') && self.chars.next_if_eq(&'(').is_some() {
                if self.chars.next_if_eq(&'(').is_some() {
                    self.skip(2, ('(', ')'));
                } else {
                    let hidden = hidden || !now.shows_words(&word);
                    self.commands_until_end(true, hidden, depth + 1)?;
                }
                word.push_str("$()");
                continue;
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
                '\'' | '"' => {
                    now.quoted |= word.is_empty() && now.words.is_empty();
                    quote = Some(c);
                }
                '#' if word.is_empty() => while self.chars.next_if(|n| *n != '\n').is_some() {},
                // PowerShell goes on in the next line.
                '`' if matches!(self.chars.peek(), Some('\r' | '\n')) => {
                    while self.chars.next_if(|n| matches!(n, '\r' | '\n')).is_some() {}
                    Self::end_word(&mut word, &mut now);
                }
                '>' if matches!(word.as_str(), "" | "1" | "&" | "*") => {
                    let to: String = self
                        .chars
                        .clone()
                        .skip_while(|c| *c == ' ')
                        .take(8)
                        .collect();
                    now.hidden |= !to.starts_with('&') && to != "/dev/std" && to != "/dev/tty";
                    word.push(c);
                }
                '<' if word.is_empty() && self.chars.peek() != Some(&'(') => {
                    let from: String = self
                        .chars
                        .clone()
                        .skip_while(|c| *c == ' ')
                        .take(9)
                        .collect();
                    self.reads_file |= from != "/dev/null";
                    word.push(c);
                }
                '&' if word.ends_with(['>', '<']) || self.chars.peek() == Some(&'>') => {
                    word.push(c);
                }
                '|' if word.ends_with('>') => word.push(c),
                '(' if word.ends_with(['<', '>']) => {
                    self.commands_until_end(true, true, depth + 1)?;
                    word.push_str("()");
                }
                // The arguments of a method, or a list.
                '(' if !matches!(word.as_str(), "" | "@") => {
                    self.skip(1, ('(', ')'));
                    word.push_str("()");
                }
                ')' if inner && groups == 0 => {
                    self.end_command(&mut word, &mut now, hidden);
                    return Some(());
                }
                '(' => {
                    word.clear();
                    groups += 1;
                    self.end_command(&mut word, &mut now, hidden);
                }
                ')' => {
                    groups = groups.saturating_sub(1);
                    self.end_command(&mut word, &mut now, hidden);
                    // `(Get-Item x).FullName`
                    if self.chars.peek() == Some(&'.') {
                        let member = |c: &char| c.is_alphanumeric() || matches!(c, '.' | '_');
                        while self.chars.next_if(member).is_some() {}
                        if self.chars.next_if_eq(&'(').is_some() {
                            self.skip(1, ('(', ')'));
                        }
                    }
                }
                '{' if word.ends_with('$') => {
                    self.skip(1, ('{', '}'));
                    word.push_str("{}");
                }
                '{' => match self.braces() {
                    Some(text) => word.push_str(&text),
                    None => self.end_command(&mut word, &mut now, hidden),
                },
                ' ' | '\t' | '\r' => Self::end_word(&mut word, &mut now),
                '|' => {
                    let or = self.chars.next_if_eq(&'|').is_some();
                    self.chars.next_if_eq(&'&');
                    self.end_command(&mut word, &mut now, hidden);
                    now.piped = !or;
                }
                '\n' | ';' | '&' | '}' | '`' => self.end_command(&mut word, &mut now, hidden),
                _ => word.push(c),
            }
        }
        self.end_command(&mut word, &mut now, hidden);
        Some(())
    }
}

/// The name of a program without its folder, `.exe` and a block written right behind it.
fn program(word: &str) -> String {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let name = name.split('{').next().unwrap_or(name).to_ascii_lowercase();
    match name.strip_suffix(".exe") {
        Some(name) => name.to_owned(),
        None => name,
    }
}

/// What the command prints. A printed file can hold lines that look like paths, and those must
/// stay as they are, so a command that prints one is no list.
fn kind(command: &str) -> Kind {
    // A heredoc body is data, and its words are no commands.
    if command.contains("<<") {
        return Kind::default();
    }
    let posix = kind_in(command, true);
    let escaped = |pair: &[u8]| pair[0] == b'\\' && b"\"';|&()<>\\".contains(&pair[1]);
    if !command.as_bytes().windows(2).any(escaped) {
        return posix;
    }
    // `"src\"` ends there in PowerShell. The shell is not known, so both readings must agree.
    let other = kind_in(command, false);
    Kind {
        lists: posix.lists && other.lists,
        searches: posix.searches || other.searches,
        prints: posix.prints || other.prints,
    }
}

fn kind_in(command: &str, escapes: bool) -> Kind {
    let Some(script) = Script::read(command, escapes) else {
        return Kind::default();
    };
    let lower = command.to_ascii_lowercase();
    let word = |text: &&str| {
        lower.match_indices(*text).any(|(at, _)| {
            !lower[at + text.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        })
    };
    // The text of a result, or of a file that a method reads.
    let lines_only = [
        ".line",
        "property line",
        "select line",
        "select-object line",
    ]
    .iter()
    .any(word);
    let read_by_method = ["::readall", "::readlines", ".readtoend(", ".readline("]
        .iter()
        .any(|name| lower.contains(name));
    let (mut lists, mut searches) = (false, false);
    let mut prints = script.reads_file || read_by_method;
    // What a variable may hold, and whether one is printed.
    let (mut held, mut shows_variable) = (false, false);
    for Simple {
        piped,
        hidden,
        kept,
        quoted,
        words,
    } in script.commands
    {
        if hidden && !kept {
            continue;
        }
        let shown = (lists, searches, prints);
        let word = command_word(&words);
        let filter = piped && !words[..word].iter().any(|w| w == "xargs");
        // `env` alone prints the variables.
        prints |= word == words.len() && words.last().is_some_and(|w| w == "env");
        let mut starts = vec![word];
        starts.extend(
            (0..words.len())
                .filter(|&i| match words[i].as_str() {
                    "-exec" | "-execdir" => true,
                    "-x" | "-X" | "--exec" | "--exec-batch" => {
                        words.get(word).is_some_and(|name| program(name) == "fd")
                    }
                    _ => false,
                })
                .map(|i| i + 1)
                .take(16),
        );
        for start in starts {
            let Some(first) = words.get(start) else {
                continue;
            };
            let filter = filter && start == word;
            let name = program(first);
            let args = &words[start + 1..];
            let long = |flags: &[&str]| args.iter().any(|a| flags.contains(&a.as_str()));
            let short = |flag: char| {
                args.iter().take_while(|a| *a != "--").any(|a| {
                    a.strip_prefix('-').is_some_and(|f| {
                        f.chars().all(|c| c.is_ascii_alphanumeric()) && f.contains(flag)
                    })
                })
            };
            let operand =
                |a: &&String| !a.starts_with('-') && !a.starts_with("2>") && *a != "/dev/null";
            let operands = || args.iter().filter(operand).count();
            let only_names =
                || short('l') || long(&["--files-with-matches", "--files-without-match"]);
            // A result with a line number or a count is no line as the file has it.
            let numbered =
                || "nc".contains(short) || long(&["--line-number", "--count", "--count-matches"]);
            match name.as_str() {
                "find" | "fd" | "ls" | "dir" | "get-childitem" | "gci" => lists = true,
                "rg" => {
                    searches = true;
                    // `-ePATTERN` leaves only paths.
                    let given = args.iter().any(|a| {
                        (a.starts_with("-e") && a.len() > 2) || a.starts_with("--regexp=")
                    });
                    let names = short('H')
                        || long(&["--with-filename"])
                        || (operands() + usize::from(given) < 2
                            && !short('I')
                            && !long(&["--no-filename"]));
                    let files = only_names() || long(&["--files"]);
                    prints |= !(filter || files || numbered() || names);
                    lists |= files;
                }
                "grep" | "egrep" | "fgrep" => {
                    searches = true;
                    let names = ("rRH".contains(short)
                        || long(&["--recursive", "--with-filename"]))
                        && !short('h')
                        && !long(&["--no-filename"]);
                    let quiet = only_names() || "Lq".contains(short) || long(&["--quiet"]);
                    prints |= !(filter || quiet || numbered() || names);
                    lists |= only_names();
                }
                "select-string" | "sls" => {
                    searches = true;
                    prints |= lines_only
                        || (!filter && args.iter().any(|a| a.eq_ignore_ascii_case("-raw")));
                }
                "findstr" => {
                    searches = true;
                    let option =
                        |a: &String| ["/n", "/m", "/s"].contains(&a.to_ascii_lowercase().as_str());
                    prints |= !filter && !args.iter().any(option);
                }
                "git" => {
                    let mut at = 0;
                    while args.get(at).is_some_and(|a| a.starts_with('-')) {
                        at += 1 + usize::from(args[at] == "-C" || args[at] == "-c");
                    }
                    let action = args.get(at).map_or("", String::as_str);
                    let patch = short('p') || short('u') || long(&["--patch"]);
                    match action {
                        "ls-files" => lists = true,
                        "diff" | "show" | "log" => {
                            let names = long(&["--name-only"]);
                            // These lines hold a space or a tab.
                            let brief = names
                                || long(&["--stat", "--numstat", "--name-status"])
                                || (action == "log" && long(&["--oneline"]));
                            // The body of a message.
                            let body = |a: &String| {
                                (a.starts_with("--format") || a.starts_with("--pretty"))
                                    && a.to_ascii_lowercase().contains("%b")
                            };
                            lists |= names;
                            prints |= patch || !brief || args.iter().any(body);
                        }
                        "stash" => prints |= patch,
                        "status" => prints |= short('v') || long(&["--verbose"]),
                        "grep" => {
                            searches = true;
                            lists |= only_names() || long(&["--name-only"]);
                            prints |= short('h') && !numbered();
                        }
                        action => {
                            let quiet =
                                "add branch checkout clean clone commit fetch init merge mv \
                                         pull push rebase remote reset restore rev-parse rm \
                                         switch tag worktree";
                            prints |= !quiet.split_ascii_whitespace().any(|name| name == action);
                        }
                    }
                }
                "cat" | "type" => prints |= !filter || operands() > 0,
                name if filter && filters(name) => prints |= filters_file(name, args),
                // A text on its own, as PowerShell prints it.
                _ if quoted && words.len() == 1 && first.contains(' ') => {
                    prints |= first.contains(['/', '\\']);
                }
                name => prints |= !is_quiet(name, args),
            }
            let variable = |a: &String| {
                a.split('$')
                    .skip(1)
                    .any(|rest| rest.starts_with(|c: char| c.is_alphabetic() || "_{".contains(c)))
            };
            shows_variable |= match name.as_str() {
                "echo" | "printf" | "write-host" | "write-output" | "write" => {
                    args.iter().any(variable)
                }
                _ => variable(first) && args.is_empty(),
            };
        }
        if kept {
            held |= prints;
            (lists, searches, prints) = shown;
        }
    }
    prints |= held && shows_variable;
    Kind {
        lists: lists && !prints,
        searches,
        prints,
    }
}

/// Whether a filter behind a `|` gets a file to print instead.
fn filters_file(name: &str, args: &[String]) -> bool {
    let operands = || {
        args.iter()
            .filter(|a| !a.starts_with('-') && !a.starts_with("2>") && *a != "/dev/null")
    };
    match name {
        "head" | "tail" | "tac" | "nl" | "less" | "more" => {
            operands().any(|a| !a.starts_with(|c: char| c.is_ascii_digit() || c == '+'))
        }
        "sed" | "awk" | "gawk" => {
            let option = |a: &String| matches!(a.as_str(), "-e" | "-f" | "-F" | "-v");
            operands().count() > 1 && !args.iter().any(option)
        }
        _ => false,
    }
}

/// Whether a program after a `|` prints what it reads, and no file.
fn filters(name: &str) -> bool {
    let names = "sort uniq head tail sed awk gawk cut tr wc nl column fmt rev tac tee less more \
                 jq perl select-object select where-object where ? sort-object foreach-object \
                 foreach % format-table ft format-list fl format-wide out-string out-host \
                 out-null measure-object measure group-object group get-unique tee-object \
                 split-path resolve-path convert-path get-item";
    names.split_ascii_whitespace().any(|known| known == name)
}

/// Whether a command prints nothing, or only what holds no line of a file.
fn is_quiet(name: &str, args: &[String]) -> bool {
    let first = args.first().map(String::as_str);
    match name {
        // All variables.
        "set" | "export" | "declare" => !matches!(first, None | Some("-p")),
        // `$files.Count` or `$x = 1`, but `$TOOL file` runs a program.
        _ if name.starts_with('$') => {
            // `-eq` is an operator and `-n` an option.
            let option = |word: &str| word.len() == 2 && word.as_bytes()[1].is_ascii_alphabetic();
            first.is_none_or(|word| {
                (word.starts_with(['-', '=', '+']) && !option(word)) || word == "in"
            })
        }
        _ if name.starts_with('[') && name.len() > 2 => {
            !name.contains("::read") && !name.contains("::write")
        }
        _ => {
            let names = "command cd pushd popd set-location sl push-location pop-location pwd \
                         get-location echo printf write-host write-output unset local read for \
                         foreach done fi case esac in function param try catch finally switch \
                         break continue exit return true false : test [ [[ source . alias shopt \
                         trap shift let mkdir rm cp mv ln touch chmod chown sleep wait clear \
                         cls new-item remove-item copy-item move-item rename-item start-sleep \
                         test-path resolve-path split-path join-path out-null date whoami \
                         hostname uname basename dirname realpath readlink which where whereis \
                         du df stat file wc tree get-date";
            names.split_ascii_whitespace().any(|known| known == name)
        }
    }
}

/// The index of the program in a simple command, past assignments, keywords and wrappers.
fn command_word(words: &[String]) -> usize {
    let mut at = 0;
    while let Some(word) = words.get(at) {
        match word.as_str() {
            // `command -v git` runs nothing.
            "command" if words.get(at + 1).is_some_and(|w| w.starts_with('-')) => break,
            "do" | "then" | "else" | "elif" | "elseif" | "if" | "while" | "until" | "!"
            | "time" | "command" | "exec" | "nohup" | "sudo" | "env" => at += 1,
            "xargs" | "timeout" | "nice" => {
                at += 1;
                while let Some(option) = words
                    .get(at)
                    .filter(|w| w.starts_with('-') || w.starts_with(|c: char| c.is_ascii_digit()))
                {
                    at += 1 + usize::from(matches!(option.as_str(), "-I" | "-d"));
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

/// Whether `line` is a `PATH-LINE-TEXT` context line of `path`, and no match in another file
/// such as `app-2026-12-01.log` next to `app`, whose longer name has an extension.
fn context_of(line: &str, path: &str) -> bool {
    line.strip_prefix(path)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|rest| numbered(rest, '-'))
        && match_path(line).is_none_or(|own| {
            let rest = own.get(path.len()..).unwrap_or_default();
            !rest.contains('.') || own.contains([' ', '\t', '"', '\''])
        })
}

/// Writes neighbouring results of one file under its path, like `rg --heading`.
/// With `prints`, a line such as `localhost:5432:app` may be one of a file, so the path must
/// look like one.
fn group_matches(lines: &[String], prints: bool) -> Vec<String> {
    let like_path = |path: &&str| {
        let extension = path.rsplit_once('.').map_or("", |(_, extension)| extension);
        path.contains(['/', '\\']) || extension.starts_with(|c: char| c.is_ascii_alphabetic())
    };
    // Which file each line belongs to. Only a `:` line names one.
    let mut owner: Vec<Option<&str>> = Vec::with_capacity(lines.len());
    let mut current: Option<&str> = None;
    for line in lines {
        current = current
            .filter(|path| context_of(line, path))
            .or_else(|| match_path(line).filter(|path| !prints || like_path(path)));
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

    fn programs(command: &str) -> (bool, bool) {
        let kind = kind(command);
        (kind.lists, kind.searches)
    }

    fn paths(text: &str) -> String {
        group_paths(text.split('\n').map(str::to_owned).collect()).join("\n")
    }

    fn matches(text: &str) -> String {
        group_matches(
            &text.split('\n').map(str::to_owned).collect::<Vec<_>>(),
            false,
        )
        .join("\n")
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
    fn a_match_in_a_file_with_a_longer_name_is_no_context_line() {
        let text = "logs/app:1:x\nlogs/app-2026-12-01.log:3:y\nlogs/app:2:z";
        assert_eq!(matches(text), text);
        assert_eq!(
            matches("app:1:x\napp-2-y\napp-2026-1.log:3:y\napp-2026-1.log:4:z"),
            "app\n1:x\n2-y\napp-2026-1.log\n3:y\n4:z"
        );
        // A context line that holds what looks like a match.
        assert_eq!(
            matches("a.js:12:x\na.js-13-host:8080:x\na.js:14:x"),
            "a.js\n12:x\n13-host:8080:x\n14:x"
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
            // A file that is printed as well may hold lines that look like paths.
            ("cat .gitignore; find packages -type f", (false, false)),
            ("find . -name '*.txt' | xargs cat", (false, false)),
            ("find . -name '*.txt' -exec cat {} +", (false, false)),
            ("for f in a b; do cat $f; done; rg --files", (false, true)),
            ("grep dist .gitignore; ls -R", (false, true)),
            ("git show HEAD:list; git ls-files", (false, false)),
            (
                "cd x && echo '== a' && find a | sort | head -50 || true",
                (true, false),
            ),
            ("$f = Get-ChildItem -r; $f | Select-String x", (true, true)),
            ("cat <<EOF\ngrep\nEOF", (false, false)),
        ] {
            assert_eq!(programs(command), expected, "{command}");
        }
    }

    #[test]
    fn a_command_that_only_lists_paths_is_known_in_every_form() {
        for command in [
            "find packages -type f 2>&1 | head -50",
            "find packages -type f 2>&1",
            "ls -R packages 2>/dev/null",
            "find a -type f; echo done 1>&2",
            "npm run build &>/dev/null; ls -R dist",
            "npm run build > build.log 2>&1 && ls -R dist",
            "find ${DIR} -type f",
            "find ${DIR:-a b} -type f",
            "find src/{a,b} -type f",
            "ls -R packages/{a,b}",
            "find $(pwd) -type f",
            "cd \"$(git rev-parse --show-toplevel)\" && ls -R",
            "echo \"$(date) $((1 + 2)) $(ls | wc -l)\"; ls -R",
            "x=$(cat list.txt); ls -R",
            "arr=(a b); ls -R \"${arr[@]}\"",
            "for f in $(cat list.txt); do ls -d $f/*; done",
            "(cd x && find packages -type f) | sort",
            "{ find a; find b; } | sort -u",
            "(find a; find b) |\n  sort",
            "pwd; du -sh .; wc -l x; ls -R",
            "source .venv/bin/activate && ls -R",
            ". ./env.sh; ls -R",
            "git status --short; git log --oneline -5; git ls-files",
            "git fetch -q && git ls-files",
            "git add -A && git diff --cached --name-only",
            "grep -q x a.txt && ls -R",
            "find . -name '*.rs' | xargs -I {} dirname {}",
            "find . -type f -exec basename {} \\;",
            "gci -r -n 2>&1",
            "(Get-ChildItem -Recurse -File).FullName",
            "(Get-ChildItem -Recurse -File).FullName.Replace('(', '')",
            "Get-ChildItem -Recurse `\r\n  -Filter *.rs",
            "Set-Location x; gci -r | % { $_.FullName }",
            "gci -r | %{$_.FullName} | Out-String",
            "gci -r | ForEach-Object { Resolve-Path $_ -Relative }",
            "gci -r | Where-Object {$_.Length -gt 3} | Select-Object -ExpandProperty FullName",
            "foreach ($f in $dirs) { Get-ChildItem $f -Name }",
            "if (Test-Path x) { gci x -r -n } else { 'not there' }",
            "[Console]::OutputEncoding = [Text.Encoding]::UTF8; gci -r -n",
            r"find . \( -name a -o -name b \) -type f",
            "find . -type f \\\n  -name x",
            r#"gci "C:\proj\src" -r -n"#,
            "command -v git; git ls-files",
            "npm run build > build.log; echo \"exit $?\"; ls -R dist",
            "n=$(wc -l x); echo \"$n\"; ls -R",
            "gci -r | sls x | % { $_.LineNumber }; gci -n",
            "ls -R | head -n 20 2>/dev/null",
            "ls -R | tail -n +5 | sed 's/a/b/'",
            "rg --files-without-match x",
        ] {
            assert!(programs(command).0, "{command}");
        }
    }

    #[test]
    fn a_command_that_also_prints_a_file_is_no_list() {
        for command in [
            "ls; grep -rh packages .gitignore .dockerignore",
            "ls; git grep -h packages",
            "ls; git diff .gitignore",
            "ls; findstr packages .gitignore",
            "ls; echo \"$(cat .gitignore)\"",
            "ls; printf '%s\\n' \"$(<notes.txt)\"",
            "ls; while read -r l; do echo \"$l\"; done < .gitignore",
            "ls | cat .gitignore",
            "ls; rg -r x . notes.txt",
            "ls; rg -I x src notes",
            "find . | parallel cat",
            "find . -name x.sh | bash",
            "ls; $CAT notes.txt",
            "ls; \"$TOOL\" dump",
            "ls; set",
            "ls; env",
            "ls; export -p",
            "gci; \"$(Get-Content notes.txt -Raw)\"",
            "gci; $(Get-Content notes.txt -Raw)",
            "gci; @(Get-Content notes.txt)",
            "gci; Select-String -Path x -Pattern . -Raw",
            "gci; [IO.File]::ReadAllText('x')",
            "ls; bash -c 'cat x'",
            "ls; head -50 x",
            "ls; (cat x) | sort",
            "ls; { cat x; } 2>&1",
            "ls; cat x 2>/dev/null",
            "ls && (cd a && sed -n 1,5p x)",
            r#"gci "C:\\proj\src\"; Get-Content .gitignore"#,
            r"gci src\; Get-Content .gitignore",
            r#"ls "C:\\proj\\"; cat .gitignore"#,
            "git ls-files; git show --oneline HEAD~1",
            "git ls-files; git log --oneline -p -1",
            "git ls-files; git diff --stat -p",
            "git ls-files; git stash show -p",
            "git ls-files; git status -v -v",
            "git log --name-only --format=%B",
            "gci; (Select-String -Path x -Pattern .).Line",
            "gci; Select-String . x | ForEach-Object { $_.Line }",
            "gci; sls . x | select -ExpandProperty Line",
            "c=$(cat x); echo \"$c\"; ls -R",
            "$c = $(Get-Content x); $c; gci -r",
            "ls src; fd -e txt -X cat",
            "fd notes -x cat {}",
            "ls; rg -e. .gitignore",
            "ls; rg --regexp=. .gitignore",
            "ls | head -20 .gitignore",
            "ls | sed -n 1,5p .gitignore",
            "ls; $CAT -n .gitignore",
            "gci; [string]::Join(\"`n\", [IO.File]::ReadAllLines('x'))",
            "gci; $r.ReadToEnd()",
            "ls; cat x >/dev/stderr",
        ] {
            assert!(!programs(command).0, "{command}");
        }
        // Nested too deeply to be read.
        assert_eq!(
            programs(&format!("ls {}", "$(".repeat(50_000))),
            (false, false)
        );
        for part in ["{", "{(\"'`|", "$x(", "-exec ", "a|"] {
            let started = std::time::Instant::now();
            programs(&format!("ls {}", part.repeat(60_000)));
            assert!(started.elapsed().as_secs() < 5, "{part}");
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
        let shown = compact(&text, kind("cat a.txt"));
        // Only the carriage returns go, and 60 of them are not enough.
        assert_eq!(shown, None);
        let text = results("a", 260);
        assert_eq!(
            compact(&text, kind("cat a.txt")).unwrap(),
            text.replace('\r', "")
        );
    }

    #[test]
    fn a_reply_needs_enough_saving() {
        let long = results("src/modules/billing/view.js", 20);
        let shown = compact(&format!("\x1b[32m{long}\x1b[0m"), kind("grep -rn value .")).unwrap();
        assert!(
            shown.starts_with("src/modules/billing/view.js\n1:value\n2:value\n"),
            "{shown}"
        );
        assert!(!shown.contains(['\r', '\x1b']), "{shown}");
        let few = results("src/modules/billing/view.js", 5);
        assert_eq!(compact(&few, kind("grep -rn value .")), None);
        // Enough characters, but under five percent.
        let padded = format!("{long}{}", "x".repeat(20_000));
        assert_eq!(compact(&padded, kind("grep -rn value .")), None);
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
