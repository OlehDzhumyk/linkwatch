//! A test `TcpListener` plays the service for the commands that send the owner token (`web approve`,
//! `web revoke`, `web devices`); the token file is a fake, the socket tables are of the kernel.

use super::Host;
use lw_check::service_socket::Sockets;
use lw_check::web_access;
use lw_config::Web;
use lw_config::credentials::{FileToken, Secret};
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) const TOKEN: &str = "owner-token-0123456789abcd";

pub(crate) fn good(_: &Path) -> FileToken {
    FileToken::Good(Secret::new(TOKEN.into()))
}

/// A data folder in memory. A revoke writes its file with `fsync` before the service answers, and a
/// command waits 1 s for the answer: on the busy disk of a CI host that failed by chance (task 0828).
pub(crate) fn memory_dir() -> tempfile::TempDir {
    let memory = Path::new("/dev/shm");
    if memory.is_dir() { tempfile::tempdir_in(memory).unwrap() } else { tempfile::tempdir().unwrap() }
}

/// The user of this test is the service user: it owns `/proc/self`.
pub(crate) fn host(read: fn(&Path) -> FileToken) -> Host {
    let path = PathBuf::from("/nonexistent/web-credentials.toml");
    Host { path, read, data_dir: PathBuf::from("/proc/self"), sockets: Box::new(Sockets::read) }
}

/// A port of 127.0.0.1 that nobody listens on. No other program can take it while the socket lives.
pub(crate) fn port_without_listener() -> (tokio::net::TcpSocket, SocketAddr) {
    let s = tokio::net::TcpSocket::new_v4().unwrap();
    s.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let addr = s.local_addr().unwrap();
    (s, addr)
}

pub(crate) fn web(listen: SocketAddr) -> Web {
    Web { listen: Some(listen), ..Default::default() }
}

pub(crate) fn answer(status: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

/// One request on `s`: the bytes up to the end of its body, or what came before the end of the stream.
pub(crate) fn read_request(s: &mut std::net::TcpStream) -> String {
    s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut req = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        let n = s.read(&mut buf).unwrap_or(0);
        req.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&req).to_string();
        let complete = text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
            let len = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().to_string()));
            body.len() >= len.and_then(|v| v.parse().ok()).unwrap_or(0)
        });
        if n == 0 || complete {
            return text;
        }
    }
}

/// A program on a port that takes one connection and answers one request per reply. The thread
/// gives the listener back (to see a later connection) and everything it read, with what came
/// after the last reply as the last text (empty: nothing came).
pub(crate) type Served = std::thread::JoinHandle<(TcpListener, Vec<String>)>;
pub(crate) fn serve(replies: Vec<String>) -> (SocketAddr, Served) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let h = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut reqs = Vec::new();
        for reply in replies {
            reqs.push(read_request(&mut s));
            // The client can be gone: it closes the connection when a check refuses.
            let _ = s.write_all(reply.as_bytes());
        }
        let _ = s.shutdown(std::net::Shutdown::Write);
        reqs.push(read_request(&mut s));
        (l, reqs)
    });
    (addr, h)
}

/// The answer of the linkwatch service to the token-free question of `web_access::ui_on`.
pub(crate) fn linkwatch_style() -> String {
    let css = format!("{} */\nbody {{}}\n", web_access::SIGNIN_STYLE_MARKER);
    format!("HTTP/1.1 200 OK\r\nContent-Type: text/css\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{css}", css.len())
}

/// The linkwatch service: it answers the marker question, then one request with `reply`. The thread
/// gives that request, after it checked that the question held no token.
pub(crate) fn service(reply: String) -> (SocketAddr, std::thread::JoinHandle<String>) {
    let (addr, h) = serve(vec![linkwatch_style(), reply]);
    let h = std::thread::spawn(move || {
        let (_, reqs) = h.join().unwrap();
        assert!(reqs[0].starts_with("GET /signin.css HTTP/1.0\r\n"), "{}", reqs[0]);
        assert!(!reqs[0].contains(TOKEN), "the question holds the token: {}", reqs[0]);
        reqs[1].clone()
    });
    (addr, h)
}

/// The linkwatch service for a command that asks more than once: one connection for each reply, as in
/// [`service`]. The thread gives the requests with the token.
pub(crate) fn service_for(replies: Vec<String>) -> (SocketAddr, std::thread::JoinHandle<Vec<String>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let h = std::thread::spawn(move || {
        let one = |reply: String| {
            let (mut s, _) = l.accept().unwrap();
            let question = read_request(&mut s);
            assert!(!question.contains(TOKEN), "the question holds the token: {question}");
            s.write_all(linkwatch_style().as_bytes()).unwrap();
            let request = read_request(&mut s);
            let _ = s.write_all(reply.as_bytes());
            request
        };
        replies.into_iter().map(one).collect()
    });
    (addr, h)
}
