//! Project agent diagnostics. Configuration is data, never a command to execute.
use super::{data_toml, data_yaml, McpFormat, McpTarget, PROJECT_MCP_AGENTS};
use serde_json::Value;
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
    time::{Duration, Instant},
};

pub(crate) struct AgentStatus {
    pub agent: &'static str,
    pub path: &'static str,
    pub present: Option<bool>,
    pub health: &'static str,
}

pub(crate) fn mcp_status(root: &Path) -> Vec<AgentStatus> {
    let probe = OnceLock::new();
    PROJECT_MCP_AGENTS
        .into_iter()
        .map(|agent| {
            let target = agent.mcp_target().expect("project MCP agent has target");
            let (present, health) = match entry(root, target) {
                None => (None, "invalid_config"),
                Some(Value::Null) => (Some(false), "missing"),
                Some(value) => (
                    Some(value.is_object()),
                    check(root, target.format, &value, &probe),
                ),
            };
            AgentStatus {
                agent: agent.name(),
                path: target.path,
                present,
                health,
            }
        })
        .collect()
}

fn entry(root: &Path, target: McpTarget) -> Option<Value> {
    let path = root.join(target.path);
    if !path.try_exists().ok()? {
        return Some(Value::Null);
    }
    if !path.is_file() {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    let (mut doc, key): (Value, _) = match target.format {
        McpFormat::StandardJson => (serde_json::from_str(&text).ok()?, "mcpServers"),
        McpFormat::OpencodeJson => (serde_json::from_str(&text).ok()?, "mcp"),
        McpFormat::TomlMcpServers => {
            data_toml::check_depth(&text).ok()?;
            (toml::from_str(&text).ok()?, "mcp_servers")
        }
        McpFormat::YamlMcpServers => {
            if data_yaml::several_documents(&text) {
                return None;
            }
            (serde_yaml::from_str(&text).ok()?, "mcp_servers")
        }
    };
    if !doc.is_object() || doc.get(key).is_some_and(|v| !v.is_object()) {
        return None;
    }
    Some(doc[key]["bykit"].take())
}

fn check(root: &Path, format: McpFormat, entry: &Value, probe: &OnceLock<bool>) -> &'static str {
    if entry["enabled"] == false || entry["disabled"] == true {
        return "disabled";
    }
    let (command, args) = match format {
        McpFormat::OpencodeJson if entry["type"] == "local" => {
            let Some((cmd, args)) = entry["command"].as_array().and_then(|a| a.split_first())
            else {
                return "invalid_command";
            };
            (cmd, args)
        }
        McpFormat::OpencodeJson => return "unsupported_transport",
        _ => (
            &entry["command"],
            entry["args"].as_array().map_or(&[][..], Vec::as_slice),
        ),
    };
    let Some(cmd) = command.as_str().filter(|s| !s.trim().is_empty()) else {
        return "invalid_command";
    };
    let Some((_, mut flags)) = args.split_first().filter(|(mode, _)| *mode == "mcp") else {
        return "invalid_args";
    };
    let mut batch = false;
    let mut browser = false;
    let mut cwd = false;
    let mut refresh_manifest = false;
    while let Some((flag, rest)) = flags.split_first() {
        flags = rest;
        match flag.as_str() {
            // `bykit mcp` refuses the two together.
            Some("--batch-only") if !batch && !browser => batch = true,
            Some("--browser") if !browser && !batch => browser = true,
            Some("--cwd") if !cwd => {
                let Some((dir, rest)) = flags.split_first() else {
                    return "invalid_args";
                };
                if !dir
                    .as_str()
                    .is_some_and(|d| !d.is_empty() && root.join(d).is_dir())
                {
                    return "invalid_cwd";
                }
                flags = rest;
                cwd = true;
            }
            Some("--refresh-manifest") if !refresh_manifest => {
                let Some((path, rest)) = flags.split_first() else {
                    return "invalid_args";
                };
                if !path
                    .as_str()
                    .is_some_and(|p| !p.is_empty() && Path::new(p).is_absolute())
                {
                    return "invalid_args";
                }
                flags = rest;
                refresh_manifest = true;
            }
            _ => return "invalid_args",
        }
    }
    let Some(path) = resolve(root, cmd) else {
        return "binary_missing";
    };
    let Ok(current) = env::current_exe().and_then(fs::canonicalize) else {
        return "unverified";
    };
    if fs::canonicalize(path).ok().as_ref() != Some(&current) {
        return "unverified";
    }
    if *probe.get_or_init(|| initialize(&current)) {
        "local_handshake_ok"
    } else {
        "local_handshake_failed"
    }
}

fn resolve(root: &Path, cmd: &str) -> Option<PathBuf> {
    let mut name = PathBuf::from(cmd);
    if cfg!(windows) && name.extension().is_none() {
        name.set_extension("exe");
    }
    if name.components().count() > 1 {
        let path = root.join(name);
        return path.is_file().then_some(path);
    }
    env::split_paths(&env::var_os("PATH")?)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(&name))
        .find(|path| path.is_file())
}

/// Probe only this executable, once per report, with fixed arguments and no agent environment.
fn initialize(current: &Path) -> bool {
    let Ok(mut child) = Command::new(current)
        .arg("mcp")
        .env_remove("BYKIT_EVENTS")
        .env("BYKIT_STATS", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let request = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"doctor","version":"1"}}}"#;
    let sent = child
        .stdin
        .take()
        .is_some_and(|mut s| writeln!(s, "{request}").is_ok());
    let deadline = Instant::now() + Duration::from_secs(3);
    while sent && Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => {
                return status.success()
                    && child
                        .stdout
                        .take()
                        .and_then(|s| serde_json::from_reader::<_, Value>(s).ok())
                        .is_some_and(|r| {
                            r["id"] == 1
                                && r["result"]["serverInfo"]["name"] == "bykit"
                                && r["result"]["capabilities"]["tools"].is_object()
                        });
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Flags that pass reach the binary lookup; this command never exists, so a valid entry
    /// is `binary_missing` and no process starts.
    fn health(args: Value) -> &'static str {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("sub")).unwrap();
        let entry = json!({"command": "./not-here-bykit", "args": args});
        check(
            root.path(),
            McpFormat::StandardJson,
            &entry,
            &OnceLock::new(),
        )
    }

    #[test]
    fn mcp_flags_accept_browser_but_not_with_batch_only_or_twice() {
        for args in [
            json!(["mcp"]),
            json!(["mcp", "--browser"]),
            json!(["mcp", "--browser", "--cwd", "sub"]),
            json!(["mcp", "--cwd", "sub", "--browser"]),
            json!(["mcp", "--batch-only", "--cwd", "sub"]),
        ] {
            assert_eq!(health(args.clone()), "binary_missing", "{args}");
        }
        for args in [
            json!(["mcp", "--browser", "--browser"]),
            json!(["mcp", "--batch-only", "--batch-only"]),
            json!(["mcp", "--browser", "--batch-only"]),
            json!(["mcp", "--batch-only", "--browser"]),
            json!(["mcp", "--cwd", "sub", "--cwd", "sub"]),
            json!(["mcp", "--browser=true"]),
            json!(["mcp", "--cwd"]),
            json!(["mcp", "--headed"]),
            json!(["page", "--browser"]),
        ] {
            assert_eq!(health(args.clone()), "invalid_args", "{args}");
        }
        assert_eq!(
            health(json!(["mcp", "--browser", "--cwd", "missing"])),
            "invalid_cwd"
        );
    }
}
