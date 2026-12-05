//! Optional project-local Claude Code Bash hook.
use crate::{
    config::project_root,
    files::{commit, Document},
    input, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Component, Path},
};

#[derive(clap::Subcommand)]
pub enum Action {
    /// Add the Bash hook to this repository's .claude/settings.local.json
    Install,
    /// Remove this repository's Bykit Bash hook
    Uninstall,
    #[command(hide = true)]
    Claude,
}

const SETTINGS: &str = ".claude/settings.local.json";
const HANDLER: &str = "bykit hook claude";
const MAX_INPUT: u64 = 256 * 1024;

pub fn configure(
    action: &Action,
    invocation: &mut crate::governance::Invocation,
) -> Result<String> {
    let install = match action {
        Action::Install => true,
        Action::Uninstall => false,
        Action::Claude => unreachable!("the hook protocol is handled before config"),
    };
    let root = project_root("hook")?.canonicalize()?;
    let path = root.join(SETTINGS);
    invocation.check_paths([path.as_path()])?;
    let parent = path.parent().expect("settings path has a parent");
    if !install && !path.exists() {
        return Ok("No Bykit Bash hook installed".into());
    }
    fs::create_dir_all(parent)?;
    if !parent.canonicalize()?.starts_with(&root)
        || fs::symlink_metadata(&path).is_ok_and(|meta| meta.file_type().is_symlink())
    {
        return Err(input(
            "hook settings must be a regular file inside the repository",
        ));
    }
    let mut doc = if path.exists() {
        Document::load(&path)?
    } else {
        Document::new("{}".into())
    };
    let mut settings: Value = serde_json::from_str(&doc.text)?;
    let group = json!({"matcher":"Bash","hooks":[{"type":"command","command":HANDLER}]});
    if !install && settings.pointer("/hooks/PreToolUse").is_none() {
        return Ok("No Bykit Bash hook installed".into());
    }
    let list = settings
        .as_object_mut()
        .ok_or_else(|| input("Claude settings must be an object"))?
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| input("Claude settings hooks must be an object"))?
        .entry("PreToolUse")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| input("Claude settings hooks.PreToolUse must be an array"))?;
    let installed = list.contains(&group);
    if install == installed {
        return Ok(if install {
            "Bykit Bash hook already installed"
        } else {
            "No Bykit Bash hook installed"
        }
        .into());
    }
    if install {
        list.push(group);
    } else {
        list.retain(|hook| hook != &group);
    }
    doc.text = format!("{}\n", serde_json::to_string_pretty(&settings)?);
    commit(&BTreeMap::from([(path, doc)]))?;
    Ok(format!(
        "{} Bykit Bash hook in {SETTINGS}",
        if install { "Installed" } else { "Removed" }
    ))
}

pub fn claude() {
    let mut bytes = Vec::new();
    let rewritten = std::io::stdin()
        .lock()
        .take(MAX_INPUT + 1)
        .read_to_end(&mut bytes)
        .ok()
        .filter(|read| (*read as u64) <= MAX_INPUT)
        .and_then(|_| serde_json::from_slice(&bytes).ok())
        .and_then(reply);
    if let Some(response) = rewritten {
        println!("{response}");
    }
}

fn reply(event: Value) -> Option<Value> {
    if event["hook_event_name"] != "PreToolUse"
        || event["tool_name"] != "Bash"
        || event["permission_mode"] == "plan"
        || event["tool_input"]["dangerouslyDisableSandbox"] == true
    {
        return None;
    }
    let cwd = Path::new(event["cwd"].as_str()?);
    if !cwd.is_absolute() {
        return None;
    }
    let mut input = event["tool_input"].as_object()?.clone();
    let command = rewrite(input.get("command")?.as_str()?, cwd)?;
    input.insert("command".into(), command.into());
    // Leave approval to the host. The full input object preserves fields like timeout.
    Some(json!({"hookSpecificOutput":{"hookEventName":"PreToolUse","updatedInput":input}}))
}

fn rewrite(command: &str, cwd: &Path) -> Option<String> {
    // Accept only literal shell words. Pipes, quotes, globs, assignments, substitutions,
    // redirects, escape characters and multi-line commands keep their original behavior.
    if !command
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b" \t_./:-".contains(&byte))
    {
        return None;
    }
    let words: Vec<_> = command.split_ascii_whitespace().collect();
    let file = |path: &str| {
        !path.starts_with('-')
            && !path.contains(':')
            && Path::new(path)
                .components()
                .all(|part| matches!(part, Component::CurDir | Component::Normal(_)))
            && fs::symlink_metadata(cwd.join(path)).is_ok_and(|meta| meta.is_file())
    };
    match words.as_slice() {
        ["npm", "test"] => Some("bykit run -- npm test".into()),
        ["cat", path] if file(path) => Some(format!("bykit read -- {path}")),
        ["grep", "-F", pattern, path] if !pattern.starts_with('-') && file(path) => {
            Some(format!("bykit find -F -e {pattern} -- {path}"))
        }
        ["grep", pattern, path]
            if !pattern.starts_with('-')
                && pattern
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                && file(path) =>
        {
            Some(format!("bykit find -F -e {pattern} -- {path}"))
        }
        _ => None,
    }
}
