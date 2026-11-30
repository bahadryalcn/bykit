use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpStream},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

const TIMEOUT: Duration = Duration::from_secs(15);

struct Server {
    child: Child,
    address: SocketAddr,
}

impl Server {
    fn start(root: &Path) -> Self {
        let mut child = Command::new(assert_cmd::cargo::cargo_bin!("bykit"))
            .current_dir(root.parent().unwrap())
            .env("BYKIT_STATS", "off")
            .arg("serve")
            .arg(root)
            .args(["--for", "60"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let mut server = Self {
            child,
            address: ([127, 0, 0, 1], 0).into(),
        };
        let (send, receive) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            let result = BufReader::new(stdout).read_line(&mut line);
            let _ = send.send(result.map(|_| line));
        });
        let url = receive.recv_timeout(TIMEOUT).unwrap().unwrap();
        server.address = url
            .trim()
            .strip_prefix("http://")
            .unwrap()
            .trim_end_matches('/')
            .parse()
            .unwrap();
        server
    }

    fn request(&self, request: &[u8]) -> String {
        let mut stream = TcpStream::connect_timeout(&self.address, TIMEOUT).unwrap();
        stream.set_read_timeout(Some(TIMEOUT)).unwrap();
        stream.set_write_timeout(Some(TIMEOUT)).unwrap();
        stream.write_all(request).unwrap();
        stream.shutdown(Shutdown::Write).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn error_responses_arrive_with_unread_input() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(dir.path());
    let mut post = b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 32768\r\n\r\n".to_vec();
    post.extend_from_slice(&[b'a'; 32 * 1024]);
    let response = server.request(&post);
    assert!(response.starts_with("HTTP/1.1 405 Method Not Allowed\r\n"));
    assert!(response.ends_with("\r\n\r\n405 Method Not Allowed"));

    let mut long = b"GET / HTTP/1.1\r\nHost: localhost\r\nX-Long: ".to_vec();
    long.extend_from_slice(&[b'a'; 32 * 1024]);
    let response = server.request(&long);
    assert!(response.starts_with("HTTP/1.1 431 Request Header Fields Too Large\r\n"));
    assert!(response.ends_with("\r\n\r\n431 Request Header Fields Too Large"));
}

#[test]
fn replacement_root_serves_new_entries_and_keeps_hard_links() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("site");
    let old = dir.path().join("old");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("file.txt"), "old").unwrap();
    let server = Server::start(&root);
    let request = b"GET /file.txt HTTP/1.1\r\nHost: localhost\r\n\r\n";
    assert!(server.request(request).ends_with("\r\n\r\nold"));

    fs::rename(&root, &old).unwrap();
    fs::create_dir(&root).unwrap();
    fs::write(old.join("new.txt"), "new").unwrap();
    fs::hard_link(old.join("new.txt"), root.join("file.txt")).unwrap();
    assert!(server.request(request).ends_with("\r\n\r\nnew"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        symlink(root.join("file.txt"), root.join("inside.txt")).unwrap();
        symlink(old.join("file.txt"), root.join("outside.txt")).unwrap();
        let inside = b"GET /inside.txt HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let outside = b"GET /outside.txt HTTP/1.1\r\nHost: localhost\r\n\r\n";
        assert!(server.request(inside).ends_with("\r\n\r\nnew"));
        assert!(server
            .request(outside)
            .starts_with("HTTP/1.1 404 Not Found\r\n"));
    }
}
