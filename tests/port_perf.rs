//! `bykit port` names a listener from a process snapshot (it used to spawn `tasklist`).
#![cfg(windows)]

use assert_cmd::Command;
use std::net::TcpListener;

#[test]
fn lookup_names_this_process() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_string_lossy().into_owned();

    let out = Command::cargo_bin("bykit")
        .unwrap()
        // Keep test calls out of the real stats log.
        .env("BYKIT_STATS", "off")
        .args(["port", &port.to_string()])
        .output()
        .unwrap();

    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        text.trim(),
        format!("port {port}: pid {} {name}", std::process::id())
    );
}
