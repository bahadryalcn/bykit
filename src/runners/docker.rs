use super::*;

#[derive(Clone, Copy, PartialEq)]
enum DockerState<'a> {
    Open,
    Done,
    Cached,
    Canceled,
    Failed(&'a str),
}

/// One BuildKit step (`#5 …`), collected from all its blocks.
struct DockerStep<'a> {
    id: usize,
    title: &'a str,
    /// A Dockerfile instruction (`[stage 2/4] RUN …`), not BuildKit's own work.
    own: bool,
    output: Vec<&'a str>,
    /// Some of `output` is in the last lines of the log, so the generic output shows it.
    late: bool,
    state: DockerState<'a>,
}

/// `docker build --progress=plain` with BuildKit: blocks of `#N …` lines, grouped by step
/// number because parallel stages mix them. Every line must be known. Step output that is left
/// out must hold nothing that could be a warning or a failure, and nothing from the last lines
/// of the log, which the generic output shows whatever they say; the failing step's output is
/// listed in full, and the generic path decides when it does not fit the budget.
pub(super) fn docker(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static START: OnceLock<Regex> = OnceLock::new();
    static OWN: OnceLock<Regex> = OnceLock::new();
    static TITLE: OnceLock<Regex> = OnceLock::new();
    static STATUS: OnceLock<Regex> = OnceLock::new();
    static DONE: OnceLock<Regex> = OnceLock::new();
    static OUTPUT: OnceLock<Regex> = OnceLock::new();
    let first = lines.iter().position(|l| !l.trim().is_empty())?;
    // Compiling the patterns costs more than reading a short log: another first line stops
    // first.
    if !lines[first].starts_with("#0 building with \"") {
        return None;
    }
    let start = START.get_or_init(|| {
        Regex::new(r#"^#0 building with "[^"]+" instance using [\w-]+ driver$"#)
            .expect("docker start")
    });
    let own_re = OWN.get_or_init(|| {
        Regex::new(r"^\[(?:[^\s\]]+ ){0,2}\d+/\d+\] [A-Z]+ ").expect("docker instruction")
    });
    let title_re = TITLE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\[internal\] load (?:build definition from|metadata for) \S+",
            r"|\[internal\] load (?:\.dockerignore|build context)",
            r"|\[auth\] \S+ token for \S+",
            r"|resolve image config for docker-image://\S+|docker-image://\S+",
            r"|exporting to (?:image|docker image format|oci image format)|importing to docker)$",
        ))
        .expect("docker title")
    });
    // Group 1 names the result of the build.
    let status = STATUS.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:transferring (?:dockerfile|context): [\d.]+[kMG]?B|resolve \S+",
            r"|sha256:[0-9a-f]{64} [\d.]+[kMG]?B / [\d.]+[kMG]?B",
            r"|extracting sha256:[0-9a-f]{64}|exporting layers|sending tarball|unpacking to \S+",
            r"|exporting (?:attestation )?manifest sha256:[0-9a-f]{64}",
            r"|(naming to \S+|(?:writing image|exporting manifest list|exporting config) sha256:[0-9a-f]{64}))",
            r"(?: \d+\.\d+s)?(?: done)?$",
        ))
        .expect("docker status")
    });
    let done = DONE.get_or_init(|| Regex::new(r"^DONE \d+\.\d+s$").expect("docker done"));
    let output = OUTPUT.get_or_init(|| Regex::new(r"^\d+\.\d+(?: .*)?$").expect("docker output"));
    if !start.is_match(lines[first])
        || lines
            .iter()
            .any(|l| l.chars().any(|c| c.is_control() && c != '\t'))
    {
        return None;
    }
    let mut steps: Vec<DockerStep> = Vec::new();
    let mut known: HashMap<usize, usize> = HashMap::new(); // step number to index in `steps`
    let mut warned: Vec<&str> = Vec::new(); // `#N WARN: …`
    let mut results: Vec<&str> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new(); // what `results` holds
    let mut current: Option<usize> = None; // index into `steps` while inside a block
    let mut index = first + 1;
    while let Some(&line) = lines.get(index) {
        if line.trim().is_empty() {
            current = None;
            index += 1;
            continue;
        }
        let Some((id, rest)) = line
            .strip_prefix('#')
            .and_then(|l| l.split_once(' '))
            .and_then(|(id, rest)| Some((id.parse::<usize>().ok()?, rest.trim_end())))
        else {
            break; // the footer
        };
        index += 1;
        let Some(at) = current else {
            // The first line of a block names the step. A step that was paused, or that gets
            // more status lines after `DONE`, is named again.
            let at = *known.entry(id).or_insert(steps.len());
            if at == steps.len() {
                let own = own_re.is_match(rest);
                if id == 0 || !(own || title_re.is_match(rest)) {
                    return None;
                }
                steps.push(DockerStep {
                    id,
                    title: rest,
                    own,
                    output: Vec::new(),
                    late: false,
                    state: DockerState::Open,
                });
            } else if steps[at].title != rest
                || matches!(
                    steps[at].state,
                    DockerState::Canceled | DockerState::Failed(_)
                )
            {
                return None;
            }
            steps[at].state = DockerState::Open;
            current = Some(at);
            continue;
        };
        let step = &mut steps[at];
        if step.id != id || step.state != DockerState::Open {
            return None;
        }
        if rest == "..." {
            // Paused: only a blank line may follow.
            if lines.get(index).is_some_and(|l| !l.trim().is_empty()) {
                return None;
            }
        } else if done.is_match(rest) {
            step.state = DockerState::Done;
        } else if rest == "CACHED" {
            step.state = DockerState::Cached;
        } else if rest == "CANCELED" {
            step.state = DockerState::Canceled;
        } else if let Some(message) = rest.strip_prefix("ERROR: ") {
            step.state = DockerState::Failed(message);
        } else if let Some(message) = rest.strip_prefix("WARN: ") {
            warned.push(message);
        } else if step.own && output.is_match(rest) {
            step.output.push(rest);
            // `index` is already the next line.
            step.late |= rest.contains(' ') && in_tail(lines, index - 1);
        } else {
            let found = status.captures(rest)?;
            if let Some(result) = found.get(1).map(|m| m.as_str()) {
                if step.own {
                    return None;
                }
                if seen.insert(result) {
                    results.push(result);
                }
            }
        }
    }
    // A bake or compose build names its definition step differently.
    let definitions = steps
        .iter()
        .filter(|s| s.title.starts_with("[internal] load build definition"));
    if definitions.count() != 1 || steps.iter().any(|s| s.state == DockerState::Open) {
        return None;
    }
    let footer = docker_footer(&lines[index..])?;
    // A `WARN:` line must be repeated in the list of warnings, which is printed in full.
    let listed: HashSet<&str> = footer
        .warnings
        .iter()
        .filter_map(|l| l.strip_prefix(" - "))
        .collect();
    if !warned.iter().all(|w| listed.contains(w)) {
        return None;
    }
    let total = steps.iter().filter(|s| s.own).count();
    let plural = if total == 1 { "step" } else { "steps" };
    let count = |state| steps.iter().filter(|s| s.own && s.state == state).count();
    let canceled = steps
        .iter()
        .filter(|s| s.state == DockerState::Canceled)
        .count();
    let troubled = |id: Option<usize>| {
        steps
            .iter()
            .filter(|s| Some(s.id) != id)
            .any(|s| s.late || s.output.iter().any(|l| output_trouble(l) || hit(l)))
    };
    let failed: Vec<(&DockerStep, &str)> = steps
        .iter()
        .filter_map(|s| match s.state {
            DockerState::Failed(message) => Some((s, message)),
            _ => None,
        })
        .collect();
    let mut out = String::new();
    match failed.as_slice() {
        [] => {
            let digest = [
                "writing image ",
                "exporting manifest list ",
                "exporting config ",
            ]
            .iter()
            .find_map(|kind| results.iter().find(|r| r.starts_with(kind)))?;
            if code != 0 || total == 0 || canceled > 0 || footer.recap.is_some() || troubled(None) {
                return None;
            }
            out.push_str(&format!(
                "docker build: {total} {plural}, {} cached\n",
                count(DockerState::Cached)
            ));
            for line in results.iter().filter(|r| r.starts_with("naming to ")) {
                out.push_str(&format!("{line}\n"));
            }
            // The short image id docker itself shows; the log has the full digest.
            let (kind, id) = digest.split_once("sha256:")?;
            out.push_str(&format!("{kind}sha256:{}\n", id.get(..12)?));
        }
        [(step, message)] => {
            let recap = footer.recap.as_ref()?;
            // BuildKit repeats at most the last ten output lines, so they must end this step's
            // output. When steps were cancelled, only an ordinary exit code makes the cause
            // clear. BuildKit drops output past its log limit and says so.
            if code == 0
                || !step.own
                || recap.title != step.title
                || !step.output.ends_with(&recap.output)
                || !recap.error.ends_with(message)
                || (canceled > 0 && !plain_exit(message))
                || troubled(Some(step.id))
                || step.output.iter().any(|l| l.contains("output clipped"))
            {
                return None;
            }
            out.push_str(&format!("#{} {}\n", step.id, mask(step.title)));
            for text in mask_output(&step.output)? {
                out.push_str(&format!("  {text}\n"));
            }
            out.push_str(&format!("{}\n{}\n", recap.at, mask(recap.error)));
            out.push_str(&format!("docker build: 1 of {total} {plural} failed"));
            if canceled > 0 {
                out.push_str(&format!(", {canceled} cancelled"));
            }
            out.push('\n');
        }
        _ => return None,
    }
    for line in &footer.warnings {
        out.push_str(&format!("{}\n", mask_tokens(line)));
    }
    // All or nothing: measured as JSON, so `--json` cannot cut the end off either.
    let cost = serde_json::to_string(&out).ok()?.chars().count() + 40;
    (cost <= limit).then_some(out)
}

/// `… did not complete successfully: exit code: N` with an ordinary code, not a signal or an
/// out-of-memory kill.
fn plain_exit(message: &str) -> bool {
    message
        .rsplit_once(" did not complete successfully: exit code: ")
        .and_then(|(_, code)| code.parse::<u32>().ok())
        .is_some_and(|code| (1..124).contains(&code))
}

/// Output (of a docker step or a test) that may be a warning or a failure; broader than `hit`
/// but for a few shapes, so callers check both.
pub(super) fn output_trouble(line: &str) -> bool {
    static TROUBLE: OnceLock<Regex> = OnceLock::new();
    TROUBLE
        .get_or_init(|| {
            Regex::new(concat!(
                r"(?i)warn|err|fail|fatal|panic|exception|traceback|deprecat|caution|notice",
                r"|denied|refused|tim(?:ed|e)[ -]?out|deadline|unable|cannot|can't|could ?n[o']t",
                r"|not (?:found|ok)|no such|missing|invalid|unsupported|unsafe|vulnerab|abort",
                r"|kill|crash|seg(?:mentation )?fault|core dump|skip|conflict|mismatch|corrupt|leak|baseline",
                r"|regression|increases|exit(?:ed|code| code| status)|clipped",
                r#"|"(?:success|ok)":\s*false|[✖✗×✕✘❌⚠]"#,
            ))
            .expect("output trouble")
        })
        .is_match(line)
}

/// The failure report: the step, its last output lines, the Dockerfile location, the error.
struct DockerRecap<'a> {
    title: &'a str,
    output: Vec<&'a str>,
    at: &'a str,
    error: &'a str,
}

/// What BuildKit and the docker CLI print after the last step.
struct DockerFooter<'a> {
    /// The `N warnings found` line and one line per warning; empty without warnings.
    warnings: Vec<&'a str>,
    recap: Option<DockerRecap<'a>>,
}

/// Parses the lines after the last step; `None` for any unknown line.
fn docker_footer<'a>(lines: &[&'a str]) -> Option<DockerFooter<'a>> {
    const RULE: &str = "--------------------";
    static WARNINGS: OnceLock<Regex> = OnceLock::new();
    static AT: OnceLock<Regex> = OnceLock::new();
    static SOURCE: OnceLock<Regex> = OnceLock::new();
    let warnings_re = WARNINGS.get_or_init(|| {
        Regex::new(r"^ ?(\d+) warnings? found(?: \(use (?:docker )?--debug to expand\))?:$")
            .expect("docker warnings")
    });
    let at_re = AT.get_or_init(|| Regex::new(r"^\S.*:\d+$").expect("docker location"));
    let source =
        SOURCE.get_or_init(|| Regex::new(r"^ *\d+ \|(?: .*)?$").expect("docker source line"));
    let mut footer = DockerFooter {
        warnings: Vec::new(),
        recap: None,
    };
    let mut rest = lines;
    while let [line, after @ ..] = rest {
        rest = after;
        if line.trim().is_empty() || line.starts_with("View build details: docker-desktop://") {
            continue;
        }
        if let Some(found) = warnings_re.captures(line) {
            let n: usize = found[1].parse().ok()?;
            let list = rest.get(..n)?;
            if n == 0 || !footer.warnings.is_empty() || list.iter().any(|l| !l.starts_with(" - ")) {
                return None;
            }
            footer.warnings.push(line.trim());
            footer.warnings.extend(list);
            rest = &rest[n..];
            continue;
        }
        if *line != "------" || footer.recap.is_some() {
            return None;
        }
        let title = rest.first()?.strip_prefix(" > ")?.strip_suffix(':')?;
        rest = &rest[1..];
        let n = rest.iter().position(|l| *l == "------")?;
        let output = rest[..n].iter().map(|l| l.trim_end()).collect();
        rest = &rest[n + 1..];
        let at = rest.first().copied().filter(|l| at_re.is_match(l))?;
        if *rest.get(1)? != RULE {
            return None;
        }
        rest = &rest[2..];
        let n = rest.iter().position(|l| *l == RULE)?;
        if n == 0 || rest[..n].iter().any(|l| !source.is_match(l)) {
            return None;
        }
        let error = rest.get(n + 1).copied().filter(|l| {
            l.starts_with("ERROR: failed to solve: ")
                || l.starts_with("ERROR: failed to build: failed to solve: ")
        })?;
        rest = &rest[n + 2..];
        footer.recap = Some(DockerRecap {
            title,
            output,
            at,
            error,
        });
    }
    Some(footer)
}
