//! `linkwatch web approve` (task 0443 step 2, docs/design/web-pairing.md §6, §12 row 16): a test
//! `TcpListener` plays the service; the token file is a fake.

use super::*;
use lw_config::credentials::{FileToken, Secret};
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

/// One request on `l`: the bytes up to the end of its body.
fn read_request(s: &mut std::net::TcpStream) -> String {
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

/// A program on a port that answers one connection per reply, in turn; the thread gives the
/// listener back (to see a later connection) and the requests it read.
type Served = std::thread::JoinHandle<(TcpListener, Vec<String>)>;
fn serve(replies: Vec<String>) -> (SocketAddr, Served) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let h = std::thread::spawn(move || {
        let mut reqs = Vec::new();
        for reply in replies {
            let (mut s, _) = l.accept().unwrap();
            reqs.push(read_request(&mut s));
            s.write_all(reply.as_bytes()).unwrap();
        }
        (l, reqs)
    });
    (addr, h)
}

/// The answer of the linkwatch service to the token-free probe of `web_access::ui_answers`.
fn linkwatch_style() -> String {
    let css = format!("{} */\nbody {{}}\n", web_access::SIGNIN_STYLE_MARKER);
    format!("HTTP/1.1 200 OK\r\nContent-Type: text/css\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{css}", css.len())
}

/// The linkwatch service: it answers the probe, then one request with `reply`. The thread gives
/// that request, after it checked that the probe held no token.
fn service(reply: String) -> (SocketAddr, std::thread::JoinHandle<String>) {
    let (addr, h) = serve(vec![linkwatch_style(), reply]);
    let h = std::thread::spawn(move || {
        let (_, reqs) = h.join().unwrap();
        assert!(reqs[0].starts_with("GET /signin.css HTTP/1.0\r\n"), "{}", reqs[0]);
        assert!(!reqs[0].contains(TOKEN), "the probe holds the token: {}", reqs[0]);
        reqs[1].clone()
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

const APPROVED: &str =
    r#"{"code":"k7mq-2xfp","ip":"192.0.2.30","user_agent":"Firefox on Android","kind":"full","name":"firefox-android-k7mq"}"#;

#[test]
fn an_approval_sends_the_bearer_token_and_json_and_says_who_got_in() {
    let (addr, req) = service(answer("200 OK", APPROVED));
    let (ok, out, err) = go(&web(addr), Some("K7MQ 2XFP"), &host(good));
    assert!(ok, "{err}");
    assert!(out.contains("Approved k7mq-2xfp (Firefox on Android, 192.0.2.30): full access as firefox-android-k7mq"), "{out}");
    assert!(out.contains("web revoke firefox-android-k7mq"), "{out}");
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

/// Review f3: the token goes only to linkwatch. Another program on the port gets the token-free
/// probe and nothing more.
#[test]
fn another_program_on_the_port_is_named_and_gets_no_token() {
    let (addr, h) = serve(vec!["HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello".to_string()]);
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    assert!(err.contains("port busy"), "{err}");
    let (l, reqs) = h.join().unwrap();
    assert!(reqs[0].starts_with("GET /signin.css HTTP/1.0\r\n") && !reqs[0].contains(TOKEN), "{}", reqs[0]);
    l.set_nonblocking(true).unwrap();
    assert!(l.accept().is_err(), "a second request (with the token) was sent");
}

/// Step 3: `--view [--name]` sends kind view and the name; the answer names the guest and how to
/// revoke it. A bad name sends nothing.
#[test]
fn a_view_approval_sends_the_kind_and_the_name() {
    let reply = r#"{"code":"k7mq-2xfp","ip":"192.0.2.30","user_agent":"Firefox on Android","kind":"view","name":"phone-2"}"#;
    let (addr, req) = service(answer("200 OK", reply));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ok = run_as(&web(addr), Some("k7mq-2xfp"), &Kind::View(Some("phone-2")), &host(good), &mut out, &mut err);
    let (out, err) = (String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap());
    assert!(ok, "{err}");
    assert!(out.contains("view-only access as phone-2 (revoke: sudo linkwatch web revoke phone-2)"), "{out}");
    assert!(req.join().unwrap().ends_with(r#"{"code":"k7mq-2xfp","kind":"view","name":"phone-2"}"#));

    let (addr, _req) = service(answer("409 Conflict", r#"{"error":"cannot add the guest: at most 20 guests; the list has 21"}"#));
    let mut err = Vec::new();
    assert!(!run_as(&web(addr), Some("k7mq-2xfp"), &Kind::View(None), &host(good), &mut Vec::new(), &mut err));
    let err = String::from_utf8(err).unwrap();
    assert!(err.contains("at most 20 guests") && !err.contains("already approved"), "{err}");

    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    let mut err = Vec::new();
    assert!(!run_as(
        &web(l.local_addr().unwrap()),
        Some("k7mq-2xfp"),
        &Kind::View(Some("Phone 2")),
        &host(good),
        &mut Vec::new(),
        &mut err
    ));
    assert!(String::from_utf8(err).unwrap().contains("a name has 1 to 32 characters"));
    assert!(l.accept().is_err(), "a request was sent");
}
