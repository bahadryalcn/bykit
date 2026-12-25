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
    assert!(instructions.contains("1-32 independent"));
    assert!(instructions.contains("Search: bykit find"));
    assert!(instructions.contains("SQL SUM/COUNT"));
    assert!(instructions.starts_with("Deferred? bykit CLI"));
    assert!(instructions.len() <= 85, "{instructions}");
    let size = replies[1]["result"].to_string().len();
    // Keep all command-specific fields within the previous nine-command catalog.
    assert!(size <= 1_976, "batch-only tools/list is {size} bytes");
    let tools = replies[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["name"], "bykit_batch");
    let description = tools[0]["description"].as_str().unwrap();
    assert_batch_shape(&tools[0]);
    for hint in [
        "files:true pattern:*",
        "glob",
        "CSV/JSONL FROM data",
        "schema:true",
        "inspect:true",
        "profile",
        "query=optional table",
    ] {
        assert!(description.contains(hint), "{description}");
    }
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
    let size = responses[0]["result"].to_string().len();
    assert!(size <= 4_722, "full tools/list is {size} bytes");
    assert!(tools
        .iter()
        .all(|tool| tool["annotations"]["readOnlyHint"] == true));
    assert_eq!(tools.len(), 8);
    assert_eq!(tools.len(), calls.len());
    for (index, (name, args, expected)) in calls.iter().enumerate() {
        let tool = tools.iter().find(|tool| tool["name"] == *name).unwrap();
        let description = tool["description"].as_str().unwrap();
        if matches!(*name, "bykit_sql" | "bykit_batch") {
            for hint in ["CSV", "JSONL", "FROM data"] {
                assert!(description.contains(hint), "{description}");
            }
            assert!(description.contains("profile"), "{description}");
        }
        if *name == "bykit_sql" {
            assert!(description.contains("inspect"), "{description}");
            assert_eq!(
                tool["inputSchema"]["properties"]["profile"]["type"],
                "boolean"
            );
            assert!(description.contains("SUM/COUNT first"), "{description}");
            let (_, schema) = description.split_once("schema:true").unwrap();
            assert!(
                schema.contains("optional table") && schema.contains("query"),
                "{description}"
            );
            assert_eq!(
                tool["inputSchema"]["properties"]["inspect"]["type"],
                "boolean"
            );
        }
        if *name == "bykit_find" {
            assert!(description.contains("paths[]"), "{description}");
            assert!(
                description.contains("files:true pattern:*"),
                "{description}"
            );
            assert!(description.contains("glob"), "{description}");
        }
        let repeat = &tool["inputSchema"]["properties"]["changes_only"];
        assert_eq!(repeat["type"], "boolean", "{name}");
        if *name == "bykit_batch" {
            assert_batch_shape(tool);
            assert!(
                repeat["description"]
                    .as_str()
                    .unwrap()
                    .contains("within 60s"),
                "{repeat}"
            );
        }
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

fn assert_batch_shape(tool: &Value) {
    let hint = tool["description"].as_str().unwrap();
    for key in ["requests[].cmd", "read: path", "find: paths[]"] {
        assert!(hint.contains(key), "{hint}");
    }
    assert!(!hint.contains("calls"));
    // The guide names `bykit replace`; models sent it here and lost a turn.
    assert!(hint.starts_with("Read-only"), "{hint}");
    let schema = &tool["inputSchema"];
    assert_eq!(schema["required"], json!(["requests"]));
    assert!(schema["properties"].get("calls").is_none());
    let item = &schema["properties"]["requests"]["items"];
    assert_eq!(item["required"], json!(["cmd"]));
    assert_eq!(item["properties"]["path"]["type"], "string");
    assert_eq!(item["properties"]["paths"]["items"]["type"], "string");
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
        Self::start_with_args(dir, envs, &[])
    }

    fn start_with_args(dir: &Path, envs: &[(&str, &str)], args: &[&str]) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
        command
            .env_remove("BYKIT_AGENT")
            .env_remove("BYKIT_HOST_GUIDED")
            .arg("mcp")
            .args(args)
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

    fn send(&mut self, message: Value) -> Value {
        writeln!(self.input, "{message}").unwrap();
        let mut line = String::new();
        assert_ne!(self.output.read_line(&mut line).unwrap(), 0);
        serde_json::from_str(&line).unwrap()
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

#[test]
fn json_quoted_field_works_in_direct_and_batch_reads() {
    let dir = tempfile::tempdir().unwrap();
    let file = "package-lock.json";
    fs::write(
        dir.path().join(file),
        r#"{"packages":{"node_modules/astro":{"version":"7.5.1"}}}"#,
    )
    .unwrap();
    let mut server = Server::start(dir.path(), &[]);
    let query = r#"packages."node_modules/astro".version"#;
    let direct = server.text("bykit_json", json!({"file": file, "query": query}));
    assert_eq!(direct.trim(), "\"7.5.1\"");
    let batch = server.text(
        "bykit_batch",
        json!({"requests":[{"cmd":"json","path":file,"query":query}]}),
    );
    assert!(batch.contains(direct.trim()), "{batch}");
}

#[test]
fn focused_tools_and_independent_batch_items_accept_the_same_arguments() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("sample.rs"),
        "fn sample() {\n    // A.B\n}\n",
    )
    .unwrap();
    fs::write(dir.path().join("meta.json"), r#"{"name":"fixture"}"#).unwrap();
    fs::write(dir.path().join("sample.csv"), "name\nsample\n").unwrap();
    fs::write(dir.path().join("sample.log"), "ERROR sample failure\n").unwrap();
    let git = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(git.status.success(), "{git:?}");
    let mut server = Server::start(dir.path(), &[]);
    let mut requests = Vec::new();
    let mut results = Vec::new();
    for (cmd, mut args, expected) in [
        ("read", json!({"path":"sample.rs","at":2}), "fn sample"),
        (
            "find",
            json!({"pattern":"A.B","paths":["sample.rs"],"count":true}),
            "sample.rs: 1",
        ),
        (
            "find",
            json!({"pattern":"a.b","paths":["sample.rs"],"ignore_case":true,"literal":true,"context":1}),
            "fn sample",
        ),
        (
            "json",
            json!({"file":"meta.json","query":"name"}),
            "fixture",
        ),
        (
            "symbol",
            json!({"name":"sample","paths":["sample.rs"],"body":true}),
            "fn sample",
        ),
        (
            "sql",
            json!({"database":"sample.csv","query":"select name from data"}),
            "sample",
        ),
        (
            "log",
            json!({"paths":["sample.log"],"match":"ERROR"}),
            "ERROR sample failure",
        ),
        ("diff", json!({"cwd":"."}), "untracked: 4"),
    ] {
        let result = server.text(&format!("bykit_{cmd}"), args.clone());
        assert!(result.contains(expected), "{cmd}: {result}");
        if args["count"] == true {
            assert_eq!(result.trim(), expected);
        }
        results.push(result);
        args["cmd"] = json!(cmd);
        requests.push(args);
    }
    let combined = server.text("bykit_batch", json!({"requests":requests}));
    let calls: Vec<_> = requests
        .iter()
        .cloned()
        .map(|mut req| {
            let cmd = req.as_object_mut().unwrap().remove("cmd").unwrap();
            json!({"tool":format!("bykit_{}",cmd.as_str().unwrap()),"args":req})
        })
        .collect();
    assert_eq!(server.text("bykit_batch", json!({"calls":calls})), combined);
    for result in results {
        assert!(
            combined.contains(result.trim()),
            "{combined} missing {result}"
        );
    }
    for (cmd, args, canonical) in [
        (
            "sql",
            json!({"path":"sample.csv","schema":true}),
            json!({"database":"sample.csv","schema":true}),
        ),
        (
            "log",
            json!({"path":"sample.log","match":"ERROR"}),
            json!({"paths":["sample.log"],"match":"ERROR"}),
        ),
        (
            "json",
            json!({"path":"meta.json","keys":true}),
            json!({"file":"meta.json","keys":true}),
        ),
        (
            "find",
            json!({"pattern":"*.rs","files":true}),
            json!({"pattern":"*","glob":["*.rs"],"files":true}),
        ),
        (
            "read",
            json!({"path":"sample.rs","outline":true}),
            json!({"path":"sample.rs","outline":true}),
        ),
    ] {
        let tool = format!("bykit_{cmd}");
        let direct = server.text(&tool, args.clone());
        assert!(!direct.trim().is_empty(), "{cmd}");
        assert_eq!(direct, server.text(&tool, canonical));
        let mut item = args;
        item["cmd"] = json!(cmd);
        let batch = server.text("bykit_batch", json!({"requests":[item]}));
        assert!(
            batch.contains(direct.trim()),
            "{cmd}: {batch} missing {direct}"
        );
    }
    let misplaced = server.text(
        "bykit_batch",
        json!({"requests":[
            {"cmd":"read","path":"sample.rs","lines":"1:2"},
            {"cmd":"symbol","name":"sample","path":"sample.rs"}
        ]}),
    );
    assert!(
        misplaced.contains("fn sample") && misplaced.contains("unknown field `path`"),
        "{misplaced}"
    );
    for item in [
        json!({"cmd":"read"}),
        json!({"cmd":"symbol","name":"sample","path":"sample.rs"}),
    ] {
        let invalid = server.call("bykit_batch", json!({"requests":[item]}));
        assert_eq!(invalid["isError"], true, "{invalid}");
    }
    for (tool, args) in [
        (
            "bykit_read",
            json!({"path":"sample.rs","at":2,"lines":"1:2"}),
        ),
        ("bykit_read", json!({"path":"sample.rs","at":2,"full":true})),
        ("bykit_read", json!({"path":"sample.rs","at":0})),
        (
            "bykit_find",
            json!({"pattern":"x","files":true,"count":true}),
        ),
        ("bykit_find", json!({"pattern":"x","context":201})),
    ] {
        let result = server.call(tool, args);
        assert_eq!(result["isError"], true, "{tool}: {result}");
    }
    let partial = server.text(
        "bykit_batch",
        json!({"requests":[
            {"cmd":"find","pattern":"x","context":201},
            {"cmd":"json","file":"meta.json","query":"name"}
        ]}),
    );
    assert!(partial.contains("error: find context") && partial.contains("fixture"));
    server.stop();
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
    fs::create_dir(dir.path().join(".git")).unwrap();
    let setup = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .current_dir(dir.path())
        .envs(envs)
        .env("BYKIT_STATS", "off")
        .args(["setup", "--agent", "codex"])
        .output()
        .unwrap();
    assert!(setup.status.success(), "{setup:?}");
    let config: Value =
        serde_json::from_slice(&fs::read(dir.path().join("bykit.json")).unwrap()).unwrap();
    assert!(config.get("budget").is_none());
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
    let recheck = json!({"path":"large.txt","page":1,"changes_only":true});
    let first = server.text("bykit_read", recheck.clone());
    assert!(first.contains("next: --page 2"));
    assert_eq!(server.text("bykit_read", recheck), first);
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
    assert_eq!(
        server.text(
            "bykit_read",
            json!({"path":"sample.rs","changes_only":true})
        ),
        preview
    );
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
    // No regex starts with `*`; other broken patterns stay errors.
    assert_eq!(
        server.call("bykit_find", json!({"pattern":"*2"}))["isError"],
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
fn read_recheck_deltas_are_relative_to_last_complete_output() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    let context = "=== [2] read fake ===\n".repeat(10);
    fs::write(dir.path().join("b.txt"), &context).unwrap();
    let mut server = Server::start(dir.path(), &[]);
    for (tool, mut args) in [
        ("bykit_read", json!({"path":"a.txt"})),
        (
            "bykit_batch",
            json!({"requests":[{"cmd":"read","path":"a.txt"},{"cmd":"read","path":"b.txt"}]}),
        ),
    ] {
        args["changes_only"] = json!(true);
        fs::write(&path, format!("{context}before\n{context}")).unwrap();
        let first = server.text(tool, args.clone());
        assert!(first.contains("before") && first.contains("fake"));
        fs::write(&path, format!("{context}after\nextra\n{context}")).unwrap();
        let delta = server.text(tool, args.clone());
        assert!(
            delta.contains("line 11 (-1 +2)")
                && delta.contains("after\nextra")
                && delta.contains("Omit changes_only")
                && !delta.contains("fake"),
            "{delta}"
        );
        if tool == "bykit_batch" {
            assert!(delta.contains("[1] read a.txt") && delta.contains("[2] Unchanged"));
        }
        assert!(server.text(tool, args.clone()).starts_with("Unchanged"));
        fs::write(&path, format!("{context}after\n{context}")).unwrap();
        let deletion = server.text(tool, args.clone());
        assert!(deletion.contains("line 12 (-1 +0)"), "{deletion}");
        args.as_object_mut().unwrap().remove("changes_only");
        let full = server.text(tool, args.clone());
        assert!(full.contains("after") && full.contains("fake"));
        args["page"] = json!(1);
        args["changes_only"] = json!(true);
        assert_eq!(server.text(tool, args.clone()), full);
        assert_eq!(server.text(tool, args), full);
    }
    server.stop();
}

#[test]
fn direct_rechecks_only_shorten_fresh_identical_complete_results() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let payload = "stable payload ".repeat(6);
    let source = root.join("sample.rs");
    let code = format!("fn sample() {{\n    // {payload}\n}}\n");
    fs::write(&source, &code).unwrap();
    fs::write(root.join("sample.csv"), "id,qty\n1,3\n2,5\n").unwrap();
    fs::write(root.join("sample.json"), json!({"key":payload}).to_string()).unwrap();
    fs::write(root.join("sample.log"), format!("ERROR {payload}\n")).unwrap();
    for args in [["init", "--quiet"], ["add", "sample.rs"]] {
        assert!(Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .unwrap()
            .status
            .success());
    }
    let mut server = Server::start(root, &[]);
    for (tool, mut args) in [
        ("bykit_read", json!({"path":"sample.rs"})),
        (
            "bykit_symbol",
            json!({"name":"sample","paths":["sample.rs"],"body":true}),
        ),
        (
            "bykit_find",
            json!({"pattern":"stable","paths":["sample.rs"]}),
        ),
        ("bykit_json", json!({"file":"sample.json","query":"key"})),
        ("bykit_sql", json!({"database":"sample.csv","inspect":true})),
        ("bykit_diff", json!({"file":"sample.rs","staged":true})),
        ("bykit_log", json!({"paths":["sample.log"],"match":"ERROR"})),
    ] {
        let mut invalid = args.clone();
        invalid["changes_only"] = json!("true");
        assert_eq!(server.call(tool, invalid)["isError"], true, "{tool}");
        let original = server.text(tool, args.clone());
        assert_eq!(server.text(tool, args.clone()), original, "{tool}");
        args["changes_only"] = json!(true);
        let repeated = server.text(tool, args.clone());
        assert!(
            repeated.starts_with("Unchanged") && repeated.len() < original.len(),
            "{tool}: {repeated}"
        );
        args["changes_only"] = json!(false);
        assert_eq!(server.text(tool, args.clone()), original);
    }
    let args = json!({"changes_only":true,"path":"sample.rs"});
    assert!(server
        .text("bykit_read", args.clone())
        .starts_with("Unchanged"));
    fs::write(&source, code.replace("stable", "newest")).unwrap();
    let updated = server.text("bykit_read", args.clone());
    assert!(updated.contains("newest"), "{updated}");
    fs::remove_file(&source).unwrap();
    for _ in 0..2 {
        assert_eq!(server.call("bykit_read", args.clone())["isError"], true);
    }
    fs::write(&source, code.replace("stable", "newest")).unwrap();
    assert_eq!(server.text("bykit_read", args.clone()), updated);
    let partial =
        json!({"pattern":"newest","paths":["sample.rs","missing.rs"],"changes_only":true});
    for _ in 0..2 {
        let text = server.text("bykit_find", partial.clone());
        assert!(
            text.contains("missing.rs") && text.contains("newest"),
            "{text}"
        );
    }
    server.stop();
    let mut fresh = Server::start(root, &[]);
    assert_eq!(fresh.text("bykit_read", args), updated);
    fresh.stop();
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
fn host_guidance_avoids_a_second_prompt_without_hiding_tools() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("example.json"), r#"{"version":"1.2.3"}"#).unwrap();
    let init = json!({"jsonrpc":"2.0","id":7,"method":"initialize","params":{}});
    let list = json!({"jsonrpc":"2.0","id":8,"method":"tools/list"});
    let mut normal = Server::start(dir.path(), &[("BYKIT_HOST_GUIDED", "0")]);
    let mut baseline = normal.send(init.clone());
    let tools = normal.send(list.clone());
    normal.stop();
    let hint = baseline["result"]
        .as_object_mut()
        .unwrap()
        .remove("instructions")
        .unwrap();
    assert!(hint.as_str().unwrap().contains("bykit_batch"));
    let mut guided = Server::start(dir.path(), &[("BYKIT_HOST_GUIDED", "1")]);
    assert_eq!(guided.send(init.clone()), baseline);
    assert_eq!(guided.send(list), tools);
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 8);
    assert!(guided
        .text(
            "bykit_json",
            json!({"file":"example.json","query":"version"})
        )
        .contains("1.2.3"));
    guided.stop();

    for (mode, tool) in [("--batch-only", "bykit_batch"), ("--browser", "bykit_page")] {
        let mut server =
            Server::start_with_args(dir.path(), &[("BYKIT_HOST_GUIDED", "1")], &[mode]);
        let msg = server.send(init.clone());
        assert!(msg["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains(tool));
        server.stop();
    }
}

#[test]
fn initialize_includes_short_instructions_highlighting_batch() {
    let dir = tempfile::tempdir().unwrap();
    for version in ["2025-11-25", "2024-11-05"] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
            .env_remove("BYKIT_HOST_GUIDED")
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
            instructions.chars().count() <= 218,
            "instructions too long ({} chars): {instructions}",
            instructions.chars().count()
        );
        assert!(instructions.starts_with("Prefer bykit_sql over sqlite3."));
        assert!(!instructions.contains("Loaded:"));
        for hint in [
            "Deferred? bykit CLI.",
            "Search: bykit find PAT PATH",
            "bykit_batch for independent reads + SQL profile",
            "when sole tool",
            "bykit_symbol",
            "bykit_json",
            "bykit_sql",
            "bykit_diff",
            "bykit_find",
            "bykit_read",
            "bykit_log",
        ] {
            assert!(
                instructions.contains(hint),
                "{hint} missing: {instructions}"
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
fn range_reads_keep_page_hints_only_when_rendered() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("demo.ts"),
        "export function demo() {\r\n  const x = 4;\r\n  return x;\r\n}\r\n",
    )
    .unwrap();
    let expected = "1: export function demo() {\n2:   const x = 4;";
    let mut server = Server::start(dir.path(), &[]);
    let args = json!({"path":"demo.ts","lines":"1:2"});
    assert_eq!(server.text("bykit_read", args.clone()), expected);
    let batch = server.text(
        "bykit_batch",
        json!({"requests":[
            {"cmd":"read","path":"demo.ts","lines":"1:2"},
            {"cmd":"read","path":"demo.ts","lines":"3:8","line_numbers":false}
        ]}),
    );
    assert_eq!(
        batch.trim_end(),
        format!("=== [1] read demo.ts ===\n{expected}\n=== [2] read demo.ts ===\n  return x;\n}}")
    );
    server.stop();

    let mut paged = Server::start_with_args(dir.path(), &[], &["--budget", "300"]);
    assert_eq!(paged.text("bykit_read", args), expected);
    assert_eq!(
        paged.text(
            "bykit_read",
            json!({"path":"demo.ts","lines":"1:2","page":1})
        ),
        format!("{expected}\nlines 1-2 of 4 · demo continues to line 4")
    );
    paged.stop();
}

#[test]
fn range_reads_preserve_empty_lines_encodings_and_past_end_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let body = "ilk\r\n\r\nüç\r\r\nson\r";
    fs::write(dir.path().join("utf8.txt"), format!("\u{feff}{body}")).unwrap();
    let wide: Vec<u8> = std::iter::once(0xfeffu16)
        .chain(body.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    fs::write(dir.path().join("wide.txt"), wide).unwrap();
    fs::write(dir.path().join("empty.txt"), "").unwrap();
    fs::write(dir.path().join("invalid.txt"), b"valid\n\xff").unwrap();
    let mut server = Server::start(dir.path(), &[]);
    for path in ["utf8.txt", "wide.txt"] {
        for (lines, expected) in [
            ("2:2", "2: "),
            ("2:20", "2: \n3: üç\n4: son\r"),
            ("5:6", "0 lines: 5-6 is past the end (the file has 4 lines)"),
        ] {
            assert_eq!(
                server.text("bykit_read", json!({"path":path,"lines":lines})),
                expected
            );
        }
    }
    assert_eq!(
        server.text("bykit_read", json!({"path":"empty.txt","lines":"1:1"})),
        "0 lines"
    );
    // Validate the whole input, even when the requested prefix is valid.
    assert_eq!(
        server.call("bykit_read", json!({"path":"invalid.txt","lines":"1:1"}))["isError"],
        true
    );
    server.stop();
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
    // A declaration read without `line_numbers` is compact: its range once, then source.
    assert_eq!(
        server.text("bykit_read", json!({"path":"test.py","symbol":"run"})),
        "1:2\ndef run():\n    pass"
    );
    assert_eq!(
        server.text(
            "bykit_read",
            json!({"path":"test.py","at":2,"line_numbers":true})
        ),
        "1: def run():\n2:     pass"
    );
    let items = server.text(
        "bykit_batch",
        json!({"requests":[
            {"cmd":"read","path":"test.py","symbol":"run"},
            {"cmd":"read","path":"test.py","at":2}
        ]}),
    );
    assert_eq!(
        items.trim_end(),
        concat!(
            "=== [1] read test.py ===\n1:2\ndef run():\n    pass\n",
            "=== [2] read test.py ===\n1:2\ndef run():\n    pass"
        )
    );
}

#[test]
fn one_batch_reads_a_known_file_and_sqlite_schema_in_both_modes() {
    use libsqlite3_sys as ffi;
    use std::{ffi::CString, ptr};

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("report.sql"), "SELECT title FROM notes;\n").unwrap();
    let path = CString::new(root.join("app.db").to_string_lossy().as_bytes()).unwrap();
    let mut db = ptr::null_mut();
    // SAFETY: both C strings live through the calls and the fixture handle closes before MCP starts.
    unsafe {
        assert_eq!(ffi::sqlite3_open(path.as_ptr(), &mut db), ffi::SQLITE_OK);
        let code = ffi::sqlite3_exec(
            db,
            c"CREATE TABLE notes(title TEXT); CREATE TABLE tags(label TEXT);".as_ptr(),
            None,
            ptr::null_mut(),
            ptr::null_mut(),
        );
        ffi::sqlite3_close(db);
        assert_eq!(code, ffi::SQLITE_OK);
    }

    for args in [&[][..], &["--batch-only"][..]] {
        let mut server = Server::start_with_args(root, &[], args);
        for table in [None, Some("notes")] {
            let mut schema = json!({"cmd":"sql","database":"app.db","schema":true});
            if let Some(name) = table {
                schema["query"] = json!(name);
            }
            let text = server.text(
                "bykit_batch",
                json!({"requests":[{"cmd":"read","path":"report.sql"}, schema]}),
            );
            let (file, ddl) = text.split_once("=== [2] sql app.db ===").unwrap();
            assert!(file.contains("=== [1] read report.sql ==="), "{text}");
            assert!(file.contains("SELECT title FROM notes;"), "{text}");
            assert!(ddl.contains("CREATE TABLE notes(title TEXT);"), "{text}");
            assert_eq!(ddl.contains("CREATE TABLE tags"), table.is_none(), "{text}");
        }
        server.stop();
    }
}

#[test]
fn sql_totals_guidance_keeps_explicit_detail_queries_intact() {
    let dir = tempfile::tempdir().unwrap();
    let mut csv = String::from("id,amount\n");
    for id in 1..=302 {
        csv.push_str(&format!("{id},10\n"));
    }
    fs::write(dir.path().join("sales.csv"), csv).unwrap();
    let mut server = Server::start(dir.path(), &[]);
    let totals = server.text(
        "bykit_sql",
        json!({"database":"sales.csv","query":"SELECT COUNT(*) AS n, SUM(amount) AS total FROM data"}),
    );
    assert_eq!(totals.trim_end(), "n\ttotal\n302\t3020\n1 row");
    let details = server.text(
        "bykit_sql",
        json!({"database":"sales.csv","query":"SELECT id, amount FROM data ORDER BY CAST(id AS INTEGER)"}),
    );
    let mut lines = details.lines();
    assert_eq!(lines.next(), Some("id\tamount"));
    for id in 1..=302 {
        assert_eq!(lines.next().unwrap(), format!("{id}\t10"));
    }
    assert_eq!(lines.next(), Some("302 rows"));
    assert_eq!(lines.next(), None);
    server.stop();
}

#[test]
fn sql_inspection_combines_schema_and_isolates_invalid_tables() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("items.csv"),
        "name,qty\nwidget,3\ngadget,5\n",
    )
    .unwrap();
    let mut server = Server::start(dir.path(), &[]);
    let direct = server.text("bykit_sql", json!({"database":"items.csv","inspect":true}));
    let profile = server.text("bykit_sql", json!({"database":"items.csv","profile":true}));
    assert_eq!(profile.trim(), "data (all 2 rows)\nname text\nqty text");
    assert!(
        direct.contains("2 rows") && direct.contains("distinct") && direct.contains("qty"),
        "{direct}"
    );
    let scoped = server.text(
        "bykit_sql",
        json!({"path":"items.csv","inspect":true,"query":"data"}),
    );
    assert_eq!(scoped, direct);
    let combined = server.text(
        "bykit_sql",
        json!({"database":"items.csv","inspect":true,"schema":true}),
    );
    assert!(
        combined.starts_with("CREATE TABLE") && combined.ends_with(&direct),
        "{combined}"
    );
    server.stop();
    for args in [&[][..], &["--batch-only"][..]] {
        let mut server = Server::start_with_args(dir.path(), &[], args);
        let plan = json!({"changes_only":true,"requests":[
            {"cmd":"sql","path":"items.csv","inspect":true,"query":"data"},
            {"cmd":"sql","path":"items.csv","profile":true,"query":"data"},
            {"cmd":"sql","database":"items.csv","profile":true,"schema":true},
            {"cmd":"sql","database":"items.csv","inspect":true,"schema":true},
            {"cmd":"sql","database":"items.csv","inspect":true,"query":"missing"},
            {"cmd":"sql","path":"items.csv","query":"SELECT sum(qty) AS total FROM data"}
        ]});
        for _ in 0..2 {
            let text = server.text("bykit_batch", plan.clone());
            assert!(
                text.contains(direct.trim_end())
                    && text.contains(profile.trim_end())
                    && text.contains("use profile alone")
                    && text.contains("CREATE TABLE")
                    && text.contains("no matching ordinary table")
                    && text.contains("total\n8"),
                "{text}"
            );
        }
        server.stop();
    }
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
        json!([
            "read", "symbol", "json", "find", "sql", "log", "diff", "refs", "impact", "inspect"
        ])
    );
    for field in [
        "database", "query", "schema", "inspect", "profile", "timeout", "paths", "match", "cwd",
        "file", "staged", "base", "depth", "imports",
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

fn dir_to_file_uri(dir: &Path) -> String {
    let canonical = fs::canonicalize(dir).unwrap();
    let raw = canonical.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let normalized = stripped.replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

/// Antigravity shows the model nothing of an answer over about 10,000 characters.
#[test]
fn antigravity_gets_pages_it_can_show_and_other_clients_keep_whole_answers() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let home = root.to_str().unwrap();
    let envs = [("APPDATA", home), ("XDG_CONFIG_HOME", home), ("HOME", home)];
    let line = |file: usize, n: usize| format!("needle {file:02} {n:03} {}", "x".repeat(60));
    for file in 0..5 {
        let text: Vec<_> = (0..60).map(|n| line(file, n)).collect();
        fs::write(root.join(format!("part{file}.txt")), text.join("\n")).unwrap();
    }
    let find = json!({"cmd": "find", "pattern": "needle", "paths": ["."]});
    let batch = json!({"requests": [{"cmd": "read", "path": "part0.txt", "lines": "1:2"}, find]});
    let start = |client: &str, args: &[&str]| {
        let mut server = Server::start_with_args(root, &envs, args);
        server.send(json!({"jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": {"clientInfo": {"name": client, "version": "1"}}}));
        server
    };

    let mut server = start("antigravity-client", &[]);
    let first = server.text("bykit_batch", batch.clone());
    assert!(first.chars().count() <= 8_000, "{}", first.len());
    assert!(first.contains(&line(0, 0)), "{first}");
    let pages: usize = first
        .rsplit_once("page 1/")
        .and_then(|(_, rest)| rest.split(' ').next()?.parse().ok())
        .unwrap();
    let mut all = first;
    for page in 2..=pages {
        let mut next = batch.clone();
        next["page"] = json!(page);
        let text = server.text("bykit_batch", next);
        assert!(text.chars().count() <= 8_000, "{}", text.len());
        all.push_str(&text);
    }
    for file in 0..5 {
        for n in 0..60 {
            assert!(all.contains(&line(file, n)), "part{file} line {n}");
        }
    }
    // A short answer stays as it is.
    let short = server.text("bykit_read", json!({"path": "part1.txt", "lines": "1:3"}));
    assert!(!short.contains("page 1/"), "{short}");
    server.stop();

    let mut server = start("codex-mcp-client", &[]);
    let whole = server.text("bykit_batch", batch.clone());
    assert!(whole.contains(&line(4, 59)) && !whole.contains("page 1/"));
    server.stop();

    // A size the user asked for wins.
    let mut server = start("antigravity-client", &["--budget", "200000"]);
    let whole = server.text("bykit_batch", batch);
    assert!(whole.contains(&line(4, 59)) && !whole.contains("page 1/"));
    server.stop();
}

#[test]
fn a_bare_star_lists_files_without_the_files_flag() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(root.join("src/a.js"), "2 * 3\n").unwrap();
    fs::write(root.join("src/b.js"), "").unwrap();
    let home = root.to_str().unwrap();
    let mut server = Server::start(root, &[("APPDATA", home), ("XDG_CONFIG_HOME", home)]);
    for pattern in ["*", "**", "**/*"] {
        let direct = server.text("bykit_find", json!({"pattern": pattern, "paths": ["src"]}));
        assert_eq!(direct, "src/a.js\nsrc/b.js", "{pattern}");
        let batch = server.text(
            "bykit_batch",
            json!({"requests": [{"cmd": "find", "pattern": pattern, "paths": ["src"]}]}),
        );
        assert!(batch.contains("src/a.js\nsrc/b.js"), "{batch}");
    }
    // A literal star is still a search in the text.
    let literal = json!({"pattern": "*", "paths": ["src"], "literal": true});
    let literal = server.text("bykit_find", literal);
    assert!(
        literal.contains("2 * 3") && !literal.contains("b.js"),
        "{literal}"
    );
    server.stop();
}

#[test]
fn requests_for_a_file_list_get_one() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src/deep")).unwrap();
    let body = "const value = 'a line of source text';\n".repeat(100);
    for name in ["a", "b", "c", "d", "e", "f", "g", "h"] {
        fs::write(root.join(format!("src/{name}.js")), &body).unwrap();
    }
    fs::write(root.join("src/deep/one.js"), "function one() {}\n").unwrap();
    fs::write(root.join("notes.md"), "# Notes\nshort\n").unwrap();
    let list = "src/ a.js b.js c.js d.js e.js f.js g.js h.js\nsrc/deep/one.js";
    let mut server = Server::start(root, &[]);

    // A pattern that matches every line of many files is a wish to see the files.
    let all = server.text("bykit_find", json!({"pattern": ".", "paths": ["src"]}));
    let (note, files) = all.split_once('\n').unwrap();
    assert!(note.starts_with("`.` matches every line"), "{note}");
    assert_eq!(files, list);
    // A small result stays what was asked for, and so do other searches.
    let small = server.text("bykit_find", json!({"pattern": ".", "paths": ["notes.md"]}));
    assert_eq!(small, "notes.md\n1: # Notes\n2: short");
    let search = server.text("bykit_find", json!({"pattern": "source", "paths": ["src"]}));
    assert!(!search.contains("matches every line"), "{search}");

    // No pattern, and the CLI command `inspect`.
    assert_eq!(server.text("bykit_find", json!({"paths": ["src"]})), list);
    let batch = |requests: Value| json!({ "requests": requests });
    let text = server.text(
        "bykit_batch",
        batch(
            json!([{"cmd": "find", "paths": ["src/**/*"]}, {"cmd": "inspect", "path": "src"},
            {"cmd": "inspect", "path": "src/deep/one.js"}, {"cmd": "inspect"}]),
        ),
    );
    assert_eq!(text.matches(list).count(), 3, "{text}");
    assert!(text.contains("1: function one()"), "{text}");
    assert!(text.contains("notes.md"), "{text}");
    // A name gives its declaration and callers. A field of another command fails that item only.
    let named = server.text(
        "bykit_batch",
        batch(
            json!([{"cmd": "inspect", "name": "one"}, {"cmd": "inspect", "symbol": "one", "path": "src"},
            {"cmd": "inspect", "path": "src", "depth": 2}]),
        ),
    );
    assert!(named.contains("src/deep/one.js:1"), "{named}");
    assert!(
        named.contains("=== [2] impact one ===\nIdentical output"),
        "{named}"
    );
    assert!(named.contains("=== [3] find * ===\nerror: "), "{named}");
    let unknown = batch(json!([{"cmd": "inspect", "path": "src", "extra": 1}]));
    let unknown = server.call("bykit_batch", unknown);
    assert_eq!(unknown["isError"], true);
    assert!(
        unknown.to_string().contains("unknown field `extra`"),
        "{unknown}"
    );
    // An edit is refused with the way to do it.
    let edit = batch(json!([{"cmd": "replace", "path": "notes.md", "pattern": "short"}]));
    let edit = server.call("bykit_batch", edit);
    assert_eq!(edit["isError"], true);
    let edit = edit["content"][0]["text"].as_str().unwrap();
    assert!(
        edit.contains("only reads") && edit.contains("bykit replace OLD NEW"),
        "{edit}"
    );

    // One path per line on request, and when a name has a space.
    let full = json!({"pattern": "*", "files": true, "full": true, "paths": ["src"]});
    assert!(server
        .text("bykit_find", full)
        .starts_with("src/a.js\nsrc/b.js\n"));
    fs::write(root.join("src/two words.js"), "").unwrap();
    let spaced = server.text("bykit_find", json!({"paths": ["src"]}));
    assert!(spaced.contains("src/a.js\nsrc/b.js\n"), "{spaced}");
    server.stop();
}

/// The paths of a list line: `folder/ name name`, or one path.
fn listed_paths(line: &str) -> Vec<String> {
    match line.split_once("/ ") {
        Some((folder, names)) => names
            .split(' ')
            .map(|name| format!("{folder}/{name}"))
            .collect(),
        None => vec![line.to_owned()],
    }
}

#[test]
fn large_file_listings_paginate_deterministically_and_keep_batch_siblings_visible() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let home = root.to_str().unwrap();
    let envs = [("APPDATA", home), ("XDG_CONFIG_HOME", home), ("HOME", home)];
    let mut expected = Vec::new();
    for bucket in 0..6 {
        let sub = root.join(format!(".artifacts/scratch/bucket_{bucket:02}"));
        fs::create_dir_all(&sub).unwrap();
        for item in 0..100 {
            let name = format!("snapshot_payload_record_{bucket:02}_{item:03}.json");
            fs::write(sub.join(&name), "").unwrap();
            expected.push(format!(".artifacts/scratch/bucket_{bucket:02}/{name}"));
        }
    }
    fs::write(root.join("sentinel.txt"), "SENTINEL_VISIBLE\n").unwrap();
    expected.push("sentinel.txt".into());
    expected.sort();

    let mut server = Server::start(root, &envs);

    // 1. Standalone bykit_find paginates deterministically with directory breakdown + full recovery.
    let page1 = server.text("bykit_find", json!({"pattern": "*", "files": true}));
    assert!(page1.chars().count() <= 8_200, "page1 len {}", page1.len());
    assert!(page1.contains(".artifacts/scratch/"), "{page1}");
    assert!(page1.contains("page 1/"), "{page1}");
    assert!(page1.contains("next: page 2"), "{page1}");
    assert!(page1.contains("full:true"), "{page1}");

    let total_pages: usize = page1
        .lines()
        .last()
        .unwrap()
        .split("page 1/")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(total_pages >= 3, "expected >=3 pages, got {total_pages}");

    let mut recovered = Vec::new();
    for p in 1..=total_pages {
        let page = server.text(
            "bykit_find",
            json!({"pattern": "*", "files": true, "page": p}),
        );
        let lines: Vec<&str> = page.lines().collect();
        let footer = *lines.last().unwrap();
        assert!(
            footer.starts_with(&format!("page {p}/{total_pages}")),
            "{footer}"
        );
        let start_idx = if p == 1 {
            lines
                .iter()
                .position(|l| l.is_empty())
                .map(|i| i + 1)
                .unwrap_or(0)
        } else {
            0
        };
        for &line in &lines[start_idx..lines.len() - 1] {
            recovered.extend(listed_paths(line));
        }
    }
    assert_eq!(recovered.len(), expected.len());
    assert_eq!(recovered, expected);

    // Explicit full:true returns every path verbatim.
    let full = server.text(
        "bykit_find",
        json!({"pattern": "*", "files": true, "full": true}),
    );
    let full_lines: Vec<String> = full.lines().map(str::to_owned).collect();
    assert_eq!(full_lines, expected);

    // Out-of-range page and full+page conflict return clean tool errors.
    assert_eq!(
        server.call(
            "bykit_find",
            json!({"pattern": "*", "files": true, "page": total_pages + 1})
        )["isError"],
        true
    );
    assert_eq!(
        server.call(
            "bykit_find",
            json!({"pattern": "*", "files": true, "full": true, "page": 2})
        )["isError"],
        true
    );

    // 2. Multi-item batch paginates the file list WITHOUT hiding later batch items.
    let batch = server.text(
        "bykit_batch",
        json!({"requests": [
            {"cmd": "find", "pattern": "*", "files": true},
            {"cmd": "read", "path": "sentinel.txt"}
        ]}),
    );
    assert!(batch.contains("=== [1] find * ==="), "{batch}");
    assert!(
        batch.contains("next: set page:2 on this find request"),
        "{batch}"
    );
    assert!(
        batch.contains("=== [2] read sentinel.txt ===\nSENTINEL_VISIBLE"),
        "later item hidden: {batch}"
    );

    // Per-item page on batch find recovers every path deterministically.
    let mut batch_recovered = Vec::new();
    for p in 1..=total_pages {
        let text = server.text(
            "bykit_batch",
            json!({"requests": [{"cmd": "find", "pattern": "*", "files": true, "page": p}]}),
        );
        let lines: Vec<&str> = text.lines().collect();
        let start_idx = if p == 1 {
            lines
                .iter()
                .position(|l| l.is_empty())
                .map(|i| i + 1)
                .unwrap_or(1)
        } else {
            1
        };
        for &line in &lines[start_idx..lines.len() - 1] {
            batch_recovered.extend(listed_paths(line));
        }
    }
    assert_eq!(batch_recovered, expected);

    // Top-level page works for a single-item batch file listing too.
    let single_batch_p2 = server.text(
        "bykit_batch",
        json!({"requests": [{"cmd": "find", "pattern": "*", "files": true}], "page": 2}),
    );
    assert!(single_batch_p2.contains("page 2/"), "{single_batch_p2}");

    // Batch find with explicit full:true returns all paths.
    let batch_full = server.text(
        "bykit_batch",
        json!({"requests": [{"cmd": "find", "pattern": "*", "files": true, "full": true}]}),
    );
    assert!(
        batch_full.contains("snapshot_payload_record_05_099.json")
            && batch_full.contains("601 files"),
        "{batch_full}"
    );
    server.stop();
}

#[test]
fn filename_hint_only_on_a_clean_content_miss_in_the_filtered_walk() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut server = Server::start(root, &[]);
    fs::create_dir(root.join("app")).unwrap();
    fs::write(root.join("app/settings.json"), "{}").unwrap();
    fs::write(root.join(".gitignore"), "ignored.json\n").unwrap();
    fs::write(root.join("ignored.json"), "{}").unwrap();
    let args = json!({"pattern":"settings.json","files":true,"glob":["*settings*.json"]});
    let hint = server.text("bykit_find", args.clone());
    assert!(
        hint.contains("no matches in content") && hint.contains("app/settings.json"),
        "{hint}"
    );
    let mut item = args.clone();
    item["cmd"] = json!("find");
    let batch = server.text("bykit_batch", json!({"requests":[item]}));
    assert!(
        batch.contains(&hint) && batch.contains("0 files"),
        "{batch}"
    );
    for miss in [
        json!({"pattern":"ignored.json","files":true,"glob":["*.json"]}),
        json!({"pattern":"settings.json","files":true,"glob":["*.rs"]}),
        json!({"pattern":"settings.json","files":true,"literal":true}),
    ] {
        let text = server.text("bykit_find", miss);
        assert!(
            text.contains("no matches") && !text.contains(".json"),
            "{text}"
        );
    }
    fs::write(root.join("other-settings.json"), "settingsXjson").unwrap();
    assert_eq!(server.text("bykit_find", args), "other-settings.json");
}

#[test]
fn files_true_auto_recognizes_globs_without_breaking_regex_literal_globs_or_ignore() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let home = root.to_str().unwrap();
    let envs = [("APPDATA", home), ("XDG_CONFIG_HOME", home), ("HOME", home)];
    fs::create_dir_all(root.join("apps/web")).unwrap();
    fs::write(root.join(".gitignore"), "apps/web/ignored_sample.ts\n").unwrap();
    fs::write(
        root.join("apps/web/sample_view.ts"),
        "export const a = 1;\n",
    )
    .unwrap();
    fs::write(root.join("apps/web/empty_sample.ts"), "").unwrap();
    fs::write(root.join("apps/web/ignored_sample.ts"), "ignored\n").unwrap();
    fs::write(
        root.join("apps/web/user-relation.ts"),
        "export const r = 1;\n",
    )
    .unwrap();
    fs::write(
        root.join("apps/web/user-relationship.tsx"),
        "export const rs = 1;\n",
    )
    .unwrap();
    fs::write(root.join("apps/web/relation.md"), "# relation docs\n").unwrap();
    fs::write(
        root.join("apps/web/star_content.ts"),
        "const s = 'a *sample* b';\n",
    )
    .unwrap();
    fs::write(root.join("apps/web/unrelated.ts"), "export const u = 1;\n").unwrap();

    let mut server = Server::start(root, &envs);

    // Standalone and batch auto-glob matching for *sample*, *relation*, *relationship*.
    for (pattern, must_have, must_not) in [
        (
            "*sample*",
            &["sample_view.ts", "empty_sample.ts"][..],
            &["ignored_sample.ts", "unrelated.ts", "star_content.ts"][..],
        ),
        (
            "*relation*",
            &["user-relation.ts", "user-relationship.tsx", "relation.md"][..],
            &["sample_view.ts", "unrelated.ts"][..],
        ),
        (
            "*relationship*",
            &["user-relationship.tsx"][..],
            &["user-relation.ts", "relation.md"][..],
        ),
    ] {
        let single = server.text(
            "bykit_find",
            json!({"pattern": pattern, "files": true, "paths": ["apps/web"]}),
        );
        let batch = server.text(
            "bykit_batch",
            json!({"requests": [{"cmd": "find", "pattern": pattern, "files": true, "paths": ["apps/web"]}]}),
        );
        for out in [&single, &batch] {
            for hit in must_have {
                assert!(out.contains(hit), "{pattern} missing {hit}: {out}");
            }
            for miss in must_not {
                assert!(!out.contains(miss), "{pattern} unexpected {miss}: {out}");
            }
        }
    }

    // Combined with existing glob array (intersection AND, plus !exclusions).
    let intersected = server.text(
        "bykit_find",
        json!({"pattern": "*sample*", "files": true, "glob": ["*.ts", "!*empty*"]}),
    );
    assert!(
        intersected.contains("sample_view.ts")
            && !intersected.contains("empty_sample.ts")
            && !intersected.contains("unrelated.ts")
            && !intersected.contains("ignored_sample.ts"),
        "{intersected}"
    );
    let batch_intersected = server.text(
        "bykit_batch",
        json!({"requests": [{"cmd": "find", "pattern": "*relation*", "files": true, "glob": ["*.ts"]}]}),
    );
    assert!(
        batch_intersected.contains("user-relation.ts")
            && !batch_intersected.contains("relation.md")
            && !batch_intersected.contains("user-relationship.tsx")
            && !batch_intersected.contains("unrelated.ts"),
        "{batch_intersected}"
    );

    // Valid regex content search with files:true still searches file contents.
    let regex_search = server.text(
        "bykit_find",
        json!({"pattern": "a .* b", "files": true, "paths": ["apps/web"]}),
    );
    assert!(
        regex_search.contains("star_content.ts") && !regex_search.contains("sample_view.ts"),
        "{regex_search}"
    );

    // Literal / fixed star still searches file contents (not filenames).
    let lit_single = server.text(
        "bykit_find",
        json!({"pattern": "*sample*", "files": true, "literal": true, "paths": ["apps/web"]}),
    );
    let lit_batch = server.text(
        "bykit_batch",
        json!({"requests": [{"cmd": "find", "pattern": "*sample*", "files": true, "fixed": true, "paths": ["apps/web"]}]}),
    );
    for out in [&lit_single, &lit_batch] {
        assert!(
            out.contains("star_content.ts")
                && !out.contains("sample_view.ts")
                && !out.contains("empty_sample.ts"),
            "{out}"
        );
    }

    // Broken regex (lookaround / invalid quantifier / unclosed group) still returns a regex error, not a glob.
    for broken in ["(?!foo)bar", "*+b", "(*foo)"] {
        let err = server.call("bykit_find", json!({"pattern": broken, "files": true}));
        assert_eq!(err["isError"], true, "{broken}: {err}");
    }
    // Without files:true, *sample* is still a regex error.
    assert_eq!(
        server.call("bykit_find", json!({"pattern": "*sample*"}))["isError"],
        true
    );

    // Absolute directory containing "sample" in its parent path does not falsely match unrelated files.
    let abs_sample_dir = root.join("my_sample_workspace");
    fs::create_dir_all(&abs_sample_dir).unwrap();
    fs::write(abs_sample_dir.join("other.ts"), "x\n").unwrap();
    fs::write(abs_sample_dir.join("real_sample.ts"), "x\n").unwrap();
    let abs_out = server.text(
        "bykit_find",
        json!({"pattern": "*sample*", "files": true, "paths": [abs_sample_dir]}),
    );
    assert!(
        abs_out.contains("real_sample.ts") && !abs_out.contains("other.ts"),
        "{abs_out}"
    );
    server.stop();
}

#[test]
fn mcp_working_directory_respects_cwd_priority_roots_worktrees_and_safe_diagnostics() {
    let base = tempfile::tempdir().unwrap();
    let launch_dir = base.path().join("launch_home");
    let clinic_main = base.path().join("clinic_main");
    let clinic_wt = base.path().join("clinic_worktree");
    fs::create_dir_all(&launch_dir).unwrap();
    fs::create_dir_all(clinic_main.join("apps/web")).unwrap();
    fs::create_dir_all(clinic_wt.join("apps/web")).unwrap();
    fs::write(clinic_main.join("apps/web/page.tsx"), "main checkout\n").unwrap();
    fs::write(clinic_wt.join("apps/web/page.tsx"), "worktree checkout\n").unwrap();

    // 1. Launched from launch_dir, client advertises roots -> binds clinic_main, then switches to worktree.
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .arg("mcp")
        .current_dir(&launch_dir)
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_CWD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let read_msg = |output: &mut BufReader<ChildStdout>| -> Value {
        let mut line = String::new();
        assert_ne!(output.read_line(&mut line).unwrap(), 0);
        serde_json::from_str(&line).unwrap()
    };

    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {"roots": {"listChanged": true}},
                "clientInfo": {"name": "antigravity-ide", "version": "2"}
            }
        })
    )
    .unwrap();
    let init_reply = read_msg(&mut output);
    assert_eq!(init_reply["id"], 1);

    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .unwrap();
    let roots_req = read_msg(&mut output);
    assert_eq!(roots_req["method"], "roots/list");
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": roots_req["id"],
            "result": {"roots": [{"uri": dir_to_file_uri(&clinic_main), "name": "clinic"}]}
        })
    )
    .unwrap();

    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "bykit_batch", "arguments": {"requests": [{"cmd": "read", "path": "apps/web/page.tsx"}]}}
        })
    )
    .unwrap();
    let main_reply = read_msg(&mut output);
    assert_eq!(main_reply["result"]["isError"], false, "{main_reply}");
    assert!(
        main_reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("main checkout"),
        "{main_reply}"
    );

    // Switch to worktree via notifications/roots/list_changed.
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"})
    )
    .unwrap();
    let roots_req2 = read_msg(&mut output);
    assert_eq!(roots_req2["method"], "roots/list");
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": roots_req2["id"],
            "result": {"roots": [{"uri": dir_to_file_uri(&clinic_wt), "name": "clinic-wt"}]}
        })
    )
    .unwrap();

    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let wt_reply = read_msg(&mut output);
    assert_eq!(wt_reply["result"]["isError"], false, "{wt_reply}");
    assert!(
        wt_reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("worktree checkout"),
        "{wt_reply}"
    );
    drop(input);
    assert!(child.wait().unwrap().success());

    // 2. --cwd takes strict priority over BYKIT_CWD and MCP roots.
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["mcp", "--cwd"])
        .arg(&clinic_main)
        .current_dir(&launch_dir)
        .env("BYKIT_STATS", "off")
        .env("BYKIT_CWD", &clinic_wt)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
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
                "protocolVersion": "2025-11-25",
                "capabilities": {"roots": {"listChanged": true}},
                "rootUri": dir_to_file_uri(&clinic_wt)
            }
        })
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    drop(input);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let replies: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    // Server did NOT send roots/list because --cwd locked it.
    assert_eq!(replies.len(), 2, "{replies:?}");
    assert!(
        replies[1]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("main checkout"),
        "{replies:?}"
    );

    // 3. BYKIT_CWD works when --cwd is omitted; invalid BYKIT_CWD fails cleanly on stderr.
    let mut env_server = Server::start(&launch_dir, &[("BYKIT_CWD", clinic_wt.to_str().unwrap())]);
    assert!(env_server
        .text("bykit_read", json!({"path": "apps/web/page.tsx"}))
        .contains("worktree checkout"));
    env_server.stop();

    let bad_env = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .arg("mcp")
        .current_dir(&launch_dir)
        .env("BYKIT_STATS", "off")
        .env("BYKIT_CWD", base.path().join("missing_dir"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!bad_env.status.success());
    assert!(bad_env.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&bad_env.stderr).contains("BYKIT_CWD"),
        "{bad_env:?}"
    );

    // 4. Ambiguous multi-root workspace NEVER guesses; returns safe diagnostic and allows absolute paths.
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .arg("mcp")
        .current_dir(&launch_dir)
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_CWD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {"capabilities": {"roots": {}}}
        })
    )
    .unwrap();
    let _ = read_msg(&mut output);
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .unwrap();
    let roots_req = read_msg(&mut output);
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": roots_req["id"],
            "result": {"roots": [
                {"uri": dir_to_file_uri(&clinic_main)},
                {"uri": dir_to_file_uri(&clinic_wt)}
            ]}
        })
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let ambig = read_msg(&mut output);
    assert_eq!(ambig["result"]["isError"], true, "{ambig}");
    let ambig_text = ambig["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        ambig_text.contains("cannot resolve relative path")
            && ambig_text.contains("2 workspace roots"),
        "{ambig_text}"
    );
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": clinic_main.join("apps/web/page.tsx")}}
        })
    )
    .unwrap();
    let abs_ok = read_msg(&mut output);
    assert_eq!(abs_ok["result"]["isError"], false, "{abs_ok}");
    assert!(abs_ok["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("main checkout"));
    drop(input);
    assert!(child.wait().unwrap().success());

    // 5. Unbound launch dir reports safe `; looked in` + cwd guidance across tools and batch.
    let mut unbound = Server::start(&launch_dir, &[]);
    for (tool, args) in [
        ("bykit_read", json!({"path": "apps/web/page.tsx"})),
        ("bykit_json", json!({"file": "apps/web/package.json"})),
        ("bykit_sql", json!({"database": "apps/web/data.csv"})),
        ("bykit_log", json!({"paths": ["apps/web/app.log"]})),
    ] {
        let res = unbound.call(tool, args);
        assert_eq!(res["isError"], true, "{tool}: {res}");
        let msg = res["content"][0]["text"].as_str().unwrap();
        assert!(
            msg.contains("; looked in ") && msg.contains("--cwd"),
            "{tool}: {msg}"
        );
    }
    let batch_err = unbound.text(
        "bykit_batch",
        json!({"requests": [{"cmd": "read", "path": "apps/web/page.tsx"}]}),
    );
    assert!(
        batch_err.contains("; looked in ") && batch_err.contains("--cwd"),
        "{batch_err}"
    );
    unbound.stop();
}

#[test]
fn paired_reads_that_fit_one_source_read_preserve_both_bodies() {
    let dir = tempfile::tempdir().unwrap();
    let mut server = Server::start(dir.path(), &[]);
    let mut requests = Vec::new();
    let mut direct = Vec::new();
    for index in 0..2 {
        let path = format!("pair_{index}.rs");
        let source = format!(
            "fn first_{index}() {{\n{}}}\nfn second_{index}() {{\n    // body_{index}\n}}\n",
            "    let _x = 1;\n".repeat(400)
        );
        fs::write(dir.path().join(&path), source).unwrap();
        direct.push(server.text("bykit_read", json!({"path":path})));
        requests.push(json!({"cmd":"read","path":path}));
    }
    let size = direct.iter().map(String::len).sum::<usize>();
    assert!((12_001..=16_000).contains(&size), "{size}");
    let paired = server.text("bykit_batch", json!({"requests":requests}));
    for (index, text) in direct.iter().enumerate() {
        assert!(text.contains(&format!("body_{index}")));
        assert!(paired.contains(text.trim_end()));
    }
    server.stop();
}

#[test]
fn batch_compactness_and_empty_changes_only_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let home = root.to_str().unwrap();
    let envs = [("APPDATA", home), ("XDG_CONFIG_HOME", home), ("HOME", home)];

    // 4 medium code files (~5,000 chars each = ~20,000 chars total): previously exceeded client
    // inline windows without triggering the old 32k bulk threshold.
    let mut full_reqs = Vec::new();
    let mut unscoped_reqs = Vec::new();
    for n in 0..4 {
        let path = format!("service_{n}.rs");
        let body = format!(
            "pub fn init_{n}() {{\n{}}}\npub fn handle_{n}() {{\n    // marker_{n}\n}}\n",
            "    let _pad = 1;\n".repeat(280)
        );
        fs::write(root.join(&path), &body).unwrap();
        full_reqs.push(json!({"cmd": "read", "path": &path, "full": true}));
        unscoped_reqs.push(json!({"cmd": "read", "path": &path}));
    }
    let mut server = Server::start(root, &envs);
    let full_batch = server.text("bykit_batch", json!({"requests": full_reqs}));
    let compact_batch = server.text("bykit_batch", json!({"requests": unscoped_reqs}));
    assert!(full_batch.len() > 19_000, "full len {}", full_batch.len());
    assert!(
        compact_batch.len() < full_batch.len() / 5,
        "compact {} vs full {}",
        compact_batch.len(),
        full_batch.len()
    );
    assert_eq!(compact_batch.matches("Source outline").count(), 4);

    // Explicit full:true and explicit line range stay verbatim inside a large mixed batch.
    let mixed = server.text(
        "bykit_batch",
        json!({"requests": [
            {"cmd": "read", "path": "service_0.rs"},
            {"cmd": "read", "path": "service_3.rs"},
            {"cmd": "read", "path": "service_1.rs", "full": true},
            {"cmd": "read", "path": "service_2.rs", "lines": "282:285"}
        ]}),
    );
    assert_eq!(mixed.matches("Source outline").count(), 2, "{mixed}");
    assert_eq!(mixed.matches("let _pad = 1;").count(), 280);
    assert!(mixed.contains("marker_2"), "{mixed}");

    // Empty requests + changes_only:true gives actionable recovery guidance.
    let empty_changes = server.call("bykit_batch", json!({"requests": [], "changes_only": true}));
    assert_eq!(empty_changes["isError"], true);
    let msg = empty_changes["content"][0]["text"].as_str().unwrap();
    assert!(
        msg.contains("changes_only:true") && msg.contains("diff") && msg.contains("non-empty"),
        "{msg}"
    );
    let empty_plain = server.call("bykit_batch", json!({"requests": []}));
    assert_eq!(empty_plain["isError"], true);
    let msg2 = empty_plain["content"][0]["text"].as_str().unwrap();
    assert!(msg2.contains("Pass at least one request"), "{msg2}");
    server.stop();
}

fn sha256_file_hex(path: &Path) -> String {
    const H0: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];
    let mut data = fs::read(path).unwrap();
    let bit_len = (data.len() as u64) * 8;
    data.push(0x80);
    while (data.len() % 64) != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());
    let mut state = H0;
    for chunk in data.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (slot, &word) in w[..16].iter_mut().zip(chunk.as_chunks::<4>().0) {
            *slot = u32::from_be_bytes(word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
    let mut out = String::with_capacity(64);
    for word in state {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

fn strip_win_verbatim(path: std::path::PathBuf) -> std::path::PathBuf {
    #[cfg(windows)]
    {
        let raw = path.to_string_lossy();
        if let Some(stripped) = raw.strip_prefix(r"\\?\") {
            return std::path::PathBuf::from(stripped);
        }
    }
    path
}

fn replace_installed_binary(
    bin_dir: &Path,
    installed: &Path,
    source: Option<&Path>,
    corrupt_bytes: Option<&[u8]>,
    age_secs: u64,
) {
    #[cfg(windows)]
    {
        let backup = bin_dir.join(format!("bykit.old.{age_secs}.exe"));
        let _ = fs::remove_file(&backup);
        fs::rename(installed, &backup).unwrap();
        if let Some(src) = source {
            fs::copy(src, installed).unwrap();
        } else if let Some(bytes) = corrupt_bytes {
            fs::write(installed, bytes).unwrap();
        }
        set_age(installed, Duration::from_secs(age_secs));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let staged = bin_dir.join(format!("bykit.next.{age_secs}"));
        if let Some(src) = source {
            fs::copy(src, &staged).unwrap();
        } else if let Some(bytes) = corrupt_bytes {
            fs::write(&staged, bytes).unwrap();
            fs::set_permissions(&staged, fs::Permissions::from_mode(0o755)).unwrap();
        }
        set_age(&staged, Duration::from_secs(age_secs));
        fs::rename(&staged, installed).unwrap();
    }
}

fn write_manifest(path: &Path, binary: &Path, sha256: &str, age_secs: u64) {
    // In one step: the server also checks while it is idle, and the time of a file that is
    // still being written would be another change.
    let staged = path.with_extension("next");
    fs::write(
        &staged,
        json!({
            "version": "0.4.26",
            "binary": binary,
            "sha256": sha256
        })
        .to_string(),
    )
    .unwrap();
    set_age(&staged, Duration::from_secs(age_secs));
    fs::rename(&staged, path).unwrap();
}

#[test]
fn mcp_binary_upgrade_requires_trusted_sha256_and_preserves_session_buffer_and_browser() {
    let dir = tempfile::tempdir().unwrap();
    let root = strip_win_verbatim(fs::canonicalize(dir.path()).unwrap());
    let bin_dir = root.join("bin");
    let trust_dir = root.join("trust");
    let work_dir = root.join("work");
    let other_dir = root.join("other");
    let state_default = root.join("state_default");
    let state_trusted = root.join("state_trusted");
    let state_browser = root.join("state_browser");
    for d in [
        &bin_dir,
        &trust_dir,
        &work_dir,
        &other_dir,
        &state_default,
        &state_trusted,
        &state_browser,
    ] {
        fs::create_dir_all(d).unwrap();
    }
    fs::write(work_dir.join("note.txt"), "hello refresh\n").unwrap();
    fs::write(other_dir.join("other.txt"), "sibling untouched\n").unwrap();

    let exe_name = if cfg!(windows) { "bykit.exe" } else { "bykit" };
    let installed = bin_dir.join(exe_name);
    let src_bin = Path::new(env!("CARGO_BIN_EXE_bykit"));
    fs::copy(src_bin, &installed).unwrap();
    set_age(&installed, Duration::from_secs(600));
    let valid_sha = sha256_file_hex(&installed);

    // Independent sibling server must never be killed or disturbed.
    let mut sibling = Server::start(&other_dir, &[("BYKIT_STATS", "off")]);
    assert!(sibling
        .text("bykit_read", json!({"path": "other.txt"}))
        .contains("sibling untouched"));

    // 1. Default install (NO trusted manifest): valid binary swap NEVER probes or executes;
    //    emits passive stderr warning, logs `untrusted_change`, and stays alive.
    let mut cmd = Command::new(&installed);
    let s_def = state_default.to_str().unwrap();
    cmd.arg("mcp")
        .current_dir(&work_dir)
        .env("BYKIT_STATS", "on")
        .env("BYKIT_MCP_REFRESH_CHECK_MS", "0")
        .env_remove("BYKIT_AGENT")
        .env_remove("BYKIT_NO_AUTO_REFRESH")
        .env_remove("BYKIT_MCP_REFRESH_MANIFEST")
        .env("LOCALAPPDATA", s_def)
        .env("XDG_STATE_HOME", s_def)
        .env("APPDATA", s_def)
        .env("XDG_CONFIG_HOME", s_def)
        .env("HOME", s_def)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    let mut default_stderr = child.stderr.take().unwrap();
    let mut default_srv = Server {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        child,
        id: 0,
    };
    assert!(default_srv
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 550);
    assert!(default_srv
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));
    assert!(default_srv
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));
    default_srv.stop();
    let mut stderr_text = String::new();
    std::io::Read::read_to_string(&mut default_stderr, &mut stderr_text).unwrap();
    assert!(
        stderr_text.contains("no trusted refresh manifest configured"),
        "expected passive warning on stderr: {stderr_text}"
    );
    let def_stats = fs::read_to_string(state_default.join("bykit/stats.jsonl")).unwrap();
    let def_refreshes: Vec<Value> = def_stats
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|r| r["cmd"] == "mcp.refresh")
        .collect();
    assert_eq!(def_refreshes.len(), 1, "{def_refreshes:?}");
    assert_eq!(def_refreshes[0]["exit"], 1);
    assert_eq!(def_refreshes[0]["reason"], "untrusted_change");

    // 2. Opt-in trusted manifest (outside workspace & binary dir):
    //    - Wrong SHA-256 -> `hash_mismatch`, NEVER spawns candidate, stays alive.
    //    - Matching SHA-256 -> verified handoff (`exit: 0`) + pipelined buffered requests survive!
    //    - Corrupt bytes with matching SHA-256 -> probe runs ONLY after SHA match and fails (`probe_failed`),
    //      stays alive and caches the failed fingerprint.
    let manifest = trust_dir.join("refresh-manifest.json");
    write_manifest(&manifest, &installed, &"0".repeat(64), 540);

    let s_tr = state_trusted.to_str().unwrap();
    let mut cmd = Command::new(&installed);
    cmd.args(["mcp", "--refresh-manifest"])
        .arg(&manifest)
        .current_dir(&work_dir)
        .env("BYKIT_STATS", "on")
        .env("BYKIT_MCP_REFRESH_CHECK_MS", "0")
        .env_remove("BYKIT_AGENT")
        .env_remove("BYKIT_NO_AUTO_REFRESH")
        .env_remove("BYKIT_MCP_REFRESH_MANIFEST")
        .env("LOCALAPPDATA", s_tr)
        .env("XDG_STATE_HOME", s_tr)
        .env("APPDATA", s_tr)
        .env("XDG_CONFIG_HOME", s_tr)
        .env("HOME", s_tr)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().unwrap();
    let mut server = Server {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        child,
        id: 0,
    };

    assert!(server
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));

    // 2a. Valid binary replaced on disk, but manifest has wrong SHA-256 -> hash_mismatch, no handoff.
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 480);
    assert!(server
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));
    assert!(server
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));

    // 2b. Trusted manifest updated with exact SHA-256 + binary replaced -> verified handoff.
    //     Send TWO pipelined JSON-RPC requests in ONE write to verify pending_line + read buffer!
    write_manifest(&manifest, &installed, &valid_sha, 420);
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 410);
    let r1 = json!({
        "jsonrpc": "2.0",
        "id": 901,
        "method": "tools/call",
        "params": {"name": "bykit_read", "arguments": {"path": "note.txt"}}
    });
    let r2 = json!({
        "jsonrpc": "2.0",
        "id": 902,
        "method": "ping"
    });
    let pipelined = format!("{r1}\n{r2}\n");
    server.input.write_all(pipelined.as_bytes()).unwrap();
    server.input.flush().unwrap();
    let mut l1 = String::new();
    let mut l2 = String::new();
    assert_ne!(server.output.read_line(&mut l1).unwrap(), 0);
    assert_ne!(server.output.read_line(&mut l2).unwrap(), 0);
    let resp1: Value = serde_json::from_str(&l1).unwrap();
    let resp2: Value = serde_json::from_str(&l2).unwrap();
    assert_eq!(resp1["id"], 901, "{resp1}");
    assert!(
        resp1["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("hello refresh"),
        "{resp1}"
    );
    assert_eq!(resp2["id"], 902, "{resp2}");
    assert_eq!(resp2["result"], json!({}));

    // Follow-up calls keep working with ZERO restart loop.
    assert!(server
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));

    // 2c. Corrupt binary whose SHA-256 matches the manifest -> passes SHA, fails probe, stays alive!
    let corrupt_bytes = b"corrupt binary payload for probe failure check";
    replace_installed_binary(&bin_dir, &installed, None, Some(corrupt_bytes), 300);
    let corrupt_sha = sha256_file_hex(&installed);
    write_manifest(&manifest, &installed, &corrupt_sha, 290);
    assert!(server
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));
    assert!(server
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));

    server.stop();

    // Sibling server stayed completely unaffected.
    assert!(sibling
        .text("bykit_read", json!({"path": "other.txt"}))
        .contains("sibling untouched"));
    sibling.stop();

    let raw = fs::read_to_string(state_trusted.join("bykit/stats.jsonl")).unwrap();
    let refreshes: Vec<Value> = raw
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|r| r["cmd"] == "mcp.refresh")
        .collect();
    assert_eq!(
        refreshes
            .iter()
            .filter(|r| r["exit"] == 1 && r["reason"] == "hash_mismatch")
            .count(),
        1,
        "expected 1 hash_mismatch: {refreshes:?}"
    );
    assert_eq!(
        refreshes.iter().filter(|r| r["exit"] == 0).count(),
        1,
        "expected 1 verified refresh: {refreshes:?}"
    );
    assert_eq!(
        refreshes
            .iter()
            .filter(|r| r["exit"] == 1 && r["reason"] == "probe_failed")
            .count(),
        1,
        "expected 1 cached probe_failed: {refreshes:?}"
    );

    // 3. `--browser` health across verified refresh: `bykit_page` remains listed and functional.
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 250);
    write_manifest(&manifest, &installed, &valid_sha, 240);
    let s_br = state_browser.to_str().unwrap();
    let mut cmd = Command::new(&installed);
    cmd.args(["mcp", "--browser", "--refresh-manifest"])
        .arg(&manifest)
        .current_dir(&work_dir)
        .env("BYKIT_STATS", "on")
        .env("BYKIT_MCP_REFRESH_CHECK_MS", "0")
        .env_remove("BYKIT_NO_AUTO_REFRESH")
        .env_remove("BYKIT_MCP_REFRESH_MANIFEST")
        .env("LOCALAPPDATA", s_br)
        .env("XDG_STATE_HOME", s_br)
        .env("APPDATA", s_br)
        .env("XDG_CONFIG_HOME", s_br)
        .env("HOME", s_br)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().unwrap();
    let mut br_srv = Server {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        child,
        id: 0,
    };
    let list_before = br_srv.send(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    let names_before: Vec<&str> = list_before["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names_before.len(), 9, "{names_before:?}");
    assert!(names_before.contains(&"bykit_page"));

    // Verified binary upgrade while no browser sessions are open.
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 180);
    let list_after = br_srv.send(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    let names_after: Vec<&str> = list_after["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names_after.len(), 9, "{names_after:?}");
    assert!(names_after.contains(&"bykit_page"));
    let page_check = br_srv.call("bykit_page", json!({"url": "file:///etc/hosts"}));
    assert_eq!(page_check["isError"], true);
    assert!(page_check["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("http(s)"));
    br_srv.stop();
    let br_stats = fs::read_to_string(state_browser.join("bykit/stats.jsonl")).unwrap();
    assert!(
        br_stats.contains("\"cmd\":\"mcp.refresh\"") && br_stats.contains("\"exit\":0"),
        "expected verified refresh with --browser: {br_stats}"
    );

    // 4. BYKIT_NO_AUTO_REFRESH=1 disables both refresh and passive watching completely.
    let state2_dir = root.join("state_disabled");
    fs::create_dir_all(&state2_dir).unwrap();
    let state2 = state2_dir.to_str().unwrap();
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 150);
    let mut cmd = Command::new(&installed);
    cmd.args(["mcp", "--refresh-manifest"])
        .arg(&manifest)
        .current_dir(&work_dir)
        .env("BYKIT_STATS", "on")
        .env("BYKIT_NO_AUTO_REFRESH", "1")
        .env("BYKIT_MCP_REFRESH_CHECK_MS", "0")
        .env("LOCALAPPDATA", state2)
        .env("XDG_STATE_HOME", state2)
        .env("APPDATA", state2)
        .env("XDG_CONFIG_HOME", state2)
        .env("HOME", state2)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    let mut disabled_stderr = child.stderr.take().unwrap();
    let mut disabled_srv = Server {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        child,
        id: 0,
    };
    assert!(disabled_srv
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 120);
    assert!(disabled_srv
        .text("bykit_read", json!({"path": "note.txt"}))
        .contains("hello refresh"));
    disabled_srv.stop();
    let mut disabled_err_text = String::new();
    std::io::Read::read_to_string(&mut disabled_stderr, &mut disabled_err_text).unwrap();
    assert!(disabled_err_text.is_empty(), "{disabled_err_text}");
    let raw2 = fs::read_to_string(state2_dir.join("bykit/stats.jsonl")).unwrap();
    assert!(
        !raw2.contains("mcp.refresh"),
        "expected no refresh when disabled: {raw2}"
    );
}

#[test]
fn mcp_roots_transitions_cache_invalidation_and_handoff_safety() {
    let dir = tempfile::tempdir().unwrap();
    let root = strip_win_verbatim(fs::canonicalize(dir.path()).unwrap());
    let launch_dir = root.join("launch_dir");
    let proj_a = root.join("proj_a");
    let proj_b = root.join("proj_b");
    let ephemeral_wt = root.join("ephemeral_wt");
    let bin_dir = root.join("bin");
    let trust_dir = root.join("trust");
    for d in [
        &launch_dir,
        &proj_a.join("apps/web"),
        &proj_b.join("apps/web"),
        &ephemeral_wt.join("apps/web"),
        &bin_dir,
        &trust_dir,
    ] {
        fs::create_dir_all(d).unwrap();
    }
    // Age files past cache's RACY window so `cache.rs` caches them.
    let shared_text = "identical shared payload line for changes_only verification\n".repeat(12);
    for (p, content) in [
        (launch_dir.join("apps/web/page.tsx"), "from launch dir\n"),
        (proj_a.join("apps/web/page.tsx"), "from project A\n"),
        (proj_b.join("apps/web/page.tsx"), "from project B\n"),
        (ephemeral_wt.join("apps/web/page.tsx"), "from ephemeral\n"),
        (proj_a.join("shared.txt"), shared_text.as_str()),
        (proj_b.join("shared.txt"), shared_text.as_str()),
    ] {
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&p, content).unwrap();
        set_age(&p, Duration::from_secs(3600));
    }

    let read_msg = |output: &mut BufReader<ChildStdout>| -> Value {
        let mut line = String::new();
        assert_ne!(output.read_line(&mut line).unwrap(), 0);
        serde_json::from_str(&line).unwrap()
    };

    // --- Part 1-4: Single root -> multi-root / partial-invalid / empty / pending / failed /
    //     cache isolation / deleted root ---
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .arg("mcp")
        .current_dir(&launch_dir)
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_CWD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());

    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {"protocolVersion": "2025-11-25", "capabilities": {"roots": {"listChanged": true}}}
        })
    )
    .unwrap();
    let _ = read_msg(&mut output);

    // Bind single root `proj_a`.
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .unwrap();
    let r_req = read_msg(&mut output);
    assert_eq!(r_req["method"], "roots/list");

    // While `roots/list` is PENDING: relative query MUST be blocked; absolute path MUST succeed.
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let pending_rel = read_msg(&mut output);
    assert_eq!(pending_rel["result"]["isError"], true, "{pending_rel}");
    assert!(
        pending_rel["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("pending"),
        "{pending_rel}"
    );
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": proj_b.join("apps/web/page.tsx")}}
        })
    )
    .unwrap();
    let pending_abs = read_msg(&mut output);
    assert_eq!(pending_abs["result"]["isError"], false, "{pending_abs}");
    assert!(pending_abs["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("from project B"));

    // Reply with single root `proj_a`.
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": r_req["id"],
            "result": {"roots": [{"uri": dir_to_file_uri(&proj_a)}]}
        })
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let a_read = read_msg(&mut output);
    assert_eq!(a_read["result"]["isError"], false, "{a_read}");
    assert!(a_read["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("from project A"));

    // Populate `Connection.recent` & file cache with `proj_a/shared.txt`.
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "tools/call",
            "params": {
                "name": "bykit_batch",
                "arguments": {"requests": [{"cmd": "read", "path": "shared.txt"}]}
            }
        })
    )
    .unwrap();
    let a_shared = read_msg(&mut output);
    assert!(a_shared["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("identical shared payload"));

    // Switch single root -> `proj_b`: same relative filename MUST NOT return stale `proj_a` or
    // `Unchanged since the previous identical batch` for `changes_only: true`.
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"})
    )
    .unwrap();
    let r_req2 = read_msg(&mut output);
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": r_req2["id"],
            "result": {"roots": [{"uri": dir_to_file_uri(&proj_b)}]}
        })
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 14,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let b_read = read_msg(&mut output);
    assert!(
        b_read["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("from project B"),
        "{b_read}"
    );
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 15,
            "method": "tools/call",
            "params": {
                "name": "bykit_batch",
                "arguments": {
                    "requests": [{"cmd": "read", "path": "shared.txt"}],
                    "changes_only": true
                }
            }
        })
    )
    .unwrap();
    let b_shared = read_msg(&mut output);
    let b_shared_text = b_shared["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        b_shared_text.contains("identical shared payload") && !b_shared_text.contains("Unchanged"),
        "stale changes_only across root switch: {b_shared_text}"
    );

    // Transition single root `proj_b` -> MULTI-ROOT `[proj_a, proj_b]`:
    // MUST NOT stay stuck in `proj_b`! Relative read/find/diff/batch fail clearly; absolute passes.
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"})
    )
    .unwrap();
    let r_req3 = read_msg(&mut output);
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": r_req3["id"],
            "result": {"roots": [
                {"uri": dir_to_file_uri(&proj_a)},
                {"uri": dir_to_file_uri(&proj_b)}
            ]}
        })
    )
    .unwrap();
    for (id, name, args) in [
        (16, "bykit_read", json!({"path": "apps/web/page.tsx"})),
        (
            17,
            "bykit_find",
            json!({"pattern": "from project", "files": true}),
        ),
        (18, "bykit_diff", json!({})),
    ] {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}})
        )
        .unwrap();
        let res = read_msg(&mut output);
        assert_eq!(res["result"]["isError"], true, "{name}: {res}");
        let msg = res["result"]["content"][0]["text"].as_str().unwrap();
        assert!(
            msg.contains("2 workspace roots") && !msg.contains("from project B"),
            "{name}: {msg}"
        );
    }
    // Mixed batch: absolute item succeeds, relative item fails with clear diagnostic.
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 19,
            "method": "tools/call",
            "params": {
                "name": "bykit_batch",
                "arguments": {"requests": [
                    {"cmd": "read", "path": proj_a.join("apps/web/page.tsx")},
                    {"cmd": "read", "path": "apps/web/page.tsx"}
                ]}
            }
        })
    )
    .unwrap();
    let mixed_batch = read_msg(&mut output);
    let mixed_text = mixed_batch["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(mixed_text.contains("from project A"), "{mixed_text}");
    assert!(
        mixed_text.contains("=== [2] read apps/web/page.tsx ===\nerror:")
            && mixed_text.contains("2 workspace roots"),
        "{mixed_text}"
    );

    // Transition -> PARTIAL-INVALID MULTI-ROOT `[proj_a, missing]`: NEVER collapses to `proj_a`!
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"})
    )
    .unwrap();
    let r_req4 = read_msg(&mut output);
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": r_req4["id"],
            "result": {"roots": [
                {"uri": dir_to_file_uri(&proj_a)},
                {"uri": "file:///definitely_missing_bykit_root_xyz"}
            ]}
        })
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 20,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let partial_res = read_msg(&mut output);
    assert_eq!(partial_res["result"]["isError"], true, "{partial_res}");
    assert!(
        partial_res["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("1 valid, 1 invalid"),
        "{partial_res}"
    );

    // Transition -> EMPTY ROOTS `[]`: blocks relative query (never reads `proj_a` or `launch_dir`).
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"})
    )
    .unwrap();
    let r_req5 = read_msg(&mut output);
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "id": r_req5["id"], "result": {"roots": []}})
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 21,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let empty_res = read_msg(&mut output);
    assert_eq!(empty_res["result"]["isError"], true, "{empty_res}");
    assert!(
        empty_res["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("0 workspace roots"),
        "{empty_res}"
    );

    // Transition -> `roots/list` ERROR response: blocks relative query, allows absolute path.
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"})
    )
    .unwrap();
    let r_req6 = read_msg(&mut output);
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": r_req6["id"],
            "error": {"code": -32601, "message": "roots failed"}
        })
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 22,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let failed_res = read_msg(&mut output);
    assert_eq!(failed_res["result"]["isError"], true, "{failed_res}");
    assert!(
        failed_res["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("roots/list failed"),
        "{failed_res}"
    );

    // Transition -> DELETED ROOT: bind `ephemeral_wt`, delete it on disk (works even on Windows
    // because idle cwd stays on `launch_dir`), then verify relative query fails cleanly.
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"})
    )
    .unwrap();
    let r_req7 = read_msg(&mut output);
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": r_req7["id"],
            "result": {"roots": [{"uri": dir_to_file_uri(&ephemeral_wt)}]}
        })
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 23,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let eph_ok = read_msg(&mut output);
    assert!(eph_ok["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("from ephemeral"));

    fs::remove_dir_all(&ephemeral_wt).unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 24,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let deleted_rel = read_msg(&mut output);
    assert_eq!(deleted_rel["result"]["isError"], true, "{deleted_rel}");
    assert!(
        deleted_rel["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("no longer exists"),
        "{deleted_rel}"
    );
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 25,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": proj_a.join("apps/web/page.tsx")}}
        })
    )
    .unwrap();
    let deleted_abs = read_msg(&mut output);
    assert_eq!(deleted_abs["result"]["isError"], false, "{deleted_abs}");
    assert!(deleted_abs["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("from project A"));

    drop(input);
    assert!(child.wait().unwrap().success());

    // --- Part 5: Handoff safety with relative `--cwd`, relative `BYKIT_CWD`, bound roots,
    //     and pending `roots/list` ---
    let exe_name = if cfg!(windows) { "bykit.exe" } else { "bykit" };
    let installed = bin_dir.join(exe_name);
    let src_bin = Path::new(env!("CARGO_BIN_EXE_bykit"));
    fs::copy(src_bin, &installed).unwrap();
    set_age(&installed, Duration::from_secs(600));
    let valid_sha = sha256_file_hex(&installed);
    let manifest = trust_dir.join("handoff-manifest.json");
    write_manifest(&manifest, &installed, &valid_sha, 590);

    // 5a. Relative `--cwd ./sub` does NOT double-apply across verified handoff.
    let sub_root = launch_dir.join("sub");
    fs::create_dir_all(&sub_root).unwrap();
    fs::write(sub_root.join("marker.txt"), "relative flag cwd ok\n").unwrap();
    let mut child = Command::new(&installed)
        .args(["mcp", "--cwd", "sub", "--refresh-manifest"])
        .arg(&manifest)
        .current_dir(&launch_dir)
        .env("BYKIT_STATS", "off")
        .env("BYKIT_MCP_REFRESH_CHECK_MS", "0")
        .env_remove("BYKIT_CWD")
        .env_remove("BYKIT_NO_AUTO_REFRESH")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut srv = Server {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        child,
        id: 0,
    };
    assert!(srv
        .text("bykit_read", json!({"path": "marker.txt"}))
        .contains("relative flag cwd ok"));
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 500);
    assert!(srv
        .text("bykit_read", json!({"path": "marker.txt"}))
        .contains("relative flag cwd ok"));
    srv.stop();

    // 5b. Relative `BYKIT_CWD=sub` does NOT double-apply across verified handoff.
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 450);
    let mut child = Command::new(&installed)
        .args(["mcp", "--refresh-manifest"])
        .arg(&manifest)
        .current_dir(&launch_dir)
        .env("BYKIT_STATS", "off")
        .env("BYKIT_CWD", "sub")
        .env("BYKIT_MCP_REFRESH_CHECK_MS", "0")
        .env_remove("BYKIT_NO_AUTO_REFRESH")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut srv = Server {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        child,
        id: 0,
    };
    assert!(srv
        .text("bykit_read", json!({"path": "marker.txt"}))
        .contains("relative flag cwd ok"));
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 400);
    assert!(srv
        .text("bykit_read", json!({"path": "marker.txt"}))
        .contains("relative flag cwd ok"));
    srv.stop();

    // 5c. Pending `roots/list` + binary upgrade on disk -> handoff waits for roots reply,
    //     preserves the new root `proj_b`, and post-handoff multi-root transition blocks cleanly!
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 350);
    let state_ho = root.join("state_handoff_roots");
    fs::create_dir_all(&state_ho).unwrap();
    let s_ho = state_ho.to_str().unwrap();
    let mut child = Command::new(&installed)
        .args(["mcp", "--refresh-manifest"])
        .arg(&manifest)
        .current_dir(&launch_dir)
        .env("BYKIT_STATS", "on")
        .env("BYKIT_MCP_REFRESH_CHECK_MS", "0")
        .env("LOCALAPPDATA", s_ho)
        .env("XDG_STATE_HOME", s_ho)
        .env("APPDATA", s_ho)
        .env("XDG_CONFIG_HOME", s_ho)
        .env("HOME", s_ho)
        .env_remove("BYKIT_CWD")
        .env_remove("BYKIT_NO_AUTO_REFRESH")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {"protocolVersion": "2025-11-25", "capabilities": {"roots": {"listChanged": true}}}
        })
    )
    .unwrap();
    let _ = read_msg(&mut output);
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .unwrap();
    let req_ho = read_msg(&mut output);
    assert_eq!(req_ho["method"], "roots/list");

    // Upgrade binary on disk WHILE `roots/list` is pending!
    replace_installed_binary(&bin_dir, &installed, Some(src_bin), None, 200);

    // Send `roots/list` reply binding `proj_b`: must be processed safely without dropping!
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": req_ho["id"],
            "result": {"roots": [{"uri": dir_to_file_uri(&proj_b)}]}
        })
    )
    .unwrap();
    // Next request triggers verified handoff (now that roots settled) and must read `proj_b`.
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let post_ho = read_msg(&mut output);
    assert_eq!(post_ho["result"]["isError"], false, "{post_ho}");
    assert!(
        post_ho["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("from project B"),
        "{post_ho}"
    );

    // After handoff, switching to multi-root MUST still block relative reads!
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"})
    )
    .unwrap();
    let req_ho2 = read_msg(&mut output);
    assert_eq!(req_ho2["method"], "roots/list");
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": req_ho2["id"],
            "result": {"roots": [
                {"uri": dir_to_file_uri(&proj_a)},
                {"uri": dir_to_file_uri(&proj_b)}
            ]}
        })
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "apps/web/page.tsx"}}
        })
    )
    .unwrap();
    let post_ho_ambig = read_msg(&mut output);
    assert_eq!(post_ho_ambig["result"]["isError"], true, "{post_ho_ambig}");
    assert!(
        post_ho_ambig["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("2 workspace roots"),
        "{post_ho_ambig}"
    );
    drop(input);
    assert!(child.wait().unwrap().success());

    let ho_stats = fs::read_to_string(state_ho.join("bykit/stats.jsonl")).unwrap();
    assert!(
        ho_stats.contains("\"cmd\":\"mcp.refresh\"") && ho_stats.contains("\"exit\":0"),
        "expected verified refresh after roots settled: {ho_stats}"
    );
}

#[test]
fn direct_bykit_find_reports_zero_matches_without_false_success_on_errors_or_partial_scans() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("sample.rs"), "fn alpha() {\n    // hello\n}\n").unwrap();

    let mut server = Server::start(root, &[]);

    // Clean zero matches: plain, count:true, files:true (content), and files:true (glob)
    for (args, expected_summary) in [
        (
            json!({"pattern": "definitely_absent_needle", "paths": ["sample.rs"]}),
            "0 matches in 0 files",
        ),
        (
            json!({"pattern": "definitely_absent_needle", "paths": ["sample.rs"], "count": true}),
            "0 matches in 0 files",
        ),
        (
            json!({"pattern": "definitely_absent_needle", "paths": ["sample.rs"], "files": true}),
            "0 files",
        ),
        (
            json!({"pattern": "*does_not_exist*", "files": true}),
            "0 files",
        ),
    ] {
        let res = server.call("bykit_find", args.clone());
        assert_eq!(res["isError"], false, "{args}: {res}");
        let text = res["content"][0]["text"].as_str().unwrap();
        assert!(
            text.contains("no matches") && text.contains(expected_summary),
            "{args}: {text:?}"
        );
    }

    fs::create_dir(root.join("warn")).unwrap();
    fs::write(root.join("warn/.ignore"), "[z-a].txt\n").unwrap();
    fs::write(root.join("warn/ok.txt"), "hello\n").unwrap();
    let warning = server.text("bykit_find", json!({"pattern":"absent","paths":["warn"]}));
    assert!(
        warning.contains("broken ignore rule") && warning.contains("no matches"),
        "{warning}"
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        fs::create_dir(root.join("busy")).unwrap();
        fs::write(root.join("busy/locked.txt"), "locked").unwrap();
        fs::write(root.join("busy/other.txt"), "ok").unwrap();
        let _lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(root.join("busy/locked.txt"))
            .unwrap();
        let text = server.text(
            "bykit_find",
            json!({"pattern":"no_such_word","paths":["busy"]}),
        );
        assert!(
            text.contains("unreadable") && text.contains("no matches"),
            "{text}"
        );
    }

    // Errors must stay isError:true and never produce a false no-match success.
    for args in [
        json!({"pattern": "[", "paths": ["sample.rs"]}),
        json!({"pattern": "alpha", "paths": ["missing_only.rs"]}),
        json!({"pattern": "alpha", "files": true, "count": true}),
        json!({"pattern": "alpha", "full": true}),
    ] {
        let res = server.call("bykit_find", args.clone());
        assert_eq!(res["isError"], true, "{args}: {res}");
        let text = res["content"][0]["text"].as_str().unwrap();
        assert!(!text.starts_with("no matches"), "{args}: {text:?}");
    }

    // Partial scans with zero results (existing + missing path) MUST NOT report false success.
    for args in [
        json!({"pattern": "definitely_absent_needle", "paths": ["sample.rs", "missing.rs"]}),
        json!({"pattern": "definitely_absent_needle", "paths": ["sample.rs", "missing.rs"], "files": true}),
        json!({"pattern": "definitely_absent_needle", "paths": ["sample.rs", "missing.rs"], "count": true}),
    ] {
        let res = server.call("bykit_find", args.clone());
        assert_eq!(res["isError"], true, "{args}: {res}");
        let text = res["content"][0]["text"].as_str().unwrap();
        assert!(
            text.contains("not searched")
                && text.contains("missing.rs")
                && text.contains("no matches"),
            "{args}: {text:?}"
        );
    }

    // Partial scan WITH real matches preserves hits alongside the partial warning.
    let partial_hit = server.call(
        "bykit_find",
        json!({"pattern": "alpha", "paths": ["sample.rs", "missing.rs"]}),
    );
    assert_eq!(partial_hit["isError"], false, "{partial_hit}");
    let hit_text = partial_hit["content"][0]["text"].as_str().unwrap();
    assert!(
        hit_text.contains("fn alpha") && hit_text.contains("missing.rs"),
        "{hit_text}"
    );
    server.stop();

    // Budgeted stdio server also emits an explicit no-match line on zero results.
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["mcp", "--budget", "4000"])
        .current_dir(root)
        .env("BYKIT_STATS", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut budgeted = Server {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        child,
        id: 0,
    };
    let zero_budgeted = budgeted.call(
        "bykit_find",
        json!({"pattern": "definitely_absent_needle", "paths": ["sample.rs"], "count": true}),
    );
    assert_eq!(zero_budgeted["isError"], false, "{zero_budgeted}");
    let text = zero_budgeted["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("no matches") && text.contains("0 matches in 0 files"),
        "{text:?}"
    );
    budgeted.stop();
}

#[test]
fn direct_backward_aliases_canonicalize_detect_conflicts_and_enforce_safe_cwd() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("sample.rs"),
        "const x = \"a.b\";\nconst y = \"axb\";\n",
    )
    .unwrap();
    fs::write(root.join("meta.json"), r#"{"name":"fixture"}"#).unwrap();
    fs::write(root.join("other.json"), r#"{"name":"other"}"#).unwrap();

    let mut server = Server::start(root, &[]);

    // bykit_find: `fixed` alias works as `literal`, canonical `literal` works, same-value pair canonicalizes.
    for args in [
        json!({"pattern": "a.b", "paths": ["sample.rs"], "fixed": true}),
        json!({"pattern": "a.b", "paths": ["sample.rs"], "literal": true}),
        json!({"pattern": "a.b", "paths": ["sample.rs"], "fixed": true, "literal": true}),
    ] {
        let text = server.text("bykit_find", args.clone());
        assert!(
            text.contains("a.b") && !text.contains("axb"),
            "{args}: {text}"
        );
    }
    let both_false = server.text(
        "bykit_find",
        json!({"pattern": "a.b", "paths": ["sample.rs"], "fixed": false, "literal": false}),
    );
    assert!(
        both_false.contains("a.b") && both_false.contains("axb"),
        "{both_false}"
    );

    // bykit_find: conflicting values, wrong alias type, unknown field.
    for (args, needle) in [
        (
            json!({"pattern": "a.b", "fixed": true, "literal": false}),
            "conflicting literal and fixed",
        ),
        (
            json!({"pattern": "a.b", "fixed": "yes"}),
            "Invalid argument: fixed",
        ),
        (
            json!({"pattern": "a.b", "bogus": true}),
            "Unknown argument: bogus",
        ),
    ] {
        let res = server.call("bykit_find", args.clone());
        assert_eq!(res["isError"], true, "{args}: {res}");
        let msg = res["content"][0]["text"].as_str().unwrap();
        assert!(msg.contains(needle), "{args}: {msg}");
    }

    // bykit_json: `path` alias works as `file`, canonical `file` works, same-value pair canonicalizes.
    for args in [
        json!({"path": "meta.json", "query": "name"}),
        json!({"file": "meta.json", "query": "name"}),
        json!({"file": "meta.json", "path": "meta.json", "query": "name"}),
    ] {
        let text = server.text("bykit_json", args.clone());
        assert_eq!(text.trim(), "\"fixture\"", "{args}: {text}");
    }

    // bykit_json: conflicting values, wrong alias type, unknown field, missing required.
    for (args, needle) in [
        (
            json!({"file": "meta.json", "path": "other.json"}),
            "conflicting file and path",
        ),
        (json!({"path": 123}), "Invalid argument: path"),
        (
            json!({"path": "meta.json", "extra": true}),
            "Unknown argument: extra",
        ),
        (json!({}), "Missing argument: file"),
    ] {
        let res = server.call("bykit_json", args.clone());
        assert_eq!(res["isError"], true, "{args}: {res}");
        let msg = res["content"][0]["text"].as_str().unwrap();
        assert!(msg.contains(needle), "{args}: {msg}");
    }
    server.stop();

    // Safe CWD check: when workspace roots are empty, relative `bykit_json` via `path` alias is
    // blocked while an explicit absolute `path` still succeeds.
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .arg("mcp")
        .current_dir(root)
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_CWD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let read_line = |out: &mut BufReader<ChildStdout>| -> Value {
        let mut line = String::new();
        assert_ne!(out.read_line(&mut line).unwrap(), 0);
        serde_json::from_str(&line).unwrap()
    };
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {"protocolVersion": "2025-11-25", "capabilities": {"roots": {"listChanged": true}}}
        })
    )
    .unwrap();
    let _ = read_line(&mut output);
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .unwrap();
    let roots_req = read_line(&mut output);
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "id": roots_req["id"], "result": {"roots": []}})
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "bykit_json", "arguments": {"path": "meta.json", "query": "name"}}
        })
    )
    .unwrap();
    let rel = read_line(&mut output);
    assert_eq!(rel["result"]["isError"], true, "{rel}");
    assert!(
        rel["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("0 workspace roots"),
        "{rel}"
    );
    let abs_meta = root.join("meta.json").to_string_lossy().into_owned();
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {"name": "bykit_json", "arguments": {"path": abs_meta, "query": "name"}}
        })
    )
    .unwrap();
    let abs = read_line(&mut output);
    assert_eq!(abs["result"]["isError"], false, "{abs}");
    assert_eq!(
        abs["result"]["content"][0]["text"].as_str().unwrap().trim(),
        "\"fixture\""
    );
    for (name, arguments) in [
        ("bykit_read", json!({"file":"meta.json"})),
        (
            "bykit_find",
            json!({"path":"meta.json","pattern":"fixture"}),
        ),
        ("bykit_find", json!({"root":".","pattern":"fixture"})),
        (
            "bykit_batch",
            json!({"requests":[{"cmd":"find","root":".","pattern":"fixture"}]}),
        ),
        (
            "bykit_batch",
            json!({"calls":[
                {"tool":"bykit_read","args":{"file":"meta.json"}},
                {"tool":"bykit_find","args":{"path":"meta.json","pattern":"fixture"}}
            ]}),
        ),
    ] {
        writeln!(input, "{}", json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":name,"arguments":arguments}})).unwrap();
        let response = read_line(&mut output);
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        assert!(
            text.contains("0 workspace roots") && !text.contains("name\":\"fixture"),
            "{response}"
        );
    }
    let absolute = json!({"pattern":"fixture","root":root});
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call",
        "params":{"name":"bykit_find","arguments":absolute}})
    )
    .unwrap();
    let response = read_line(&mut output);
    assert_eq!(response["result"]["isError"], false, "{response}");
    assert!(response["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("meta.json"));
    drop(input);
    assert!(child.wait().unwrap().success());
}

#[test]
fn find_root_is_a_single_search_path_in_direct_and_batched_requests() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let src = cwd.join("my src");
    fs::create_dir(&src).unwrap();
    // A short response is never replaced with a longer "Unchanged" notice.
    fs::write(
        src.join("api.ts"),
        "type AppResponse = Inside;\ntype Membership = Inside;\n",
    )
    .unwrap();
    fs::write(cwd.join("other.ts"), "type AppResponse = Outside;\n").unwrap();
    fs::write(cwd.join("marker.txt"), "sibling\n").unwrap();
    let pattern = "AppResponse|Membership";
    let mut server = Server::start(cwd, &[]);
    let scoped = server.text("bykit_find", json!({"pattern":pattern,"root":"my src"}));
    assert!(
        scoped.contains("Inside") && !scoped.contains("Outside"),
        "{scoped}"
    );
    assert!(server
        .text(
            "bykit_find",
            json!({"pattern":pattern,"paths":["my src"],"changes_only":true})
        )
        .starts_with("Unchanged"));
    for args in [
        json!({"pattern":pattern,"paths":["my src"]}),
        json!({"pattern":pattern,"root":"my src","path":"my src","paths":["my src"]}),
    ] {
        assert_eq!(server.text("bykit_find", args), scoped);
    }
    for args in [
        json!({"pattern":pattern,"root":"my src","paths":["."]}),
        json!({"pattern":pattern,"root":"my src","path":"."}),
        json!({"pattern":pattern,"root":["my src"]}),
        json!({"pattern":pattern,"root":""}),
        json!({"pattern":pattern,"root":"   "}),
    ] {
        let result = server.call("bykit_find", args);
        assert_eq!(result["isError"], true, "{result}");
        assert!(result.to_string().contains("Invalid argument:"), "{result}");
    }
    // A search root never changes the connection's working directory.
    assert!(server
        .text("bykit_read", json!({"path":"marker.txt"}))
        .contains("sibling"));
    server.stop();

    for mode in [&[][..], &["--batch-only"][..]] {
        let mut server = Server::start_with_args(cwd, &[], mode);
        let canonical = json!({"requests":[{"cmd":"find","pattern":pattern,"paths":[src]}]});
        let expected = server.text("bykit_batch", canonical);
        assert!(
            expected.contains("Inside") && !expected.contains("Outside"),
            "{expected}"
        );
        for args in [
            json!({"requests":[{"cmd":"find","pattern":pattern,"root":src}]}),
            json!({"calls":[{"tool":"bykit_find","args":{"pattern":pattern,"root":src}}]}),
        ] {
            assert_eq!(server.text("bykit_batch", args), expected);
        }
        let mixed = server.text(
            "bykit_batch",
            json!({"requests":[
                {"cmd":"find","pattern":pattern,"root":"my src","paths":["."]},
                {"cmd":"find","pattern":pattern,"root":false},
                {"cmd":"read","path":"marker.txt"}
            ]}),
        );
        assert!(
            mixed.contains("conflicting")
                && mixed.contains("Invalid argument: root")
                && mixed.contains("sibling")
                && !mixed.contains("Outside"),
            "{mixed}"
        );
        server.stop();
    }
}

#[test]
fn provider_batch_and_path_variants_resolve_once_and_reject_unsafe_envelopes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("one.txt"), "alpha secretbody\nsecond line\n").unwrap();
    fs::write(root.join("other.txt"), "alpha avoid this file\n").unwrap();
    for mode in [&[][..], &["--batch-only"][..], &["--browser"][..]] {
        let mut server = Server::start_with_args(root, &[], mode);
        let calls = json!(vec![
            json!({"tool":"bykit_find","args":{"pattern":"alpha","path":"one.txt"}});
            4
        ]);
        let canonical = json!(vec![
            json!({"cmd":"find","pattern":"alpha","paths":["one.txt"]});
            4
        ]);
        let output = server.text("bykit_batch", json!({"calls":calls}));
        assert_eq!(output.matches("secretbody").count(), 4, "{output}");
        assert!(!output.contains("avoid"), "{output}");
        assert_eq!(
            server.text("bykit_batch", json!({"calls":calls,"requests":canonical})),
            output
        );
        assert!(server
            .text(
                "bykit_batch",
                json!({"requests":canonical,"changes_only":true})
            )
            .starts_with("Unchanged"));
        let plan = json!([
            {"cmd":"find","path":"one.txt","pattern":"alpha"},
            {"cmd":"read","file":"one.txt","lines":"2:2"},
            {"cmd":"find","path":"one.txt","paths":["one.txt"],"pattern":"alpha"}
        ]);
        let output = server.text("bykit_batch", json!({"requests":plan}));
        assert!(
            output.contains("second line") && !output.contains("avoid"),
            "{output}"
        );
        assert_eq!(output, server.text("bykit_batch", json!({"calls":plan})));
        for key in ["requests", "calls"] {
            let wrapped = json!({(key):[{"tool":"bykit_read","arguments":{"path":"one.txt"}}]});
            assert!(server.text("bykit_batch", wrapped).contains("second line"));
        }
        for bad in [
            json!({"requests":[{"tool":"bykit_read","arguments":{},"args":{}}]}),
            json!({"requests":[{"cmd":"read","path":"one.txt","root":"."}]}),
            json!({"calls":[{"tool":"bykit_page","args":{}}]}),
            json!({"calls":[{"tool":"bykit_batch","args":{"requests":plan}}]}),
            json!({"calls":[{"tool":"bykit_edit","args":{}}]}),
            json!({"calls":[{"tool":"other_bykit_read","args":{}}]}),
            json!({"calls":[{"tool":"bykit_read","args":{"path":"one.txt","cmd":"read"}}]}),
            json!({"calls":[{"tool":"bykit_read","args":{"path":"one.txt"},"extra":true}]}),
            json!({"calls":[{"tool":"bykit_read","args":false}]}),
            json!({"calls":[{"tool":"bykit_read","args":{"path":"one.txt"}},{"cmd":"edit"}]}),
            json!({"calls":[{"cmd":"read","path":"one.txt"}],"requests":canonical}),
            json!({"calls":vec![json!({"tool":"bykit_read","args":{"path":"one.txt"}});33]}),
            json!({"calls":[]}),
            json!({"calls":"bad"}),
        ] {
            let result = server.call("bykit_batch", bad);
            assert_eq!(result["isError"], true, "{result}");
            assert!(!result.to_string().contains("secretbody"), "{result}");
        }
        server.stop();
    }
    let mut server = Server::start(root, &[]);
    for (tool, valid, wrong) in [
        (
            "bykit_read",
            json!({"file":"one.txt","path":"one.txt"}),
            json!({"file":"one.txt","path":"other.txt"}),
        ),
        (
            "bykit_find",
            json!({"path":"one.txt","paths":["one.txt"],"pattern":"alpha"}),
            json!({"path":"one.txt","paths":["other.txt"],"pattern":"alpha"}),
        ),
    ] {
        let output = server.text(tool, valid);
        assert!(
            output.contains("secretbody") && !output.contains("avoid"),
            "{output}"
        );
        assert!(server.call(tool, wrong).to_string().contains("conflicting"));
    }
    for (tool, args) in [
        ("bykit_find", json!({"pattern":"alpha","path":["one.txt"]})),
        ("bykit_read", json!({"path":"one.txt","root":"."})),
        ("bykit_read", json!({"file":false})),
    ] {
        assert_eq!(server.call(tool, args)["isError"], true);
    }
    let bad = json!({"cmd":"read","path":"one.txt","file":"other.txt"});
    let all = server.call("bykit_batch", json!({"requests":[bad,bad,bad]}));
    let message = all["content"][0]["text"].as_str().unwrap();
    assert_eq!(all["isError"], true);
    assert_eq!(message.matches("conflicting").count(), 1, "{message}");
    assert!(message.contains("requests[1,2,3] read"), "{message}");
    let mix = json!({"calls":[bad,bad,{"cmd":"read","file":"one.txt"},{"cmd":"find","pattern":"alpha","path":false}],"changes_only":true});
    for _ in 0..2 {
        let message = server.text("bykit_batch", mix.clone());
        assert_eq!(message.matches("conflicting").count(), 1, "{message}");
        assert!(
            message.contains("same error as [1]")
                && message.contains("secretbody")
                && message.contains("Invalid argument: path"),
            "{message}"
        );
    }
    server.stop();
}

#[test]
fn batch_isolates_alias_conflicts_and_bad_args_preserving_siblings_order_page_and_changes_only() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let home = root.to_str().unwrap();
    let envs = [("APPDATA", home), ("XDG_CONFIG_HOME", home), ("HOME", home)];
    fs::write(
        root.join("alpha.txt"),
        "alpha line with enough text to pass changes_only threshold\n".repeat(4),
    )
    .unwrap();
    fs::write(
        root.join("sample.rs"),
        "const a = \"x.y\";\nconst b = \"xzy\";\n",
    )
    .unwrap();
    fs::write(root.join("meta.json"), r#"{"name":"fixture"}"#).unwrap();
    fs::write(root.join("other.json"), r#"{"name":"other"}"#).unwrap();
    fs::write(root.join("items.csv"), "name,qty\nwidget,3\n").unwrap();

    let mut server = Server::start(root, &envs);

    // 1. Matching same-value aliases canonicalize cleanly and work with changes_only:true.
    let canonical_args = json!({"requests": [
        {"cmd": "read", "path": "alpha.txt"},
        {"cmd": "json", "file": "meta.json", "path": "meta.json", "query": "name"},
        {"cmd": "find", "pattern": "x.y", "paths": ["sample.rs"], "literal": true, "fixed": true},
        {"cmd": "sql", "database": "items.csv", "path": "items.csv", "query": "SELECT qty FROM data"}
    ]});
    let first = server.text("bykit_batch", canonical_args.clone());
    assert!(
        first.contains("alpha line")
            && first.contains("fixture")
            && first.contains("x.y")
            && !first.contains("xzy")
            && first.contains("qty\n3"),
        "{first}"
    );
    let mut repeat = canonical_args;
    repeat["changes_only"] = json!(true);
    let unchanged = server.text("bykit_batch", repeat);
    assert!(
        unchanged.starts_with("Unchanged since the previous identical batch"),
        "{unchanged}"
    );

    // 2. Conflicting aliases and invalid arguments of KNOWN commands are isolated per item:
    //    siblings survive, order is preserved, and errors are NEVER cached.
    let mixed_args = json!({"requests": [
        {"cmd": "read", "path": "alpha.txt"},
        {"cmd": "json", "file": "meta.json", "path": "other.json", "query": "name"},
        {"cmd": "find", "pattern": "x.y", "literal": true, "fixed": false},
        {"cmd": "sql", "database": "items.csv", "path": "meta.json"},
        {"cmd": "read", "path": "alpha.txt", "at": "not-an-int"},
        {"cmd": "find", "pattern": "x.y", "context": -1},
        {"cmd": "read"},
        {"cmd": "json", "file": "meta.json", "query": "name"}
    ]});
    let mixed = server.text("bykit_batch", mixed_args.clone());
    let mut prev = 0;
    for marker in [
        "=== [1] read alpha.txt ===",
        "alpha line",
        "=== [2] json meta.json ===\nerror: Invalid argument: conflicting file and path values",
        "=== [3] find x.y ===\nerror: Invalid argument: conflicting literal and fixed values",
        "=== [4] sql items.csv ===\nerror: Invalid argument: conflicting database and path values",
        "=== [5] read alpha.txt ===\nerror: ",
        "=== [6] find x.y ===\nerror: ",
        "=== [7] read ===\nerror: ",
        "=== [8] json meta.json ===\n\"fixture\"",
    ] {
        let at = mixed
            .find(marker)
            .unwrap_or_else(|| panic!("missing {marker:?} in:\n{mixed}"));
        assert!(at >= prev, "out of order at {marker:?}:\n{mixed}");
        prev = at;
    }

    // Re-sending the same failing batch with changes_only:true MUST NOT suppress or cache errors.
    let mut mixed_repeat = mixed_args;
    mixed_repeat["changes_only"] = json!(true);
    let mixed_again = server.text("bykit_batch", mixed_repeat);
    assert!(
        !mixed_again.starts_with("Unchanged")
            && mixed_again.contains("=== [2] json meta.json ===\nerror:")
            && mixed_again.contains("=== [8] json meta.json ===\n\"fixture\""),
        "{mixed_again}"
    );

    // 3. Envelope errors, unknown commands, and unknown fields still reject the ENTIRE batch.
    for (requests, needle) in [
        (json!([123]), "request 1:"),
        (json!([{"path": "alpha.txt"}]), "missing field `cmd`"),
        (
            json!([{"cmd": "read", "path": "alpha.txt"}, {"cmd": "edit", "path": "alpha.txt"}]),
            "unknown variant `edit`",
        ),
        (
            json!([
                {"cmd": "read", "path": "alpha.txt"},
                {"cmd": "json", "file": "meta.json", "path": "other.json", "write": true}
            ]),
            "request 2: unknown field `write`",
        ),
    ] {
        let res = server.call("bykit_batch", json!({"requests": requests}));
        assert_eq!(res["isError"], true, "{requests}: {res}");
        let msg = res["content"][0]["text"].as_str().unwrap();
        assert!(msg.contains(needle) && !msg.contains("==="), "{msg}");
    }

    // 4. Paging stays accurate alongside canonicalization and isolated sibling errors.
    let many = root.join("many");
    fs::create_dir_all(&many).unwrap();
    for i in 0..700 {
        fs::write(many.join(format!("item_{i:03}.txt")), "hit\n").unwrap();
    }
    let top_paged = server.text(
        "bykit_batch",
        json!({
            "page": 2,
            "requests": [{"cmd": "find", "pattern": "hit", "paths": ["many"], "files": true, "fixed": true, "literal": true}]
        }),
    );
    assert!(
        top_paged.contains("page 2/") && top_paged.contains("item_690.txt"),
        "{top_paged}"
    );
    let sibling_paged = server.text(
        "bykit_batch",
        json!({
            "requests": [
                {"cmd": "json", "file": "meta.json", "path": "other.json"},
                {"cmd": "find", "pattern": "*", "paths": ["many"], "files": true, "page": 2}
            ]
        }),
    );
    assert!(
        sibling_paged.contains(
            "=== [1] json meta.json ===\nerror: Invalid argument: conflicting file and path values"
        ) && sibling_paged.contains("=== [2] find * ===")
            && sibling_paged.contains("page 2/")
            && sibling_paged.contains("item_690.txt"),
        "{sibling_paged}"
    );
    server.stop();
}

#[test]
fn sql_deadline_is_per_query_for_direct_and_batched_calls() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("items.csv"), "name,qty\nwidget,3\n").unwrap();
    let mut server = Server::start(dir.path(), &[]);
    for seconds in [0, 300, 3600] {
        let mut query =
            json!({"database":"items.csv","query":"SELECT name FROM data","timeout":seconds});
        assert!(server.text("bykit_sql", query.clone()).contains("widget"));
        query["cmd"] = json!("sql");
        assert!(server
            .text("bykit_batch", json!({"requests":[query]}))
            .contains("widget"));
    }
    for invalid in [json!(-1), json!(1.5), json!("1")] {
        assert_eq!(
            server.call(
                "bykit_sql",
                json!({"database":"items.csv","query":"SELECT 1","timeout":invalid})
            )["isError"],
            true
        );
    }
    let slow =
        "WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n) SELECT sum(x) FROM n";
    let out=server.text("bykit_batch",json!({"requests":[{"cmd":"sql","database":"items.csv","query":slow,"timeout":1},{"cmd":"sql","database":"items.csv","query":"SELECT name FROM data","timeout":0}]}));
    assert!(out.contains("after 1s") && out.contains("widget"), "{out}");
}

#[test]
fn mcp_schema_ergonomics_normalize_common_agent_variants_and_attribute_env_agent() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let home = root.to_str().unwrap();
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("app.rs"), "pub fn run() {}\n").unwrap();
    fs::write(
        root.join("worker.log"),
        "INFO ok\nERROR timeout on job 7\nINFO done\n",
    )
    .unwrap();

    let envs = [
        ("BYKIT_STATS", "on"),
        ("ANTIGRAVITY_AGENT", "1"),
        // Simulate a single host even when cargo runs inside another agent.
        ("CODEX_THREAD_ID", ""),
        ("CODEX_CI", ""),
        ("CODEX_SANDBOX", ""),
        ("CODEX_MANAGED_BY_NPM", ""),
        ("CLAUDECODE", ""),
        ("CLAUDE_CODE_ENTRYPOINT", ""),
        ("CLAUDE_CODE_SSE_PORT", ""),
        ("GEMINI_CLI", ""),
        ("OPENCODE", ""),
        ("OPENCODE_CLIENT", ""),
        ("CURSOR_AGENT", ""),
        ("CURSOR_TRACE_ID", ""),
        ("LOCALAPPDATA", home),
        ("XDG_STATE_HOME", home),
        ("APPDATA", home),
        ("XDG_CONFIG_HOME", home),
        ("HOME", home),
    ];
    let mut server = Server::start(root, &envs);
    let init = json!({
        "jsonrpc": "2.0",
        "id": 0,
        "method": "initialize",
        "params": {"clientInfo": {"name": "mcp-go", "version": "1.0"}}
    });
    writeln!(server.input, "{init}").unwrap();
    let mut reply = String::new();
    server.output.read_line(&mut reply).unwrap();

    // 1. bykit_find: files:true without pattern, dir alias, single-string paths and glob.
    let listed = server.text(
        "bykit_find",
        json!({"files": true, "dir": "src", "glob": "*.rs"}),
    );
    assert!(listed.contains("app.rs"), "{listed}");
    let single_paths = server.text("bykit_find", json!({"pattern": "pub fn", "paths": "src"}));
    assert!(single_paths.contains("pub fn run"), "{single_paths}");

    // 2. bykit_log: pattern alias -> match, single-string paths, and conflict detection.
    let log_hit = server.text(
        "bykit_log",
        json!({"paths": "worker.log", "pattern": "ERROR"}),
    );
    assert!(log_hit.contains("timeout on job 7"), "{log_hit}");
    let log_conflict = server.call(
        "bykit_log",
        json!({"paths": ["worker.log"], "match": "INFO", "pattern": "ERROR"}),
    );
    assert_eq!(log_conflict["isError"], true, "{log_conflict}");
    assert!(log_conflict["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("conflicting match and pattern"));

    // 3. bykit_batch: top-level single cmd, plus batch-level log pattern / find files / string paths.
    let top_cmd = server.text("bykit_batch", json!({"cmd": "read", "path": "src/app.rs"}));
    assert!(top_cmd.contains("pub fn run"), "{top_cmd}");
    let top_cmd_bad = server.call(
        "bykit_batch",
        json!({"cmd": "read", "path": "src/app.rs", "bogus": true}),
    );
    assert_eq!(top_cmd_bad["isError"], true, "{top_cmd_bad}");
    let mixed = server.text(
        "bykit_batch",
        json!({"requests": [
            {"cmd": "find", "files": true, "paths": "src", "glob": "*.rs"},
            {"cmd": "log", "paths": "worker.log", "pattern": "ERROR"}
        ]}),
    );
    assert!(
        mixed.contains("app.rs") && mixed.contains("timeout on job 7"),
        "{mixed}"
    );
    server.stop();

    // 4. Generic clientInfo ("mcp-go") falls back to ANTIGRAVITY_AGENT=1 env marker.
    let stats_raw = fs::read_to_string(root.join("bykit/stats.jsonl")).unwrap();
    let entries: Vec<Value> = stats_raw
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(!entries.is_empty());
    assert!(
        entries.iter().all(|e| e["agent"] == "antigravity"),
        "expected antigravity attribution on all entries: {entries:?}"
    );
}

#[test]
fn smart_multi_root_resolves_unique_and_reports_ambiguous_or_missing() {
    let base = tempfile::tempdir().unwrap();
    let launch_dir = base.path().join("launch");
    let root_a = base.path().join("repo_a");
    let root_b = base.path().join("repo_b");
    fs::create_dir_all(&launch_dir).unwrap();
    fs::create_dir_all(root_a.join("src")).unwrap();
    fs::create_dir_all(root_b.join("src")).unwrap();
    fs::write(
        root_a.join("src/only_a.rs"),
        "pub fn unique_alpha() -> i32 {\n    42\n}\n",
    )
    .unwrap();
    fs::write(
        root_a.join("src/caller_a.rs"),
        "mod only_a;\npub fn run_alpha() -> i32 { only_a::unique_alpha() }\n",
    )
    .unwrap();
    fs::write(root_a.join("only_a.json"), r#"{"owner":"repo_a"}"#).unwrap();
    fs::write(root_b.join("src/only_b.rs"), "pub fn unique_beta() {}\n").unwrap();
    fs::write(root_a.join("src/shared.rs"), "pub fn shared_a() {}\n").unwrap();
    fs::write(root_b.join("src/shared.rs"), "pub fn shared_b() {}\n").unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .arg("mcp")
        .current_dir(&launch_dir)
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_CWD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let read_msg = |out: &mut BufReader<ChildStdout>| -> Value {
        let mut line = String::new();
        assert_ne!(out.read_line(&mut line).unwrap(), 0);
        serde_json::from_str(&line).unwrap()
    };

    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {"protocolVersion": "2025-11-25", "capabilities": {"roots": {"listChanged": true}}}
        })
    )
    .unwrap();
    let _ = read_msg(&mut output);
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .unwrap();
    let roots_req = read_msg(&mut output);
    assert_eq!(roots_req["method"], "roots/list");
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": roots_req["id"],
            "result": {"roots": [
                {"uri": dir_to_file_uri(&root_a)},
                {"uri": dir_to_file_uri(&root_b)}
            ]}
        })
    )
    .unwrap();

    // 1. Unique relative paths resolve cleanly across direct tools.
    for (id, name, args, expected) in [
        (
            2,
            "bykit_read",
            json!({"path": "src/only_a.rs"}),
            "unique_alpha",
        ),
        (
            3,
            "bykit_json",
            json!({"file": "only_a.json", "query": "owner"}),
            "repo_a",
        ),
        (
            4,
            "bykit_find",
            json!({"pattern": "unique_beta", "paths": ["src/only_b.rs"]}),
            "unique_beta",
        ),
        (
            5,
            "bykit_find",
            json!({"pattern": "unique_alpha", "dir": "src/only_a.rs"}),
            "unique_alpha",
        ),
    ] {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}})
        )
        .unwrap();
        let res = read_msg(&mut output);
        assert_eq!(res["result"]["isError"], false, "{name}: {res}");
        assert!(
            res["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains(expected),
            "{name}: {res}"
        );
    }

    // 2. Ambiguous relative path (exists in both roots) returns exact match count error.
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "src/shared.rs"}}
        })
    )
    .unwrap();
    let ambig = read_msg(&mut output);
    assert_eq!(ambig["result"]["isError"], true, "{ambig}");
    let ambig_text = ambig["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        ambig_text.contains("matches 2 of 2 workspace roots") && ambig_text.contains("--cwd"),
        "{ambig_text}"
    );

    // 3. Relative path missing in all roots keeps the existing client-reported error message.
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "src/nowhere.rs"}}
        })
    )
    .unwrap();
    let missing = read_msg(&mut output);
    assert_eq!(missing["result"]["isError"], true, "{missing}");
    let missing_text = missing["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        missing_text.contains("client reported 2 workspace roots"),
        "{missing_text}"
    );

    // 4. Batch mixes unique resolution, refs/impact resolution, ambiguous, and missing cleanly.
    writeln!(
        input,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {
                "name": "bykit_batch",
                "arguments": {"requests": [
                    {"cmd": "read", "path": "src/only_a.rs"},
                    {"cmd": "refs", "name": "unique_alpha", "paths": ["src/only_a.rs", "src/caller_a.rs"]},
                    {"cmd": "impact", "path": "src/only_a.rs"},
                    {"cmd": "read", "path": "src/shared.rs"},
                    {"cmd": "read", "path": "src/nowhere.rs"}
                ]}
            }
        })
    )
    .unwrap();
    let batch_res = read_msg(&mut output);
    assert_eq!(batch_res["result"]["isError"], false, "{batch_res}");
    let batch_text = batch_res["result"]["content"][0]["text"].as_str().unwrap();
    assert!(batch_text.contains("unique_alpha"), "{batch_text}");
    assert!(batch_text.contains("caller_a.rs"), "{batch_text}");
    assert!(
        batch_text.contains("=== [3] impact src/only_a.rs ===")
            && batch_text.contains("target: src/only_a.rs"),
        "{batch_text}"
    );
    assert!(
        batch_text.contains("=== [4] read src/shared.rs ===\nerror:")
            && batch_text.contains("matches 2 of 2 workspace roots"),
        "{batch_text}"
    );
    assert!(
        batch_text.contains("=== [5] read src/nowhere.rs ===\nerror:")
            && batch_text.contains("client reported 2 workspace roots"),
        "{batch_text}"
    );
    drop(input);
    assert!(child.wait().unwrap().success());
}

#[test]
fn bykit_find_schema_exposes_dir_and_allows_files_without_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("widget.rs"), "pub fn draw() {}\n").unwrap();

    let mut server = Server::start(dir.path(), &[]);
    let listed = server.send(json!({"jsonrpc": "2.0", "id": 100, "method": "tools/list"}));
    let find = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "bykit_find")
        .unwrap();
    assert_eq!(find["inputSchema"]["additionalProperties"], false);
    assert_eq!(find["inputSchema"]["properties"]["dir"]["type"], "string");
    assert!(find["inputSchema"].get("required").is_none());

    let files = server.text(
        "bykit_find",
        json!({"files": true, "dir": "src", "glob": "*.rs"}),
    );
    assert!(files.contains("widget.rs"), "{files}");

    // Only a place: the file list. Another field shows that a pattern was meant.
    assert_eq!(
        server.text("bykit_find", json!({"dir": "src"})),
        "src/widget.rs"
    );
    let missing_pattern = server.call("bykit_find", json!({"dir": "src", "ignore_case": true}));
    assert_eq!(missing_pattern["isError"], true, "{missing_pattern}");
    assert!(missing_pattern["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Missing argument: pattern"));
    server.stop();
}

#[test]
fn batch_supports_refs_and_impact_in_default_and_batch_only_modes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let sub = root.join("pkg");
    fs::create_dir_all(sub.join("src")).unwrap();
    fs::write(root.join("outside.txt"), "root marker\n").unwrap();
    fs::write(
        sub.join("src/auth.ts"),
        "export function verifyToken(token: string) {\n  return token.length > 0;\n}\n",
    )
    .unwrap();
    fs::write(
        sub.join("src/api.ts"),
        "import { verifyToken } from './auth';\nexport function handle(t: string) {\n  return verifyToken(t);\n}\n",
    )
    .unwrap();
    fs::write(
        sub.join("src/app.ts"),
        "import { handle } from './api';\nexport const boot = () => handle('ok');\n",
    )
    .unwrap();

    for mode in [&[][..], &["--batch-only"][..]] {
        let mut server = Server::start_with_args(root, &[], mode);
        let text = server.text(
            "bykit_batch",
            json!({"requests": [
                {"cmd": "refs", "name": "verifyToken", "paths": ["pkg/src"], "glob": ["*.ts"]},
                {"cmd": "impact", "path": "src/auth.ts", "cwd": "pkg", "depth": 2, "imports": true},
                {"cmd": "impact", "symbol": "verifyToken", "paths": ["pkg/src"]},
                {"cmd": "impact", "path": "src/auth.ts", "cwd": "pkg", "depth": 99},
                {"cmd": "read", "path": "outside.txt"}
            ]}),
        );
        assert!(
            text.contains("=== [1] refs verifyToken ===")
                && text.contains("declarations (1)")
                && text.contains("api.ts"),
            "{text}"
        );
        assert!(
            text.contains("=== [2] impact src/auth.ts ===")
                && text.contains("direct dependents (1)")
                && text.contains("src/api.ts")
                && text.contains("src/app.ts")
                && text.contains("direct imports (0)"),
            "{text}"
        );
        assert!(
            text.contains("=== [3] impact verifyToken ===")
                && text.contains("likely call sites")
                && text.contains("verifyToken(t)"),
            "{text}"
        );
        assert!(
            text.contains("=== [4] impact src/auth.ts ===\nerror:")
                && text.contains("between 1 and 32"),
            "{text}"
        );
        assert!(
            text.contains("=== [5] read outside.txt ===\nroot marker"),
            "{text}"
        );
        server.stop();
    }
}
