use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    time::{Duration, SystemTime},
};

#[test]
fn batch_only_lists_and_accepts_only_batch() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("example.txt"), "batch-only sample").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["mcp", "--batch-only", "--cwd"])
        .arg(dir.path())
        .env("BYKIT_STATS", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for (id, (method, params)) in [
        ("initialize", json!({})),
        ("tools/list", json!({})),
        ("tools/call", json!({"name":"bykit_read","arguments":{"path":"example.txt"}})),
        ("tools/call", json!({"name":"bykit_batch","arguments":{"requests":[{"cmd":"read","path":"example.txt"}]}})),
    ].into_iter().enumerate() {
        writeln!(stdin,"{}",json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})).unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> = serde_json::Deserializer::from_slice(&output.stdout)
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
    let instructions = replies[0]["result"]["instructions"].as_str().unwrap();
    assert!(instructions.contains("bykit_batch") && !instructions.contains("bykit_read"));
    let tools = replies[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["name"], "bykit_batch");
    assert_eq!(replies[2]["error"]["code"], -32602);
    assert!(replies[3]["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("batch-only sample"));
}

#[test]
fn serves_tools_over_stdio() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("sample.rs"), "fn sample() {}\n").unwrap();
    fs::write(dir.path().join("sample.json"), r#"{"hello":"world"}"#).unwrap();
    fs::write(dir.path().join("sample.csv"), "name\nsample\n").unwrap();
    fs::write(dir.path().join("sample.log"), "ERROR sample failure\n").unwrap();
    let git = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(git.status.success(), "{git:?}");

    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["mcp", "--json"])
        .current_dir(dir.path())
        .env("BYKIT_STATS", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let initialize = json!({
        "jsonrpc":"2.0",
        "id":"init",
        "method":"initialize",
        "params":{
            "protocolVersion":"2025-11-25",
            "capabilities":{},
            "clientInfo":{"name":"integration-test","version":"1"}
        }
    });
    writeln!(input, "{initialize}").unwrap();
    let mut line = String::new();
    assert_ne!(output.read_line(&mut line).unwrap(), 0);
    let response: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(response["jsonrpc"], "2.0");
    assert_eq!(response["id"], "init");
    let initialized = &response["result"];
    assert_eq!(
        initialized["serverInfo"],
        json!({"name":"bykit","version":env!("CARGO_PKG_VERSION")})
    );
    assert_eq!(initialized["protocolVersion"], "2025-11-25");
    assert_eq!(initialized["capabilities"], json!({"tools":{}}));

    let notify = json!({"jsonrpc":"2.0","method":"notifications/initialized"});
    // Send the notification before the next request, which must receive the next response.
    writeln!(input, "{notify}").unwrap();

    let calls = [
        (
            "bykit_find",
            json!({"pattern":"fn sample","paths":["sample.rs"]}),
            "fn sample",
        ),
        ("bykit_read", json!({"path":"sample.rs"}), "fn sample"),
        (
            "bykit_symbol",
            json!({"name":"sample","paths":["sample.rs"]}),
            "sample.rs",
        ),
        (
            "bykit_json",
            json!({"file":"sample.json","query":"hello"}),
            "world",
        ),
        (
            "bykit_sql",
            json!({"database":"sample.csv","query":"select name from data"}),
            "sample",
        ),
        ("bykit_diff", json!({}), "untracked: 4"),
        (
            "bykit_log",
            json!({"paths":["sample.log"]}),
            "ERROR sample failure",
        ),
        (
            "bykit_batch",
            json!({"requests":[
                {"cmd":"read","path":"sample.rs"},
                {"cmd":"json","path":"sample.json","query":"hello"}
            ]}),
            "=== [2] json sample.json ===\n\"world\"",
        ),
    ];
    let mut messages = vec![json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})];
    messages.extend(calls.iter().enumerate().map(|(index, (name, args, _))| {
        json!({"jsonrpc":"2.0","id":index+3,"method":"tools/call","params":{"name":name,"arguments":args}})
    }));
    for message in messages {
        writeln!(input, "{message}").unwrap();
    }
    drop(input);
    let responses: Vec<Value> = output
        .lines()
        .map(|line| serde_json::from_str(&line.unwrap()).unwrap())
        .collect();
    let status = child.wait_with_output().unwrap();
    assert!(status.status.success(), "{status:?}");
    assert!(status.stderr.is_empty(), "{status:?}");
    assert_eq!(responses.len(), calls.len() + 1);
    assert_eq!(responses[0]["id"], 2);
    let tools = responses[0]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 8);
    assert_eq!(tools.len(), calls.len());
    for (index, (name, args, expected)) in calls.iter().enumerate() {
        let tool = tools.iter().find(|tool| tool["name"] == *name).unwrap();
        assert_eq!(tool["inputSchema"]["type"], "object");
        for key in args.as_object().unwrap().keys() {
            assert!(tool["inputSchema"]["properties"][key]["type"].is_string());
        }
        let response = &responses[index + 1];
        assert_eq!(response["id"], index + 3);
        assert_eq!(response["result"]["isError"], false, "{response}");
        assert_eq!(response["result"]["content"][0]["type"], "text");
        assert!(
            response["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains(expected),
            "{response}"
        );
    }
}

#[test]
fn tool_errors_leave_server_running_and_results_are_clipped() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("long.txt"), "é🙂abcdef").unwrap();
    fs::write(dir.path().join("multiline.txt"), "first\nsecond\nthird\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["mcp", "--budget", "6"])
        .current_dir(dir.path())
        .env("BYKIT_STATS", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for message in [
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"bykit_read","arguments":{"path":true}}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"bykit_read","arguments":{"path":"missing.txt"}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"bykit_read","arguments":{"path":"long.txt"}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"ping"}),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"bykit_read","arguments":{"path":"multiline.txt","lines":"1:3"}}}),
    ] {
        writeln!(input, "{message}").unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let responses: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(responses.len(), 5);
    assert_eq!(responses[0]["result"]["isError"], true);
    assert_eq!(responses[1]["result"]["isError"], true);
    assert_eq!(
        responses[2]["result"],
        json!({"isError":false,"content":[{"type":"text","text":"é🙂abc…"}]})
    );
    assert_eq!(responses[3]["result"], json!({}));
    let limited = &responses[4]["result"];
    assert_eq!(limited["isError"], true);
    assert!(
        limited["content"][0]["text"]
            .as_str()
            .unwrap()
            .chars()
            .count()
            <= 6
    );
}

#[test]
fn long_results_can_be_resumed_by_page() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("many.txt"),
        (1..=24)
            .map(|n| format!("sample line {n:02}: alphabet\n"))
            .collect::<String>(),
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["mcp", "--budget", "260"])
        .current_dir(dir.path())
        .env("BYKIT_STATS", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for (id, page) in [(1, None), (2, Some(2)), (3, Some(0)), (4, Some(999))] {
        let mut args = json!({"path":"many.txt", "lines":"1:24"});
        if let Some(page) = page {
            args["page"] = json!(page);
        }
        let call = json!({"jsonrpc":"2.0","id":id,"method":"tools/call",
            "params":{"name":"bykit_read","arguments":args}});
        writeln!(input, "{call}").unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let results: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let text = |at: usize| {
        results[at]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
    };
    assert!(text(0).contains("sample line 01") && text(0).contains("next: --page 2"));
    assert!(text(1).contains("page 2/") && !text(1).contains("sample line 01"));
    assert_eq!(results[2]["result"]["isError"], true);
    assert!(text(2).contains("positive integer"));
    assert_eq!(results[3]["result"]["isError"], true);
    assert!(text(3).contains("out of range"));
}

/// A running `bykit mcp` that answers one request at a time.
struct Server {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Server {
    fn start(dir: &Path, envs: &[(&str, &str)]) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
        command
            .env_remove("BYKIT_AGENT")
            .arg("mcp")
            .current_dir(dir)
            .env("BYKIT_STATS", "off")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        for (key, value) in envs {
            command.env(key, value);
        }
        let mut child = command.spawn().unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            input,
            output,
            id: 0,
        }
    }

    fn call(&mut self, name: &str, arguments: Value) -> Value {
        self.id += 1;
        let message = json!({"jsonrpc":"2.0","id":self.id,"method":"tools/call",
            "params":{"name":name,"arguments":arguments}});
        writeln!(self.input, "{message}").unwrap();
        let mut line = String::new();
        assert_ne!(self.output.read_line(&mut line).unwrap(), 0);
        let response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], self.id);
        response["result"].clone()
    }

    fn text(&mut self, name: &str, arguments: Value) -> String {
        let result = self.call(name, arguments);
        assert_eq!(result["isError"], false, "{result}");
        result["content"][0]["text"].as_str().unwrap().to_owned()
    }

    fn stop(self) {
        drop(self.input);
        let status = self.child.wait_with_output().unwrap();
        assert!(status.status.success(), "{status:?}");
    }
}

fn set_age(path: &Path, age: Duration) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - age).unwrap();
}

#[test]
fn full_mcp_results_and_explicit_paging_keep_later_items_visible() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().to_str().unwrap();
    let envs = [("APPDATA", home), ("XDG_CONFIG_HOME", home), ("HOME", home)];
    fs::write(
        dir.path().join("large.txt"),
        "abcé\n".repeat(3000) + "END_FILE\n",
    )
    .unwrap();
    fs::write(dir.path().join("last.txt"), "END_BATCH\n").unwrap();
    let mut server = Server::start(dir.path(), &envs);
    let args =
        json!({"requests":[{"cmd":"read","path":"large.txt"},{"cmd":"read","path":"last.txt"}]});
    let full = server.text("bykit_batch", args.clone());
    assert!(full.contains("END_FILE") && full.contains("END_BATCH"));
    assert!(server
        .text("bykit_read", json!({"path":"large.txt"}))
        .contains("END_FILE"));
    assert_eq!(
        server.call("bykit_read", json!({"path":"large.txt","page":2}))["isError"],
        true
    );
    server.stop();
    fs::write(dir.path().join("bykit.json"), r#"{"budget":4000}"#).unwrap();
    let mut server = Server::start(dir.path(), &envs);
    let page = server.text("bykit_batch", args);
    assert!(
        page.chars().count() <= 4000
            && page.contains("[2] read ok")
            && page.contains("next: --page 2")
    );
    server.stop();
}

#[test]
fn unscoped_source_reads_offer_symbols_and_preserve_explicit_full_reads() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().to_str().unwrap();
    let mut server = Server::start(
        dir.path(),
        &[("APPDATA", home), ("XDG_CONFIG_HOME", home), ("HOME", home)],
    );
    let source = format!(
        "fn first() {{\n{}}}\nfn last() {{\n    // witness\n}}\n",
        "    // padding\n".repeat(1800)
    );
    fs::write(dir.path().join("sample.rs"), &source).unwrap();
    let preview = server.text("bykit_read", json!({"path":"sample.rs"}));
    assert!(
        preview.contains("full:true")
            && preview.contains("fn last")
            && !preview.contains("padding")
    );
    assert_eq!(
        server.text("bykit_read", json!({"path":"sample.rs","full":true})),
        source
    );
    let read = json!({"cmd":"read","path":"sample.rs"});
    let all = json!({"cmd":"read","path":"sample.rs","full":true});
    let batch = server.text(
        "bykit_batch",
        json!({"requests":[read,all,all,{"cmd":"read","path":"sample.rs","symbol":"last"}]}),
    );
    for _ in 0..2 {
        let recheck = server.text(
            "bykit_batch",
            json!({"requests":[read],"changes_only":true}),
        );
        assert!(recheck.contains("Source outline"));
    }
    assert!(batch.contains(&preview));
    assert_eq!(batch.matches("padding").count(), 1800);
    assert!(batch.contains("Identical output to [2]"));
    assert_eq!(batch.matches("witness").count(), 2);
    assert_eq!(
        server.call(
            "bykit_read",
            json!({"path":"sample.rs","full":true,"lines":"1:3"})
        )["isError"],
        true
    );
    server.stop();
}

#[test]
fn file_listing_accepts_star_and_globs_without_changing_literal_search() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().to_str().unwrap();
    let mut server = Server::start(
        dir.path(),
        &[("APPDATA", home), ("XDG_CONFIG_HOME", home), ("HOME", home)],
    );
    fs::write(dir.path().join("empty.ts"), "").unwrap();
    fs::write(dir.path().join("star.ts"), "const n = 2 * 3;").unwrap();
    fs::write(dir.path().join("other.txt"), "unrelated").unwrap();
    for (name, args) in [
        (
            "bykit_find",
            json!({"pattern":"*", "files":true,"glob":["*.ts"]}),
        ),
        (
            "bykit_batch",
            json!({"requests":[{"cmd":"find","pattern":"*","files":true,"glob":["*.ts"]}]}),
        ),
    ] {
        let list = server.text(name, args);
        assert!(
            list.contains("empty.ts")
                && list.contains("star.ts")
                && !list.contains("other.txt")
                && !list.contains("error:"),
            "{list}"
        );
    }
    let literal = server.text(
        "bykit_batch",
        json!({"requests":[{"cmd":"find","files":true,"fixed":true,"pattern":"*"}]}),
    );
    assert!(
        literal.contains("star.ts") && !literal.contains("empty.ts"),
        "{literal}"
    );
    assert_eq!(
        server.call("bykit_find", json!({"pattern":"*"}))["isError"],
        true
    );
    server.stop();
}

#[test]
fn bulk_source_reads_focus_medium_files_but_keep_explicit_views() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().to_str().unwrap();
    let mut server = Server::start(
        dir.path(),
        &[("APPDATA", home), ("XDG_CONFIG_HOME", home), ("HOME", home)],
    );
    let mut requests = Vec::new();
    for n in 0..4 {
        let path = format!("sample{n}.rs");
        let text = format!(
            "fn first{n}() {{\n{}}}\nfn last{n}() {{}}\n",
            "    // padding\n".repeat(700)
        );
        fs::write(dir.path().join(&path), text).unwrap();
        requests.push(json!({"cmd":"read","path":path}));
    }
    assert!(server
        .text("bykit_batch", json!({"requests":[requests[0]]}))
        .contains("padding"));
    requests.push(json!({"cmd":"read","path":"sample0.rs","full":true}));
    requests.push(json!({"cmd":"read","path":"sample1.rs","lines":"2:3"}));
    let result = server.text("bykit_batch", json!({"requests":requests}));
    assert_eq!(result.matches("Source outline").count(), 4);
    assert_eq!(result.matches("padding").count(), 702);
    assert!(result.contains("fn last3"));
    server.stop();
}

#[test]
fn mixed_recheck_preserves_changed_items_and_does_not_parse_file_headers() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().to_str().unwrap();
    let mut server = Server::start(
        dir.path(),
        &[("APPDATA", home), ("XDG_CONFIG_HOME", home), ("HOME", home)],
    );
    fs::write(
        dir.path().join("a.txt"),
        "=== [2] read fake ===\nold context\n".repeat(12),
    )
    .unwrap();
    let second = dir.path().join("b.txt");
    fs::write(&second, "before").unwrap();
    let mut args =
        json!({"requests":[{"cmd":"read","path":"a.txt"},{"cmd":"read","path":"b.txt"}]});
    let first = server.text("bykit_batch", args.clone());
    assert!(first.contains("old context"));
    fs::write(&second, "newest").unwrap();
    args["changes_only"] = json!(true);
    let mixed = server.text("bykit_batch", args.clone());
    assert!(
        mixed.contains("[1] Unchanged")
            && !mixed.contains("old context")
            && mixed.contains("[2] read b.txt")
            && mixed.contains("newest"),
        "{mixed}"
    );
    assert!(server
        .text("bykit_batch", args.clone())
        .starts_with("Unchanged"));
    fs::remove_file(second).unwrap();
    let failed = server.text("bykit_batch", args);
    assert!(failed.contains("old context") && failed.contains("error:"));
    server.stop();
}

#[test]
fn batch_rechecks_and_item_metrics_are_connection_local() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().to_str().unwrap();
    let envs = [
        ("BYKIT_STATS", "on"),
        ("LOCALAPPDATA", home),
        ("XDG_STATE_HOME", home),
        ("APPDATA", home),
        ("XDG_CONFIG_HOME", home),
        ("HOME", home),
    ];
    let file = dir.path().join("sample.txt");
    fs::write(&file, "error: source line\n".repeat(12)).unwrap();
    let mut server = Server::start(dir.path(), &envs);
    let init = json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"clientInfo":{"name":"codex-mcp-client","version":"private-value"}}});
    writeln!(server.input, "{init}").unwrap();
    let mut reply = String::new();
    server.output.read_line(&mut reply).unwrap();
    let mut args = json!({"requests":[{"cmd":"read","path":"sample.txt"}]});
    let first = server.text("bykit_batch", args.clone());
    assert_eq!(server.text("bykit_batch", args.clone()), first);
    args["changes_only"] = json!(true);
    assert!(server
        .text("bykit_batch", args.clone())
        .starts_with("Unchanged"));
    fs::write(&file, "modified\n".repeat(30)).unwrap();
    assert!(server
        .text("bykit_batch", args.clone())
        .contains("modified"));
    let mixed = server.text(
        "bykit_batch",
        json!({"requests":[
        {"cmd":"find","pattern":"absent","paths":["sample.txt"]},
        {"cmd":"read","path":"missing.txt"},
        {"cmd":"read","path":"sample.txt"}]}),
    );
    assert!(
        !mixed.contains("error: no matches")
            && mixed.contains("error:")
            && mixed.contains("modified")
    );
    assert_eq!(
        server.call(
            "bykit_batch",
            json!({"requests":[{"cmd":"read","path":"sample.txt","limit":5}]})
        )["isError"],
        true
    );
    server.stop();
    let raw = fs::read_to_string(dir.path().join("bykit/stats.jsonl")).unwrap();
    assert!(
        !raw.contains("sample.txt") && !raw.contains("private-value") && !raw.contains("modified")
    );
    let entries: Vec<Value> = raw
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(entries[0]["agent"], "codex");
    assert_eq!(entries[0]["batch"]["ok"], 1);
    assert_eq!(entries[1]["batch"]["unchanged"], 1);
    assert_eq!(entries[2]["batch"]["suppressed"], 1);
    assert_eq!(entries[3]["batch"]["changed"], 1);
    assert_eq!(entries[4]["batch"]["errors"], 1);
    assert_eq!(entries[4]["batch"]["noMatches"], 1);
    assert_eq!(entries[4]["batch"]["ok"], 1);
    assert_eq!(entries[5]["reason"], "schema");
    let mut fresh = Server::start(dir.path(), &envs);
    assert!(fresh.text("bykit_batch", args).contains("modified"));
    fresh.stop();
}

#[test]
fn persistent_server_sees_same_length_rewrites_at_once() {
    for envs in [&[][..], &[("BYKIT_NO_CACHE", "1")][..]] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("note.txt");
        let mut server = Server::start(dir.path(), envs);
        let read = |server: &mut Server| server.text("bykit_read", json!({"path":"note.txt"}));
        let batch = |server: &mut Server| {
            server.text(
                "bykit_batch",
                json!({"requests":[{"cmd":"read","path":"note.txt"}]}),
            )
        };

        // Rewritten within the same second, with the same length: never stale.
        for text in ["one\n", "two\n", "six\n"] {
            fs::write(&file, text).unwrap();
            assert!(read(&mut server).contains(text.trim()), "{envs:?}");
            assert!(batch(&mut server).contains(text.trim()), "{envs:?}");
        }

        // An old file can be served from memory; a rewrite of the same length still shows.
        fs::write(&file, "old1\n").unwrap();
        set_age(&file, Duration::from_secs(3600));
        assert!(read(&mut server).contains("old1"));
        assert!(read(&mut server).contains("old1"));
        fs::write(&file, "new2\n").unwrap();
        assert!(read(&mut server).contains("new2"), "{envs:?}");
        fs::write(&file, "new3\n").unwrap();
        set_age(&file, Duration::from_secs(7200));
        assert!(read(&mut server).contains("new3"), "{envs:?}");
        assert!(batch(&mut server).contains("new3"), "{envs:?}");

        fs::remove_file(&file).unwrap();
        let missing = server.call("bykit_read", json!({"path":"note.txt"}));
        assert_eq!(missing["isError"], true);
        server.stop();
    }
}

#[test]
fn tool_calls_log_one_stats_record_each() {
    let dir = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "alpha\n").unwrap();
    let home = state.path().to_str().unwrap();
    let envs = [
        ("BYKIT_STATS", "on"),
        ("APPDATA", home),
        ("LOCALAPPDATA", home),
        ("XDG_STATE_HOME", home),
        ("XDG_CONFIG_HOME", home),
        ("HOME", home),
    ];
    let mut server = Server::start(dir.path(), &envs);
    server.text("bykit_read", json!({"path":"a.txt"}));
    server.text(
        "bykit_batch",
        json!({"requests":[{"cmd":"find","pattern":"alpha","paths":["a.txt"]}]}),
    );
    let failed = server.call("bykit_read", json!({"path":"missing.txt"}));
    assert_eq!(failed["isError"], true);
    server.stop();
    let log = fs::read_to_string(state.path().join("bykit/stats.jsonl")).unwrap();
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let commands: Vec<_> = records.iter().map(|record| record["cmd"].clone()).collect();
    assert_eq!(
        commands,
        [json!("mcp.read"), json!("mcp.batch"), json!("mcp.read")]
    );
    assert_eq!(records[0]["exit"], 0);
    assert_eq!(records[0]["page"], 1);
    assert!(
        records[1]["outChars"].as_u64().unwrap() > 0,
        "{}",
        records[1]
    );
    assert_eq!(records[2]["exit"], 1);
    assert_eq!(records[2]["reason"], "io");
}

#[test]
fn initialize_includes_short_instructions_highlighting_batch() {
    let dir = tempfile::tempdir().unwrap();
    for version in ["2025-11-25", "2024-11-05"] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
            .arg("mcp")
            .current_dir(dir.path())
            .env("BYKIT_STATS", "off")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        writeln!(
            input,
            "{}",
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": version,
                    "capabilities": {},
                    "clientInfo": {"name": "test", "version": "1"}
                }
            })
        )
        .unwrap();
        drop(input);
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        let response: Value =
            serde_json::from_str(String::from_utf8(output.stdout).unwrap().trim()).unwrap();
        let instructions = response["result"]["instructions"]
            .as_str()
            .expect("initialize result should include instructions");
        assert!(!instructions.is_empty());
        assert!(
            instructions.chars().count() <= 280,
            "instructions too long ({} chars): {instructions}",
            instructions.chars().count()
        );
        assert!(instructions.contains("bykit_batch"), "{instructions}");
        for tool in [
            "bykit_symbol",
            "bykit_json",
            "bykit_sql",
            "bykit_diff",
            "bykit_find",
            "bykit_read",
            "bykit_log",
            "CSV",
            "JSONL",
            "FROM data",
        ] {
            assert!(
                instructions.contains(tool),
                "{tool} missing: {instructions}"
            );
        }
    }
}

#[test]
fn cwd_flag_binds_working_directory_and_rejects_invalid_paths() {
    let launch_dir = tempfile::tempdir().unwrap();
    let target_dir = tempfile::tempdir().unwrap();
    fs::write(target_dir.path().join("marker.txt"), "bound via cwd\n").unwrap();

    // Valid directory: server started from launch_dir reads files in target_dir.
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["mcp", "--cwd"])
        .arg(target_dir.path())
        .current_dir(launch_dir.path())
        .env("BYKIT_STATS", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "marker.txt"}}
        })
    )
    .unwrap();
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let response: Value =
        serde_json::from_str(String::from_utf8(output.stdout).unwrap().trim()).unwrap();
    assert_eq!(response["result"]["isError"], false, "{response}");
    assert!(
        response["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("bound via cwd"),
        "{response}"
    );

    // Non-existent path: fails cleanly on stderr with no stdout output.
    let missing = target_dir.path().join("does-not-exist");
    let out = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["mcp", "--cwd"])
        .arg(&missing)
        .current_dir(launch_dir.path())
        .env("BYKIT_STATS", "off")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("--cwd") && stderr.contains("directory not found"),
        "{stderr}"
    );

    // Regular file instead of directory: fails cleanly on stderr.
    let file = target_dir.path().join("marker.txt");
    let out = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["mcp", "--cwd"])
        .arg(&file)
        .current_dir(launch_dir.path())
        .env("BYKIT_STATS", "off")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("--cwd") && stderr.contains("not a directory"),
        "{stderr}"
    );
}

#[test]
fn read_numbering_is_optional_per_tool_and_batch_item() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("test.py"), "def run():\n    pass\n").unwrap();
    fs::write(dir.path().join("blank.txt"), "first\n\n").unwrap();
    let mut server = Server::start(dir.path(), &[]);
    assert_eq!(
        server.text("bykit_read", json!({"path":"test.py","line_numbers":true})),
        "1: def run():\n2:     pass"
    );
    assert_eq!(
        server.text(
            "bykit_read",
            json!({"path":"test.py","lines":"2:2","line_numbers":false})
        ),
        "    pass"
    );
    assert_eq!(
        server.text("bykit_read", json!({"path":"test.py","lines":"2:2"})),
        "2:     pass"
    );
    let items = server.text(
        "bykit_batch",
        json!({"requests":[
            {"cmd":"read","path":"test.py","line_numbers":true},
            {"cmd":"read","path":"blank.txt","lines":"2:2","line_numbers":false},
            {"cmd":"read","path":"test.py","symbol":"run","line_numbers":false}
        ]}),
    );
    assert_eq!(
        items.trim_end(),
        concat!(
            "=== [1] read test.py ===\n1: def run():\n2:     pass\n",
            "=== [2] read blank.txt ===\n\n",
            "=== [3] read test.py ===\ndef run():\n    pass"
        )
    );
}

#[test]
fn batch_runs_sql_and_log_beside_reads_and_isolates_failures() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("items.csv"), "name,qty\nwidget,3\ngadget,5\n").unwrap();
    fs::write(
        root.join("events.jsonl"),
        "{\"level\":\"warn\",\"n\":1}\n{\"level\":\"error\",\"n\":2}\n",
    )
    .unwrap();
    fs::write(root.join("app.log"), "INFO boot\nERROR disk full\n").unwrap();
    fs::write(root.join("config.json"), r#"{"port":8080}"#).unwrap();
    let mut server = Server::start(root, &[]);

    let tools = {
        server.id += 1;
        let message = json!({"jsonrpc":"2.0","id":server.id,"method":"tools/list"});
        writeln!(server.input, "{message}").unwrap();
        let mut line = String::new();
        server.output.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).unwrap()["result"]["tools"].clone()
    };
    let batch = tools
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "bykit_batch")
        .unwrap();
    let item = &batch["inputSchema"]["properties"]["requests"]["items"];
    assert_eq!(item["additionalProperties"], false);
    assert_eq!(
        item["properties"]["cmd"]["enum"],
        json!(["read", "symbol", "json", "find", "sql", "log", "diff"])
    );
    for field in [
        "database", "query", "schema", "paths", "match", "cwd", "file", "staged", "base",
    ] {
        assert!(item["properties"][field]["type"].is_string(), "{field}");
    }
    assert!(item.get("oneOf").is_none());

    let text = server.text(
        "bykit_batch",
        json!({"requests":[
            {"cmd":"read","path":"app.log","lines":"1:1"},
            {"cmd":"json","path":"config.json","query":"port"},
            {"cmd":"sql","database":"items.csv","query":"SELECT sum(qty) AS total FROM data"},
            {"cmd":"sql","database":"items.csv","query":"SELEC broken"},
            {"cmd":"sql","database":"events.jsonl","query":"SELECT n FROM data WHERE level = 'error'"},
            {"cmd":"sql","database":"events.jsonl","query":"DROP TABLE data"},
            {"cmd":"log","paths":["app.log"],"match":"disk"}
        ]}),
    );
    let mut previous = 0;
    for heading in [
        "=== [1] read app.log ===",
        "=== [2] json config.json ===\n8080",
        "=== [3] sql items.csv ===\ntotal\n8",
        "=== [4] sql items.csv ===\nerror: ",
        "=== [5] sql events.jsonl ===\nn\n2",
        "=== [6] sql events.jsonl ===\nerror: read-only",
        "=== [7] log app.log ===\napp.log:2: ERROR disk full",
    ] {
        let at = text
            .find(heading)
            .unwrap_or_else(|| panic!("{heading}: {text}"));
        assert!(at >= previous, "{text}");
        previous = at;
    }
    assert!(text.contains("syntax error"), "{text}");

    // Unknown fields reject the whole list before anything runs.
    let rejected = server.call(
        "bykit_batch",
        json!({"requests":[
            {"cmd":"read","path":"app.log"},
            {"cmd":"sql","database":"items.csv","query":"SELECT 1","write":true}
        ]}),
    );
    assert_eq!(rejected["isError"], true);
    let message = rejected["content"][0]["text"].as_str().unwrap();
    assert!(
        message.contains("request 2: unknown field `write`"),
        "{message}"
    );
    assert!(!message.contains("==="), "{message}");
    server.stop();
}

#[test]
fn diff_runs_in_a_cwd_from_the_tool_and_from_batch() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    fs::write(root.join("note.txt"), "outside\n").unwrap();
    fs::write(repo.join("a.txt"), "alpha\n").unwrap();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(&repo)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "one"]);
    fs::write(repo.join("a.txt"), "alpha\nbeta\n").unwrap();
    let mut server = Server::start(root, &[]);

    let text = server.text("bykit_diff", json!({"cwd":"repo"}));
    assert!(text.contains("a.txt +1 -0"), "{text}");
    let text = server.text("bykit_diff", json!({"cwd":"repo","file":"a.txt"}));
    assert!(text.contains("+beta"), "{text}");
    let missing = server.call("bykit_diff", json!({"cwd":"missing"}));
    assert_eq!(missing["isError"], true);
    let message = missing["content"][0]["text"].as_str().unwrap();
    assert!(message.contains("directory not found"), "{message}");

    // The server's own directory is unchanged after a diff elsewhere.
    let text = server.text(
        "bykit_batch",
        json!({"requests":[
            {"cmd":"diff","cwd":"repo"},
            {"cmd":"read","path":"note.txt"},
            {"cmd":"diff","cwd":"repo","file":"a.txt","staged":true}
        ]}),
    );
    let mut previous = 0;
    for heading in [
        "=== [1] diff repo ===",
        "a.txt +1 -0",
        "=== [2] read note.txt ===",
        "outside",
        "=== [3] diff repo a.txt ===",
    ] {
        let at = text
            .find(heading)
            .unwrap_or_else(|| panic!("{heading}: {text}"));
        assert!(at >= previous, "{text}");
        previous = at;
    }
    assert!(!text.contains("+beta"), "{text}");
    server.stop();
}

#[test]
fn log_query_ranks_lines_in_bykit_log_and_batch() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut log = String::new();
    for n in 0..30 {
        log.push_str(&format!("INFO request {n} timeout error retry\n"));
    }
    log.push_str("WARN charge failed for invoice INV-90210\n");
    log.push_str("INFO after\n");
    fs::write(root.join("app.log"), log).unwrap();
    let mut server = Server::start(root, &[]);

    let text = server.text(
        "bykit_log",
        json!({"paths":["app.log"],"query":"timeout INV-90210"}),
    );
    assert!(
        text.starts_with(
            "app.log:30: INFO request 29 timeout error retry\n\
             app.log:31: WARN charge failed for invoice INV-90210\n\
             app.log:32: INFO after\n--\n"
        ),
        "{text}"
    );

    let text = server.text(
        "bykit_log",
        json!({"paths":["app.log"],"query":"nothing_like_this"}),
    );
    assert_eq!(text, "no lines matched query \"nothing_like_this\"");

    let result = server.call(
        "bykit_log",
        json!({"paths":["app.log"],"query":"x","match":"y"}),
    );
    assert_eq!(result["isError"], true, "{result}");
    assert!(result["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("mutually exclusive"));

    let result = server.call("bykit_log", json!({"paths":["app.log"],"query":" -- "}));
    assert_eq!(result["isError"], true, "{result}");

    let text = server.text(
        "bykit_batch",
        json!({"requests":[{"cmd":"log","path":"app.log","query":"invoice 90210"}]}),
    );
    assert!(
        text.contains("=== [1] log app.log ===\napp.log:30: "),
        "{text}"
    );
    assert!(text.contains("app.log:31: WARN charge failed"), "{text}");
    server.stop();
}
