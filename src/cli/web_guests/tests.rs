//! `linkwatch web revoke`, `web devices` and `web guests` (tasks 0443, 0566): a
//! test `TcpListener` plays the service; the token file is a fake.

use super::*;
use lw_check::web_access;
use lw_config::credentials::{FileToken, Secret};
use std::io::Read as _;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

const TOKEN: &str = "owner-token-0123456789abcd";

fn good(_: &Path) -> FileToken {
    FileToken::Good(Secret::new(TOKEN.into()))
}

fn host() -> Host {
    Host { path: PathBuf::from("/nonexistent/web-credentials.toml"), read: good }
}

fn web(listen: SocketAddr) -> Web {
    Web { listen: Some(listen), ..Default::default() }
}

fn answer(status: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

/// The linkwatch service: the token-free probe, then one request answered with `reply`; the
/// thread gives that request.
fn service(reply: String) -> (SocketAddr, std::thread::JoinHandle<String>) {
    let css = format!("{} */\nbody {{}}\n", web_access::SIGNIN_STYLE_MARKER);
    let probe = format!("HTTP/1.1 200 OK\r\nContent-Type: text/css\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{css}", css.len());
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let h = std::thread::spawn(move || {
        let mut last = String::new();
        for reply in [probe, reply] {
            let (mut s, _) = l.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
            let mut buf = vec![0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            last = String::from_utf8_lossy(&buf[..n]).into_owned();
            s.write_all(reply.as_bytes()).unwrap();
        }
        last
    });
    (addr, h)
}

fn printed(f: impl FnOnce(&mut dyn Write, &mut dyn Write) -> bool) -> (bool, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ok = f(&mut out, &mut err);
    let (out, err) = (String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap());
    assert!(!out.contains(TOKEN) && !err.contains(TOKEN), "the token is printed: {out} {err}");
    (ok, out, err)
}

#[test]
fn a_revoke_sends_the_name_with_the_bearer_token() {
    let (addr, req) = service(answer("200 OK", r#"{"revoked":1}"#));
    let (ok, out, err) = printed(|o, e| revoke(&web(addr), &Revoke::Name("guest-k7mq"), &host(), o, e));
    assert!(ok, "{err}");
    assert!(out.contains("Revoked guest-k7mq") && !out.contains("Also revoked"), "{out}");
    let req = req.join().unwrap();
    assert!(req.starts_with("POST /api/credentials/revoke HTTP/1.0\r\n"), "{req}");
    assert!(req.contains(&format!("Authorization: Bearer {TOKEN}\r\n")), "{req}");
    assert!(req.ends_with(r#"{"name":"guest-k7mq"}"#), "{req}");

    let (addr, req) = service(answer("200 OK", r#"{"revoked":3}"#));
    let (ok, out, _) = printed(|o, e| revoke(&web(addr), &Revoke::All, &host(), o, e));
    assert!(ok && out.contains("Revoked every device") && out.contains("Browsers of this computer stay"), "{out}");
    assert!(req.join().unwrap().ends_with(r#"{"all":true}"#));

    let (addr, _req) = service(answer("200 OK", r#"{"revoked":3}"#));
    let (ok, out, _) = printed(|o, e| revoke(&web(addr), &Revoke::Name("laptop"), &host(), o, e));
    assert!(ok && out.contains("that it approved: 2."), "{out}");

    let (addr, _req) = service(answer("404 Not Found", r#"{"error":"no device with this name"}"#));
    let (ok, _, err) = printed(|o, e| revoke(&web(addr), &Revoke::Name("phone"), &host(), o, e));
    assert!(!ok && err.contains("No device named phone"), "{err}");
}

#[test]
fn a_bad_name_sends_nothing() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    let (ok, _, err) = printed(|o, e| revoke(&web(l.local_addr().unwrap()), &Revoke::Name("Guest K7MQ"), &host(), o, e));
    assert!(!ok && err.contains("1 to 32 characters"), "{err}");
    assert!(l.accept().is_err(), "a request was sent");
}

/// `web devices` shows every key, `web guests` the view-only ones; no control character is printed.
#[test]
fn the_devices_are_listed_without_control_characters() {
    let list = r#"[
        {"name":"desk","kind":"host","created":"2026-12-20T18:00:00Z","expires":"2027-03-20T18:00:00Z","made_by":"open"},
        {"name":"laptop","kind":"full","created":"2026-12-20T18:00:00Z","expires":"2027-03-20T18:00:00Z","last_used":"2026-12-21","made_by":"token","label":"Firefox, Linux"},
        {"name":"guest-k7mq","kind":"view","created":"2026-12-20T18:00:00Z","made_by":"scan\u001b[2J","approved_by":"laptop"}]"#;
    let guest = "guest-k7mq  since 2026-12-20T18:00:00Z  no end date until the clock is synced  approved by laptop";
    let all = [
        "desk  full access, this computer  since 2026-12-20T18:00:00Z  until 2027-03-20T18:00:00Z  (open)",
        "laptop  full access  Firefox, Linux  since 2026-12-20T18:00:00Z  until 2027-03-20T18:00:00Z  last used 2026-12-21  (token)",
        "guest-k7mq  view only  since",
    ];
    for (show, shown, hidden) in [(Show::All, all.as_slice(), None), (Show::Guests, &[guest], Some("laptop  full"))] {
        let (addr, req) = service(answer("200 OK", list));
        let (ok, out, err) = printed(|o, e| super::list(&web(addr), show, &host(), o, e));
        assert!(ok, "{err}");
        for line in shown {
            assert!(out.contains(line), "{line}: {out}");
        }
        assert!(hidden.is_none_or(|h| !out.contains(h)), "{out}");
        assert!(!out.contains('\u{1b}'), "{out:?}");
        assert!(req.join().unwrap().starts_with("GET /api/credentials HTTP/1.0\r\n"));
    }
    for (show, want) in [(Show::All, "No device has its own sign-in"), (Show::Guests, "No guests.")] {
        let (addr, _req) = service(answer("200 OK", "[]"));
        let (ok, out, _) = printed(|o, e| super::list(&web(addr), show, &host(), o, e));
        assert!(ok && out.contains(want), "{out}");
    }
}
