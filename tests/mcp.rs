use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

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
