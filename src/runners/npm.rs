use super::*;

/// Deepest chain of scripts that call each other.
const MAX_SCRIPTS: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum ScriptKind {
    /// npm 7+: `> pkg@1.0.0 test`, `> jest`; prints nothing after a failure.
    Banner,
    /// npm 6 and pnpm up to 10: the same banner with the package folder after the script name.
    PathBanner,
    /// yarn v1: `yarn run v1.22.22`, `$ jest`.
    Yarn,
    /// pnpm 12, or a yarn v1 script called from a yarn script: `$ jest`.
    Dollar,
}

/// One script level: what the package manager printed before the output of its command.
pub(super) struct Script<'a> {
    kind: ScriptKind,
    pub(super) package: &'a str,
    name: &'a str, // empty for `$` headers, which do not name the script
    command: &'a str,
}

impl Script<'_> {
    /// The line printed before the summary. The package is named once while it stays the same.
    pub(super) fn label(&self, package_above: &str) -> String {
        let command = mask(self.command);
        let text = match (self.kind, self.package) {
            (ScriptKind::Yarn | ScriptKind::Dollar, _) => format!("$ {command}"),
            (_, package) if package == package_above => format!("> {}: {command}", self.name),
            (_, package) => format!("> {package} {}: {command}", self.name),
        };
        clip(&text, LINE_CLIP)
    }
}

fn banner_re() -> &'static Regex {
    static BANNER: OnceLock<Regex> = OnceLock::new();
    BANNER.get_or_init(|| {
        Regex::new(r"^> (?:(\S+@\S+) ([\w:./@-]+)(?: ((?:[A-Za-z]:[\\/]|/).*))?|([\w:][\w:.-]*))$")
            .expect("script banner")
    })
}

/// The script header at `lines[at]` and the index of the line after it. Only the exact layout
/// counts, so a command of several lines (several `> ` lines) is not a header.
fn script_header<'a>(lines: &[&'a str], at: usize) -> Option<(Script<'a>, usize)> {
    static YARN: OnceLock<Regex> = OnceLock::new();
    let get = |i: usize| lines.get(i).copied();
    let first = get(at)?;
    // Compiled only for a line that can match: compiling costs more than reading a short log.
    let yarn =
        || YARN.get_or_init(|| Regex::new(r"^yarn run v1\.\d+\.\d+$").expect("yarn run header"));
    let dollar = |i: usize, kind| {
        let command = get(i)?.strip_prefix("$ ")?;
        (!command.trim().is_empty()).then_some((
            Script {
                kind,
                package: "",
                name: "",
                command,
            },
            i + 1,
        ))
    };
    if first.starts_with("yarn run v1.") && yarn().is_match(first) {
        return dollar(at + 1, ScriptKind::Yarn);
    }
    if first.starts_with("$ ") {
        return dollar(at, ScriptKind::Dollar);
    }
    if !first.is_empty() || !get(at + 3)?.is_empty() {
        return None;
    }
    let found = banner_re().captures(get(at + 1)?)?;
    let command = get(at + 2)?.strip_prefix("> ")?;
    let text = |i: usize| found.get(i).map_or("", |m| m.as_str());
    let script = Script {
        kind: if found.get(3).is_some() {
            ScriptKind::PathBanner
        } else {
            ScriptKind::Banner
        },
        package: text(1),
        name: if text(2).is_empty() { text(4) } else { text(2) },
        command,
    };
    Some((script, at + 4))
}

/// `(manager, script)` when a script's command does nothing but run one other script. A
/// chain, a pipe, or any option before `--` (a workspace or filter option, for instance) is not
/// one, so scripts that run one after another are never taken for nested ones.
fn calls_script(command: &str) -> Option<(&str, &str)> {
    static CALL: OnceLock<Regex> = OnceLock::new();
    let found = CALL
        .get_or_init(|| {
            Regex::new(
                r#"^(npm|pnpm|yarn) (?:run(?:-script)? ([\w@][\w:./@-]*)|(test|start))(?: -- [^;&|<>`$()%^"'\\]*)?$"#,
            )
            .expect("script call")
        })
        .captures(command.trim())?;
    let script = found.get(2).or_else(|| found.get(3))?;
    Some((found.get(1)?.as_str(), script.as_str()))
}

/// Whether `lines` holds lines that only a package manager prints around a script.
pub(super) fn has_wrapper_lines(lines: &[&str]) -> bool {
    static WRAPPER: OnceLock<Regex> = OnceLock::new();
    // Every pattern below needs one of these. Compiling them costs more than reading a short log.
    // A script line has no space after `> `, unlike pytest's source lines (`>       assert`).
    let starts = [
        "yarn run v",
        "npm ",
        "error Command failed with exit code ",
        "info Visit https://yarnpkg.com/",
    ];
    let script = |l: &str| {
        l.strip_prefix("> ")
            .is_some_and(|rest| rest.starts_with(|c: char| !c.is_whitespace()))
    };
    if !lines.iter().any(|l| {
        script(l) || starts.iter().any(|start| l.starts_with(start)) || l.contains("ELIFECYCLE")
    }) {
        return false;
    }
    let wrapper = WRAPPER.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:> \S+@\S+ [\w:./@-]+(?: .*)?$|yarn run v\d|npm (?:ERR!|error)(?: |$)",
            r"|\s*\[?ELIFECYCLE\]?\s|error Command failed with exit code \d",
            r"|info Visit https://yarnpkg\.com/)",
        ))
        .expect("wrapper line")
    });
    lines.iter().any(|l| wrapper.is_match(l))
        || lines
            .windows(2)
            .any(|w| w[1].starts_with("> ") && banner_re().is_match(w[0]))
}

/// Whether a wrapped tool's output holds another script, a package manager's warning or a
/// workspace prefix (`packages/a test$ jest`).
fn has_foreign_lines(lines: &[&str]) -> bool {
    static FOREIGN: OnceLock<Regex> = OnceLock::new();
    let foreign = FOREIGN.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\$ \S|Done in [\d.]+m?s\.?$|npm (?:warn|WARN|notice)(?: |$)|warning ",
            r"|\s*(?:\[WARN\]|WARN)\s|.*ERR_PNPM_|Scope: \d|\S+ [\w:.-]+\$ \S)",
        ))
        .expect("foreign line")
    });
    has_wrapper_lines(lines) || lines.iter().any(|l| foreign.is_match(l))
}

/// The scripts a package manager wrapped around the log, outermost first, and the lines between
/// their headers and their trailers. No script means the log is not wrapped; `None` means the
/// wrapper is doubtful, so no summary may be used. Each script must be called by the one
/// before it, and must end with exactly the trailer its manager prints for this exit code.
pub(super) fn unwrap_scripts<'a>(
    lines: &[&'a str],
    code: i32,
) -> Option<(Vec<Script<'a>>, std::ops::Range<usize>)> {
    let mut scripts: Vec<Script> = Vec::new();
    let mut start = 0;
    while let Some((script, next)) = script_header(lines, start) {
        // A pre or post script belongs to a run of several scripts.
        if scripts.len() == MAX_SCRIPTS
            || script.name.starts_with("pre")
            || script.name.starts_with("post")
        {
            return None;
        }
        if let Some(parent) = scripts.last() {
            let (manager, called) = calls_script(parent.command)?;
            let named = matches!(script.kind, ScriptKind::Banner | ScriptKind::PathBanner);
            let fits = match manager {
                "npm" => named,
                "pnpm" => matches!(script.kind, ScriptKind::PathBanner | ScriptKind::Dollar),
                _ => matches!(script.kind, ScriptKind::Yarn | ScriptKind::Dollar),
            };
            if !fits || (named && script.name != called) {
                return None;
            }
        }
        scripts.push(script);
        start = next;
    }
    let Some(innermost) = scripts.last() else {
        return Some((scripts, 0..lines.len()));
    };
    // The innermost command must be the tool itself; codes from 124 up mean a timeout, a
    // signal or a crash, which a list of failed tests would not explain.
    if calls_script(innermost.command).is_some() || !(0..124).contains(&code) {
        return None;
    }
    let mut end = lines.len();
    let mut parent = None;
    for script in &scripts {
        while end > start && lines[end - 1].trim().is_empty() {
            end -= 1;
        }
        end = script_trailer(&lines[start..end], script, parent, code)? + start;
        parent = Some(script.command);
    }
    let body = &lines[start..end];
    // A tool that printed nothing may not have run, so it stays generic.
    if body.iter().all(|l| l.trim().is_empty()) || has_foreign_lines(body) {
        return None;
    }
    Some((scripts, start..end))
}

/// How many of `lines` are left once the trailer of `script` is taken off the end; `None` when
/// the trailer is missing, unknown or reports another exit code. `parent` is the command of the
/// script that called this one.
pub(super) fn script_trailer(
    lines: &[&str],
    script: &Script,
    parent: Option<&str>,
    code: i32,
) -> Option<usize> {
    static DONE: OnceLock<Regex> = OnceLock::new();
    static PNPM: OnceLock<Regex> = OnceLock::new();
    let end = lines.len();
    let last = lines.last().copied().unwrap_or_default();
    let yarn_failed = || {
        let error = format!("error Command failed with exit code {code}.");
        let info =
            "info Visit https://yarnpkg.com/en/docs/cli/run for documentation about this command.";
        lines.ends_with(&[error.as_str(), info]).then(|| end - 2)
    };
    let pnpm_failed = || {
        let found = PNPM
            .get_or_init(|| {
                Regex::new(concat!(
                    r"^\s*(?:\[ELIFECYCLE\]|ELIFECYCLE)\s+(?:Command failed with exit code (\d+)\.",
                    r"|Test failed\. See above for more details\.)$",
                ))
                .expect("pnpm trailer")
            })
            .captures(last)?;
        match found.get(1) {
            Some(n) => n.as_str().parse() == Ok(code),
            None => script.name.is_empty() || script.name == "test",
        }
        .then(|| end - 1)
    };
    match (script.kind, code) {
        (ScriptKind::Banner, _) => Some(end),
        (ScriptKind::Yarn, 0) => DONE
            .get_or_init(|| Regex::new(r"^Done in \d+(?:\.\d+)?s\.$").expect("yarn done"))
            .is_match(last)
            .then(|| end - 1),
        (_, 0) => Some(end),
        (ScriptKind::Yarn, _) => yarn_failed(),
        (ScriptKind::Dollar, _) => match parent.and_then(calls_script) {
            Some(("yarn", _)) => yarn_failed(),
            _ => pnpm_failed(),
        },
        (ScriptKind::PathBanner, _) => {
            if script.name == "test" && last == "npm ERR! Test failed.  See above for more details."
            {
                return Some(end - 1);
            }
            let id = format!("{} {}", script.package, script.name);
            let npm6 = [
                "npm ERR! code ELIFECYCLE",
                &format!("npm ERR! errno {code}"),
                &format!("npm ERR! {id}: `{}`", script.command),
                &format!("npm ERR! Exit status {code}"),
                "npm ERR!",
                &format!("npm ERR! Failed at the {id} script."),
                "npm ERR! This is probably not a problem with npm. There is likely additional logging output above.",
                "",
                "npm ERR! A complete log of this run can be found in:",
            ];
            let at = end.checked_sub(npm6.len() + 1);
            at.filter(|&at| {
                last.starts_with("npm ERR!     ")
                    && npm6
                        .iter()
                        .zip(&lines[at..])
                        .all(|(w, l)| *w == l.trim_end())
            })
            .or_else(pnpm_failed)
        }
    }
}

/// Most distinct npm warnings listed.
const MAX_WARNINGS: usize = 10;

/// `npm install` and `npm ci` (npm 7 and later). Success: the distinct warnings, the totals line
/// and the vulnerability line. Failure: every npm error line and the path of npm's own log.
/// Install script output, notices other than npm's update notice, a URL path that may hold a
/// token and any unknown line take the generic path.
pub(super) fn npm_install(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static TOTAL: OnceLock<Regex> = OnceLock::new();
    static AUDIT: OnceLock<Regex> = OnceLock::new();
    static ADVICE: OnceLock<Regex> = OnceLock::new();
    static TROUBLE: OnceLock<Regex> = OnceLock::new();
    static QUERY: OnceLock<Regex> = OnceLock::new();
    // Compiling the patterns costs more than reading a short log: a log with neither an npm line
    // nor a totals line stops first.
    let npm = ["npm ", "up to date", "added ", "removed ", "changed "];
    if !lines
        .iter()
        .any(|l| npm.iter().any(|start| l.starts_with(start)))
    {
        return None;
    }
    let total = TOTAL.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:up to date|(?:added|removed|changed) \d+ packages?",
            r"(?:, (?:and )?(?:removed|changed) \d+ packages?)*)",
            r"(?:, (?:and )?audited \d+ packages?)? in \d+(?:\.\d+)?(?:ms|s|m|h)$",
        ))
        .expect("npm totals")
    });
    let audit = AUDIT.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:found 0 vulnerabilities",
            r"|\d+ (?:low|moderate|high|critical) severity vulnerabilit(?:y|ies)",
            r"|\d+ vulnerabilities \(\d+ \w+(?:, \d+ \w+)*\))$",
        ))
        .expect("npm audit")
    });
    // npm's funding note, audit advice and update notice: nothing that went wrong.
    let advice = ADVICE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\d+ packages? (?:is|are) looking for funding|  run `npm fund` for details",
            r"|To address (?:all issues(?: possible)?|issues that do not require attention)",
            r"(?: \(including breaking changes\))?, run:|  npm audit fix(?: --force)?",
            r"|Some issues need review, and may require choosing|a different dependency\.",
            r"|Run `npm audit` for details\.|npm notice",
            r"|npm notice New (?:major|minor|patch) version of npm available! \S+ -> \S+",
            r"|npm notice Changelog: https://github\.com/npm/cli/releases/tag/v[\d.]+",
            r"|npm notice To update run: npm install -g npm@[\d.]+)$",
        ))
        .expect("npm advice")
    });
    let trouble = TROUBLE.get_or_init(|| {
        Regex::new(r"(?i:error|fail|exception|denied|corrupt)|\bE[A-Z]{4,}\b").expect("npm trouble")
    });
    // Registry URLs can carry a token as a query value.
    let query =
        QUERY.get_or_init(|| Regex::new(r#"(\w://[^\s?"'`]+)\?[^\s"'`]*"#).expect("url query"));
    let after = |line: &str, levels: [&str; 2]| -> Option<String> {
        let line = line.strip_prefix("npm ")?;
        let rest = levels.iter().find_map(|level| line.strip_prefix(level))?;
        (rest.is_empty() || rest.starts_with(' '))
            .then(|| query.replace_all(&mask(rest), "${1}?***").into_owned())
    };
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut last: HashSet<String> = HashSet::new(); // warnings the generic output always shows
    let mut totals: Vec<String> = Vec::new();
    let mut audits: Vec<String> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if line.chars().any(|c| c.is_control() && c != '\t') || opens_private_key(line) {
            return None;
        }
        let text = line.trim_end();
        if text.is_empty() || advice.is_match(text) {
            continue;
        }
        if let Some(rest) = after(text, ["error", "ERR!"]) {
            if path_token(&rest) {
                return None;
            }
            if !rest.is_empty() {
                errors.push(rest);
            }
        } else if let Some(rest) = after(text, ["warn", "WARN"]) {
            // A deprecation text comes from the package; others may name the registry.
            if !rest.starts_with(" deprecated ") && path_token(&rest) {
                return None;
            }
            if in_tail(lines, at) {
                last.insert(rest.clone());
            }
            if !rest.is_empty() && seen.insert(rest.clone()) {
                warnings.push(rest);
            }
        } else if total.is_match(text) {
            totals.push(text.to_owned());
        } else if audit.is_match(text) {
            audits.push(text.to_owned());
        } else {
            return None;
        }
    }
    // Deprecations come last, so they are the first to be counted instead of listed.
    warnings.sort_by_key(|w| w.starts_with(" deprecated "));
    let hidden = warnings.split_off(warnings.len().min(MAX_WARNINGS));
    if hidden
        .iter()
        .any(|w| trouble.is_match(w) || hit(w) || last.contains(w))
    {
        return None;
    }
    let mut rows: Vec<String> = warnings
        .iter()
        .map(|w| clip(&format!("npm warn{w}"), LINE_CLIP))
        .collect();
    if !hidden.is_empty() {
        rows.push(format!(
            "… {} in the log",
            crate::search::plural(hidden.len(), "more npm warning")
        ));
    }
    let Some(log) = errors.pop() else {
        if code != 0 || totals.len() != 1 || audits.len() > 1 {
            return None;
        }
        rows.append(&mut totals);
        rows.append(&mut audits);
        let out = rows.join("\n") + "\n";
        return (out.chars().count() <= limit).then_some(out);
    };
    // One failed npm command: its `code` line first, the path of its log last. `command` lines
    // mean a script or git failed, whose own output npm repeats in its error lines.
    if code == 0
        || !totals.is_empty()
        || !audits.is_empty()
        || !errors.first()?.starts_with(" code ")
        || errors.iter().filter(|e| e.starts_with(" code ")).count() != 1
        || !log.starts_with(" A complete log of this run can be found in: ")
        || errors
            .iter()
            .any(|e| e.starts_with(" command ") || e.starts_with(" Lifecycle script "))
    {
        return None;
    }
    rows.push(log.trim().to_owned());
    if rows.iter().map(|r| r.chars().count() + 1).sum::<usize>() * 2 > limit {
        return None;
    }
    let errors = errors
        .iter()
        .enumerate()
        .map(|(n, e)| format!("{}{e}", if n == 0 { "npm error" } else { " " }))
        .collect();
    Some(assemble(errors, &rows, limit, "npm error line"))
}
