use crate::{capture, config, input, names, output, Cli, Command, Error, Result};
use clap::CommandFactory;
use serde::{Deserialize, Serialize};
use std::{
    cell::OnceCell,
    collections::{BTreeSet, HashSet},
    env, fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Default, Deserialize)]
#[serde(default)]
struct ProjectPolicy {
    read_only: bool,
    protected_paths: Vec<PathBuf>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ProjectConfig {
    policy: ProjectPolicy,
}

#[derive(Serialize)]
struct ConfigStatus {
    path: PathBuf,
    status: &'static str,
}

/// What the `.bykit.toml` files from the working directory up to the repository root say.
struct Policy {
    root: PathBuf,
    configs: Vec<ConfigStatus>,
    read_only: bool,
    protected_paths: Vec<PathBuf>,
}

impl Policy {
    fn load(cwd: &Path) -> Self {
        let mut policy = Self {
            root: cwd.to_owned(),
            configs: Vec::new(),
            read_only: false,
            protected_paths: Vec::new(),
        };
        for dir in cwd.ancestors() {
            let path = dir.join(".bykit.toml");
            let status = match fs::read_to_string(&path) {
                Ok(text) => match toml::from_str::<ProjectConfig>(&text) {
                    Ok(config) => {
                        policy.read_only |= config.policy.read_only;
                        policy.protected_paths.extend(
                            config
                                .policy
                                .protected_paths
                                .iter()
                                .map(|path| dir.join(path)),
                        );
                        "loaded"
                    }
                    Err(_) => "invalid",
                },
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    if dir.join(".git").exists() {
                        policy.root = dir.to_owned();
                        break;
                    }
                    continue;
                }
                Err(_) => "unreadable",
            };
            if policy.configs.is_empty() {
                policy.root = dir.to_owned();
            }
            policy.configs.push(ConfigStatus { path, status });
            if dir.join(".git").exists() {
                policy.root = dir.to_owned();
                break;
            }
        }
        policy
    }
}

pub struct Invocation {
    start: Instant,
    cwd: PathBuf,
    /// Read when first needed: a read-only call without an event log never needs it, and the
    /// walk up to the repository root costs file system calls on every invocation.
    policy: OnceCell<Policy>,
    /// `BYKIT_READ_ONLY`; a `.bykit.toml` can also set it.
    read_only: bool,
    allow_protected: bool,
    session: Option<String>,
    events: Option<PathBuf>,
    command: String,
    mutating: bool,
    paths: BTreeSet<PathBuf>,
    /// `cwd` with links and Windows short names resolved, for paths a command resolved.
    resolved_cwd: OnceCell<Option<PathBuf>>,
}

impl Invocation {
    pub fn new(start: Instant) -> Self {
        let invocation = Self {
            start,
            cwd: env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            policy: OnceCell::new(),
            read_only: env::var("BYKIT_READ_ONLY").is_ok_and(|value| {
                matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes" | "on"
                )
            }),
            allow_protected: env::var("BYKIT_ALLOW_PROTECTED").as_deref() == Ok("1"),
            session: env::var_os("BYKIT_SESSION").map(|value| value.to_string_lossy().into_owned()),
            events: env::var_os("BYKIT_EVENTS")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from),
            command: "cli".into(),
            mutating: false,
            paths: BTreeSet::new(),
            resolved_cwd: OnceCell::new(),
        };
        // The event log is checked against the policy as it was when the call started, before
        // the command (`run` for one) could change a `.bykit.toml`.
        if invocation.events.is_some() {
            invocation.policy();
        }
        invocation
    }

    fn policy(&self) -> &Policy {
        self.policy.get_or_init(|| Policy::load(&self.cwd))
    }

    fn read_only(&self) -> bool {
        self.read_only || self.policy().read_only
    }

    pub fn identify(&mut self, name: &str, mutating: bool) {
        self.command = name.into();
        self.mutating = mutating;
    }

    pub fn check_read_only(&self) -> Result<()> {
        if self.mutating && self.read_only() {
            return Err(denied("read-only mode is active"));
        }
        if self.mutating {
            self.check_config()?;
        }
        Ok(())
    }

    fn check_config(&self) -> Result<()> {
        if let Some(config) = self
            .policy()
            .configs
            .iter()
            .find(|config| config.status != "loaded")
        {
            return Err(denied(format!(
                "governance config {}: {}",
                config.path.display(),
                config.status
            )));
        }
        Ok(())
    }

    pub fn observe(&mut self, path: &Path) {
        if self.events.is_some() {
            let path = presented_path(path);
            let relative = path.strip_prefix(&self.cwd).ok().or_else(|| {
                let resolved = self.resolved_cwd.get_or_init(|| {
                    fs::canonicalize(&self.cwd)
                        .ok()
                        .map(|cwd| presented_path(&cwd))
                });
                path.strip_prefix(resolved.as_ref()?).ok()
            });
            self.paths.insert(relative.unwrap_or(&path).to_owned());
        }
    }

    pub fn observe_command(&mut self, command: &Command) {
        if self.events.is_none() {
            return;
        }
        let paths: Vec<&Path> = match command {
            Command::Read(args) => args.paths.iter().map(PathBuf::as_path).collect(),
            Command::Json(args) => std::iter::once(args.file.as_path())
                .chain(args.missing_in.as_deref())
                .chain(args.unused_in.iter().map(PathBuf::as_path))
                .collect(),
            Command::Env { file, compare } => std::iter::once(file.as_path())
                .chain(compare.as_deref())
                .collect(),
            Command::History(args) => args.path.iter().map(PathBuf::as_path).collect(),
            Command::Diff(args) => args
                .paths
                .iter()
                .map(PathBuf::as_path)
                .chain(args.file.as_deref())
                .collect(),
            Command::Find(args) => args
                .paths
                .iter()
                .chain(&args.path_flag)
                .map(PathBuf::as_path)
                .collect(),
            Command::Replace { paths, .. }
            | Command::Symbol { paths, .. }
            | Command::Refs { paths, .. }
            | Command::Log { paths, .. } => paths.iter().map(PathBuf::as_path).collect(),
            Command::Mv { src, dst, .. } => vec![src, dst],
            Command::Deps { file, root } => vec![file, root],
            Command::Map { dir, .. } | Command::Serve { dir, .. } => vec![dir],
            Command::Sql { database, .. } => vec![database],
            Command::Batch { file } | Command::Ask { file, .. } => {
                file.iter().map(PathBuf::as_path).collect()
            }
            Command::Mcp { cwd, .. } => cwd.iter().map(PathBuf::as_path).collect(),
            Command::Page(args) => args
                .evidence
                .iter()
                .chain(&args.annotate)
                .map(PathBuf::as_path)
                .collect(),
            Command::Shot(args) => args
                .image
                .as_deref()
                .filter(|p| !capture::is_url(&p.to_string_lossy()))
                .into_iter()
                .chain(args.compare.as_deref())
                .chain(args.out.as_deref())
                .collect(),
            _ => Vec::new(),
        };
        for path in paths {
            self.observe(path);
        }
    }

    pub fn check_paths<'a>(&mut self, paths: impl IntoIterator<Item = &'a Path>) -> Result<()> {
        self.check(paths, false)
    }

    /// `check_paths` for absolute paths that lead through no link, such as canonical ones.
    /// Each is its only form, so none is resolved again: for 800 files that took 60 ms on
    /// Windows.
    pub fn check_resolved_paths<'a>(
        &mut self,
        paths: impl IntoIterator<Item = &'a Path>,
    ) -> Result<()> {
        self.check(paths, true)
    }

    fn check<'a>(
        &mut self,
        paths: impl IntoIterator<Item = &'a Path>,
        resolved: bool,
    ) -> Result<()> {
        self.check_config()?;
        let mut blocked = None;
        for path in paths {
            self.observe(path);
            if blocked.is_none() && self.is_protected_as(path, resolved) {
                blocked = Some(path);
            }
        }
        match blocked {
            Some(path) => Err(denied(format!("protected path: {}", path.display()))),
            None => Ok(()),
        }
    }

    fn is_protected(&self, path: &Path) -> bool {
        self.is_protected_as(path, false)
    }

    fn is_protected_as(&self, path: &Path, resolved: bool) -> bool {
        let protected_paths = &self.policy().protected_paths;
        if self.allow_protected && protected_paths.is_empty() {
            return false;
        }
        let absolute = self.cwd.join(path);
        if !self.allow_protected && default_protected(&absolute) {
            return true;
        }
        let paths = if resolved {
            HashSet::from([absolute])
        } else {
            path_forms(&absolute)
        };
        if !self.allow_protected && paths.iter().any(|path| default_protected(path)) {
            return true;
        }
        protected_paths.iter().any(|protected| {
            path_forms(protected).iter().any(|protected| {
                let protected = path_key(protected);
                paths
                    .iter()
                    .any(|path| path_key(path).starts_with(&protected))
            })
        })
    }

    pub fn check_move(&mut self, source: &Path, destination: &Path, moving: bool) -> Result<()> {
        if !moving {
            return Ok(());
        }
        self.check_paths([source, destination])?;
        if self.allow_protected && self.policy().protected_paths.is_empty() {
            return Ok(());
        }
        if !fs::symlink_metadata(source).is_ok_and(|metadata| metadata.is_dir()) {
            return Ok(());
        }
        // `mv` refuses a file system root before it touches anything; walking one first would
        // only fail on the first folder it may not read.
        if fs::canonicalize(source).is_ok_and(|full| full.file_name().is_none()) {
            return Ok(());
        }
        let mut directories = vec![source.to_owned()];
        while let Some(directory) = directories.pop() {
            for entry in fs::read_dir(directory)? {
                let entry = entry?;
                let path = entry.path();
                let target = destination.join(path.strip_prefix(source).expect("move descendant"));
                for path in [&path, &target] {
                    if self.is_protected(path) {
                        self.observe(path);
                        return Err(denied(format!("protected path: {}", path.display())));
                    }
                }
                if entry.file_type()?.is_dir() {
                    directories.push(path);
                }
            }
        }
        Ok(())
    }

    pub fn finish(self, code: i32) -> std::process::ExitCode {
        if let Some(path) = &self.events {
            if !self.is_protected(path) {
                let _ = self.append_event(path, code);
            }
        }
        std::process::ExitCode::from(code as u8)
    }

    fn append_event(&self, path: &Path, code: i32) -> io::Result<()> {
        #[derive(Serialize)]
        struct Event<'a> {
            ts: u64,
            #[serde(skip_serializing_if = "Option::is_none")]
            session: Option<&'a str>,
            command: &'a str,
            mutating: bool,
            paths: Vec<String>,
            exit_code: i32,
            duration_ms: u64,
        }
        let event = Event {
            ts: millis(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default(),
            ),
            session: self.session.as_deref(),
            command: &self.command,
            mutating: self.mutating,
            paths: self
                .paths
                .iter()
                .map(|path| {
                    path.to_string_lossy()
                        .replace(std::path::MAIN_SEPARATOR, "/")
                })
                .collect(),
            exit_code: code,
            duration_ms: millis(self.start.elapsed()),
        };
        let mut line = serde_json::to_vec(&event)?;
        line.push(b'\n');
        // Keep each record in a single append so parallel invocations can share a log.
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?
            .write_all(&line)
    }

    pub fn doctor(&self, json: bool) {
        let policy = self.policy();
        let git = crate::process::output(&["git".into(), "--version".into()], 3).is_ok();
        let browser = capture::find_browser();
        let binary = env::current_exe().ok();
        let version = env!("CARGO_PKG_VERSION");
        let path_binaries = detect_path_binaries(binary.as_deref(), version);
        let agents = config::bykit_block_status(&policy.root.join("AGENTS.md"));
        let claude = config::bykit_block_status(&policy.root.join("CLAUDE.md"));
        let skills = [
            ".claude/skills/bykit/SKILL.md",
            ".agents/skills/bykit/SKILL.md",
        ];
        let installed = |path| policy.root.join(path).is_file();
        let hooks = crate::hook::status(&policy.root);
        let mcp = crate::setup::mcp_status(&policy.root);
        let no_cache = crate::cache::is_disabled();
        let config_status = if policy.configs.is_empty() {
            "missing"
        } else if policy.configs.iter().all(|file| file.status == "loaded") {
            "loaded"
        } else {
            "error"
        };
        let report = if json {
            let mut body = serde_json::json!({
                "version": version,
                "binary": binary,
                "binaries": path_binaries,
                "policy": {
                    "read_only": self.read_only(),
                    "session": self.session,
                    "events": self.events,
                    "allow_protected": self.allow_protected,
                    "protected_paths": policy.protected_paths,
                },
                "git": { "available": git },
                "browser": {
                    "available": browser.is_ok(),
                    "path": browser.as_ref().ok(),
                    "error": browser.as_ref().err().map(|error| &error.message),
                },
                "config": { "status": config_status, "files": policy.configs },
                "skills": { (skills[0]): installed(skills[0]), (skills[1]): installed(skills[1]) },
                "instructions": {
                    "AGENTS.md": { "present": agents.0, "current": agents.1 },
                    "CLAUDE.md": { "present": claude.0, "current": claude.1 },
                },
                "hooks": hooks
                    .iter()
                    .map(|check| {
                        (check.agent.to_owned(), serde_json::json!({ "path": check.path, "installed": check.present, "health": check.health }))
                    })
                    .collect::<serde_json::Map<_, _>>(),
                "mcp": mcp
                    .iter()
                    .map(|check| {
                        (check.agent.to_owned(), serde_json::json!({ "path": check.path, "configured": check.present, "health": check.health }))
                    })
                    .collect::<serde_json::Map<_, _>>(),
            });
            if no_cache {
                body["no_cache"] = serde_json::json!(true);
            }
            body.to_string()
        } else {
            let installed_skills: Vec<_> =
                skills.into_iter().filter(|path| installed(*path)).collect();
            let mcp_line = if no_cache {
                format!("{} (BYKIT_NO_CACHE)", hook_label(&mcp))
            } else {
                hook_label(&mcp)
            };
            let binaries_warn = binaries_warning(&path_binaries, binary.as_deref(), version);
            let mut text = format!(
                "bykit {version} ({})\nread_only={} session={} events={} allow_protected={} protected_paths={}\ngit: {}\nbrowser: {}\n.bykit.toml: {config_status}\nskills: {}\nAGENTS.md: {}\nCLAUDE.md: {}
hooks: {}
mcp: {}",
                show(binary.as_deref()),
                self.read_only(),
                self.session.as_deref().unwrap_or("unset"),
                show(self.events.as_deref()),
                self.allow_protected,
                policy.protected_paths.len(),
                if git { "available" } else { "unavailable" },
                match browser {
                    Ok(path) => path.display().to_string(),
                    Err(error) => error.message,
                },
                if installed_skills.is_empty() { "missing".into() } else { installed_skills.join(", ") },
                block_label(agents),
                block_label(claude),
                hook_label(&hooks),
                mcp_line,
            );
            for (kind, checks) in [("hook", hooks), ("mcp", mcp)] {
                for check in checks.iter().filter(|c| c.health != "missing") {
                    text.push_str(&format!(
                        "\nproject {} {kind}: {} ({})",
                        check.agent, check.health, check.path
                    ));
                }
            }
            if let Some(warn) = binaries_warn {
                text.push('\n');
                text.push_str(&warn);
            }
            text
        };
        output::print(&report, 0);
    }
}

fn hook_label(hooks: &[crate::setup::AgentStatus]) -> String {
    let installed: Vec<_> = hooks
        .iter()
        .filter_map(|check| match check.present {
            Some(true) => Some(check.agent.to_owned()),
            None => Some(format!("{} (unreadable)", check.agent)),
            Some(false) => None,
        })
        .collect();
    if installed.is_empty() {
        "none".into()
    } else {
        installed.join(", ")
    }
}

fn block_label((present, current): (bool, bool)) -> &'static str {
    if current {
        "current"
    } else if present {
        "outdated"
    } else {
        "missing"
    }
}

fn show(path: Option<&Path>) -> String {
    path.map_or_else(|| "unset".into(), |path| path.display().to_string())
}

#[derive(Serialize)]
struct PathBinary {
    path: String,
    version: Option<String>,
    active_on_path: bool,
    current: bool,
}

fn detect_path_binaries(current: Option<&Path>, current_version: &str) -> Vec<PathBinary> {
    let Some(path_var) = env::var_os("PATH") else {
        return Vec::new();
    };
    let current_canon = current.and_then(|p| fs::canonicalize(p).ok());
    let exe_name = if cfg!(windows) { "bykit.exe" } else { "bykit" };
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut found: Vec<PathBinary> = Vec::new();
    let mut active_assigned = false;

    for dir in env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(exe_name);
        if !candidate.is_file() {
            continue;
        }
        let canon = fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
        if seen.iter().any(|p| p == &canon) {
            continue;
        }
        seen.push(canon.clone());
        let is_current = current_canon.as_ref().is_some_and(|c| c == &canon)
            || current.is_some_and(|c| c == candidate);
        let version = if is_current {
            Some(current_version.to_owned())
        } else {
            probe_bykit_version(&candidate)
        };
        let active_on_path = !active_assigned;
        active_assigned = true;
        found.push(PathBinary {
            path: candidate.display().to_string(),
            version,
            active_on_path,
            current: is_current,
        });
    }
    found
}

fn probe_bykit_version(binary: &Path) -> Option<String> {
    let out = std::process::Command::new(binary)
        .arg("--version")
        .env_remove("BYKIT_EVENTS")
        .env("BYKIT_STATS", "0")
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let line = raw.lines().next()?.trim();
    let token = line.strip_prefix("bykit ")?.split_whitespace().next()?;
    if token.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        Some(token.to_owned())
    } else {
        None
    }
}

fn binaries_warning(
    binaries: &[PathBinary],
    current: Option<&Path>,
    current_version: &str,
) -> Option<String> {
    let active = binaries.iter().find(|b| b.active_on_path)?;
    if !active.current {
        let active_ver = active.version.as_deref().unwrap_or("unknown");
        let cur_path = show(current);
        return Some(format!(
            "binaries: WARN PATH resolves bykit {active_ver} ({}), while running {current_version} ({cur_path}) — update or remove the older copy",
            active.path
        ));
    }
    if binaries.len() > 1 {
        let others: Vec<String> = binaries
            .iter()
            .filter(|b| !b.active_on_path)
            .map(|b| format!("{} ({})", b.version.as_deref().unwrap_or("unknown"), b.path))
            .collect();
        return Some(format!(
            "binaries: WARN shadowed installs on PATH: {} (active: {current_version} at {})",
            others.join(", "),
            active.path
        ));
    }
    None
}

fn millis(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn denied(message: impl Into<String>) -> Error {
    Error {
        reason: Some("policy"),
        ..input(message)
    }
}

fn default_protected(path: &Path) -> bool {
    path.components().any(|part| matches!(part, Component::Normal(name) if component_name(&name.to_string_lossy()) == ".git"))
        || path.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            let name = component_name(&name);
            name == ".env" || name.starts_with(".env.")
        })
}

/// Whether the usual file systems of this platform take names that differ only in letter case
/// for one file. A macOS volume can keep them apart; names are then protected in every case.
const FOLDS_NAMES: bool = cfg!(any(windows, target_os = "macos"));

/// `name` as the platform compares it, so that every spelling of a protected name is found
/// before the file exists.
fn component_name(name: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(windows) {
        name.split(':')
            .next()
            .unwrap_or(name)
            .trim_end_matches([' ', '.'])
            .to_lowercase()
            .into()
    } else if cfg!(target_os = "macos") {
        names::mac_key(name)
    } else {
        name.into()
    }
}

fn path_forms(path: &Path) -> HashSet<PathBuf> {
    let mut lexical = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                lexical.pop();
            }
            _ => lexical.push(part),
        }
    }
    let mut forms = HashSet::from([lexical]);
    // Resolve links in existing ancestors even when the target will be created.
    for ancestor in path.ancestors() {
        if let Ok(resolved) = fs::canonicalize(ancestor) {
            if let Ok(tail) = path.strip_prefix(ancestor) {
                forms.insert(resolved.join(tail));
            }
            break;
        }
    }
    forms
}

fn presented_path(path: &Path) -> PathBuf {
    if cfg!(windows) {
        let name = path.to_string_lossy();
        if let Some(unc) = name.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc}"));
        }
        if let Some(disk) = name.strip_prefix(r"\\?\") {
            return PathBuf::from(disk);
        }
    }
    path.to_owned()
}

fn path_key(path: &Path) -> PathBuf {
    let path = presented_path(path);
    if FOLDS_NAMES {
        return path
            .components()
            .map(|part| match part {
                Component::Normal(name) => component_name(&name.to_string_lossy()).into_owned(),
                _ if cfg!(windows) => part.as_os_str().to_string_lossy().to_lowercase(),
                _ => part.as_os_str().to_string_lossy().into_owned(),
            })
            .collect();
    }
    path
}

pub fn mutating(command: &Command) -> bool {
    match command {
        Command::Edit { .. }
        | Command::Mv { .. }
        | Command::Init { .. }
        | Command::Replace { apply: true, .. }
        | Command::Port { kill: true, .. } => true,
        Command::Run(args) => args.mutating(),
        Command::Json(args) => {
            !args.set.is_empty() || !args.delete.is_empty() || args.set_each.is_some()
        }
        Command::Hook { action } => action.mutating(),
        Command::Update(args) => !args.check,
        Command::Setup(args) => !args.dry_run && !args.print && !args.print_instructions,
        Command::Page(args) => args.evidence.is_some() || args.annotate.is_some(),
        Command::Shot(args) => {
            args.out.is_some()
                && (args.compare.is_some()
                    || args.crop.is_some()
                    || args.session.is_some()
                    || args
                        .image
                        .as_ref()
                        .is_some_and(|image| capture::is_url(&image.to_string_lossy())))
        }
        _ => false,
    }
}

pub fn capabilities() {
    let cli = Cli::command();
    let commands: Vec<_> = cli
        .get_subcommands()
        .filter(|command| !command.is_hide_set())
        .map(|command| command.get_name())
        .collect();
    output::print(&serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "commands": commands,
        "governance": { "session": true, "events": true, "read_only": true, "protected_paths": true },
        "protocols": { "mcp_stdio": true },
    }).to_string(), 0);
}
