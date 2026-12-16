use clap::error::{ContextKind, ContextValue, ErrorKind};

/// Let Clap decide whether a call asked for help or failed. Only the rendering changes.
pub fn render(error: &clap::Error, command: &str, args: &[String]) -> String {
    if error.kind() == ErrorKind::DisplayHelp && short_requested(args) {
        if let Some(card) = card(command) {
            let topic = if command == "cli" { "" } else { command };
            let invocation = ["bykit", topic, "--help"]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            return format!("{card}\n\nFull options and examples: {invocation}\n");
        }
    }

    let mut text = error.to_string();
    if let Some(hint) = hint(error, command) {
        text.push_str("\nHint: ");
        text.push_str(hint);
        text.push('\n');
    }
    text
}

fn short_requested(args: &[String]) -> bool {
    let flags = || args.iter().skip(1).take_while(|arg| *arg != "--");
    flags().any(|arg| arg == "-h") && !flags().any(|arg| arg == "--help")
}

fn card(command: &str) -> Option<&'static str> {
    Some(match command {
        "cli" => {
            "Bykit — compact file and diagnostic tools\n\
             \n\
             bykit find PATTERN PATH  Search source\n\
             bykit read FILE          Inspect a file or declaration\n\
             bykit edit -h            Check or apply an exact patch\n\
             bykit run -- COMMAND     Keep failures and the full log\n\
             bykit page URL           Inspect a browser page\n\
             \n\
             Use bykit COMMAND -h for quick examples."
        }
        "find" => {
            "Search source\n\
             \n\
             bykit find 'parse|render' src\n\
             bykit find -F 'export default' src -C 2\n\
             bykit find TODO src --files\n\
             \n\
             Use --glob '*.ts' to filter files, --max N to limit matches, or --page N to continue."
        }
        "read" => {
            "Read source without loading the whole file into context\n\
             \n\
             bykit read src/main.rs --outline\n\
             bykit read src/main.rs --line-numbers\n\
             bykit read src/main.rs --symbol main\n\
             bykit read src/main.rs -cs main  # range above plain source\n\
             bykit read src/main.rs --symbol main --no-line-numbers\n\
             bykit read src/main.rs:110-150 src/lib.rs:12-24\n\
             \n\
             Line ranges are 1-based and inclusive. Use --all for full text."
        }
        "edit" => {
            "Apply an exact patch from stdin or a file\n\
             \n\
             bykit edit --file PATCH\n\
             bykit edit --file PATCH --check --show\n\
             \n\
             *** src/example.ts\n\
             -old whole line\n\
             +new whole line\n\
             \n\
             Prefix context with one space. For part of a line, use @@ old / @@ new / @@ end.\n\
             Every edit must match before any file is written."
        }
        "replace" => {
            "Preview or apply replacements\n\
             \n\
             bykit replace OLD NEW src\n\
             bykit replace OLD NEW src --apply\n\
             bykit replace OLD NEW src --apply --quiet\n\
             \n\
             OLD is literal by default. Use --regex for a pattern and --apply to write."
        }
        "run" => {
            "Run a command and keep its complete output in a log\n\
             \n\
             bykit run -- npm test\n\
             bykit run --timeout 900 -- cargo test\n\
             bykit run --grep 'error|warning' -- cargo build\n\
             \n\
             Put the command and its arguments after --. The child exit code is preserved."
        }
        "json" => {
            "Query or edit JSON, YAML and TOML\n\
             \n\
             bykit json package.json scripts\n\
             bykit json config.toml --set server.port=8080\n\
             bykit json config.yaml --keys\n\
             \n\
             Use dots to walk keys and [N] to select an array item. --set writes the file."
        }
        "page" => {
            "Inspect a page in an installed browser\n\
             \n\
             bykit page http://localhost:3000 --a11y\n\
             bykit page http://localhost:3000 --console\n\
             bykit page http://localhost:3000 --session demo\n\
             \n\
             Use --session NAME to keep the page open for another call."
        }
        "shot" => {
            "Capture a PNG using an installed browser\n\
             \n\
             bykit shot http://localhost:3000 --out preview.png\n\
             bykit shot http://localhost:3000 --out preview.png --selector '#main'\n\
             \n\
             Use --size WIDTHxHEIGHT for a specific viewport."
        }
        "diff" => {
            "Review Git changes\n\
             \n\
             bykit diff\n\
             bykit diff --file src/main.rs\n\
             bykit diff --name-only\n\
             \n\
             Start with the summary. Use --file PATH to see the changes in one file."
        }
        "wait" => {
            "Wait for a port, HTTP response, file or process\n\
             \n\
             bykit wait 5173 --timeout 30\n\
             bykit wait http://localhost:5173/\n\
             bykit wait server.log --match 'Listening on'\n\
             \n\
             Give the target as a positional argument. Timeout is in seconds."
        }
        _ => return None,
    })
}

fn hint(error: &clap::Error, command: &str) -> Option<&'static str> {
    if error.kind() != ErrorKind::UnknownArgument {
        return None;
    }
    let ContextValue::String(arg) = error.get(ContextKind::InvalidArg)? else {
        return None;
    };
    match (command, arg.as_str()) {
        ("find", "--limit") => Some("Limit matches with bykit find PATTERN PATH --max N."),
        ("page", "--url") => Some("Give the URL directly: bykit page URL --a11y."),
        ("wait", "--url" | "--port") => Some("Give the target directly: bykit wait 5173."),
        ("replace", "-F" | "--literal") => {
            Some("Replace is literal by default: bykit replace OLD NEW PATH.")
        }
        _ => None,
    }
}
