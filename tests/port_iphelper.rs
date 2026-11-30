#![cfg(windows)]

use assert_cmd::cargo::cargo_bin_cmd;
use std::net::TcpListener;

fn lookup(port: u16) -> String {
    let output = cargo_bin_cmd!("bykit")
        // Keep test calls out of the real stats log.
        .env("BYKIT_STATS", "off")
        .args(["port", &port.to_string()])
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn finds_ipv4_and_ipv6_listeners_and_free_port() {
    let ipv4 = TcpListener::bind("127.0.0.1:0").unwrap();
    let ipv6 = TcpListener::bind("[::1]:0").unwrap();
    let wildcard = TcpListener::bind("[::]:0").unwrap();
    for listener in [&ipv4, &ipv6, &wildcard] {
        let port = listener.local_addr().unwrap().port();
        let output = lookup(port);
        assert!(
            output.contains(&format!("port {port}: pid {} ", std::process::id())),
            "{output}"
        );
    }
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    assert_eq!(lookup(port).trim(), format!("port {port}: free"));
}
