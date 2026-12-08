//! `linkwatch web approve` (task 0443 step 2, docs/design/web-pairing.md §6, §12 row 16): a test
//! `TcpListener` plays the service; the token file is a fake.

use super::*;
use lw_config::credentials::{FileToken, Secret};
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::time::Duration;

const TOKEN: &str = "owner-token-0123456789abcd";

fn good(_: &Path) -> FileToken {
    FileToken::Good(Secret::new(TOKEN.into()))
}
fn missing(_: &Path) -> FileToken {
    FileToken::Missing
}
fn bad(_: &Path) -> FileToken {
    FileToken::Bad("unknown key".into())
}

fn host(read: fn(&Path) -> FileToken) -> Host {
    Host { path: PathBuf::from("/nonexistent/web-credentials.toml"), read }
}

fn web(listen: SocketAddr) -> lw_config::Web {
    lw_config::Web { listen: Some(listen), ..Default::default() }
}

fn answer(status: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

/// A service that answers one request with `reply`; the thread gives the request it read.
fn service(reply: String) -> (SocketAddr, std::thread::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let h = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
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
                break;
            }
        }
        s.write_all(reply.as_bytes()).unwrap();
        String::from_utf8_lossy(&req).to_string()
    });
    (addr, h)
}

/// A free port where nothing listens.
fn nobody() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap()
}

fn go(web: &lw_config::Web, code: Option<&str>, host: &Host) -> (bool, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ok = run(web, code, host, &mut out, &mut err);
    let (out, err) = (String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap());
    assert!(!out.contains(TOKEN) && !err.contains(TOKEN), "the token is printed: {out} {err}");
    (ok, out, err)
}

const APPROVED: &str = r#"{"code":"k7mq-2xfp","ip":"192.0.2.30","user_agent":"Firefox on Android","kind":"full"}"#;

#[test]
fn an_approval_sends_the_bearer_token_and_json_and_says_who_got_in() {
    let (addr, req) = service(answer("200 OK", APPROVED));
    let (ok, out, err) = go(&web(addr), Some("K7MQ 2XFP"), &host(good));
    assert!(ok, "{err}");
    assert!(out.contains("Approved k7mq-2xfp (Firefox on Android, 192.0.2.30): full access."), "{out}");
    let req = req.join().unwrap();
    assert!(req.starts_with("POST /api/pair/approve HTTP/1.0\r\n"), "{req}");
    assert!(req.contains(&format!("Authorization: Bearer {TOKEN}\r\n")), "{req}");
    assert!(req.contains("Content-Type: application/json\r\n"), "{req}");
    assert!(req.ends_with(r#"{"code":"k7mq-2xfp","kind":"full"}"#), "{req}");
    assert!(!req.to_ascii_lowercase().contains("origin:"), "{req}");
}

#[test]
fn the_config_token_is_used_before_the_file() {
    let (addr, req) = service(answer("200 OK", APPROVED));
    let w = lw_config::Web { token: Some("config-token-0123456789".into()), ..web(addr) };
    let (ok, _, err) = go(&w, Some("k7mq-2xfp"), &host(missing));
    assert!(ok, "{err}");
    assert!(req.join().unwrap().contains("Authorization: Bearer config-token-0123456789\r\n"));
}

#[test]
fn unknown_and_used_codes_fail_with_their_reason() {
    let (addr, _req) = service(answer("404 Not Found", r#"{"error":"no waiting sign-in"}"#));
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    assert!(err.contains("No waiting sign-in with code k7mq-2xfp. Codes live 5 minutes"), "{err}");

    let (addr, _req) = service(answer("409 Conflict", r#"{"error":"already approved"}"#));
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    assert!(err.contains("Code k7mq-2xfp is already approved."), "{err}");
}

#[test]
fn no_service_is_said_with_the_start_command() {
    let addr = nobody();
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    assert!(err.contains(&format!("does not answer on {addr}: sudo systemctl start linkwatch")), "{err}");
}

/// No token, a bad file or a bad code: nothing is sent.
#[test]
fn without_a_token_or_a_code_no_request_is_sent() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    let addr = l.local_addr().unwrap();
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(missing));
    assert!(!ok);
    assert!(err.contains("sudo linkwatch web token --new"), "{err}");
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(bad));
    assert!(!ok);
    assert!(err.contains("the token file is not valid"), "{err}");
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xf"), &host(good));
    assert!(!ok);
    assert!(err.contains("8 characters"), "{err}");
    assert!(l.accept().is_err(), "a request was sent");
}

#[test]
fn without_a_code_the_waiting_browsers_are_listed() {
    let list = r#"[{"code":"k7mq-2xfp","age_s":42,"ip":"192.0.2.30","user_agent":"Firefox\u001b[2J on Android"}]"#;
    let (addr, req) = service(answer("200 OK", list));
    let (ok, out, err) = go(&web(addr), None, &host(good));
    assert!(ok, "{err}");
    assert!(out.contains("k7mq-2xfp") && out.contains("42 s") && out.contains("192.0.2.30"), "{out}");
    assert!(!out.contains('\u{1b}'), "a control character reaches the terminal: {out:?}");
    assert!(req.join().unwrap().starts_with("GET /api/pair HTTP/1.0\r\n"));

    let (addr, _req) = service(answer("200 OK", "[]"));
    let (ok, out, _) = go(&web(addr), None, &host(good));
    assert!(ok);
    assert!(out.contains("No browser waits for approval."), "{out}");
}

#[test]
fn another_program_on_the_port_is_named() {
    let (addr, _req) = service("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello".to_string());
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    assert!(err.contains("port busy"), "{err}");
}
