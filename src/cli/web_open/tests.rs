//! `linkwatch web open` (task 0567): a test `TcpListener` plays the service, the token file is a fake.

use super::*;
use crate::cli::web_approve::test_util::{TOKEN, answer, good, host, serve, service, web};

const CODE: &str = "abcdefghijklmnopqrstuvwx27";

fn go(web: &Web) -> (bool, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ok = run(web, &host(good), &mut out, &mut err);
    let (out, err) = (String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap());
    assert!(!out.contains(TOKEN) && !err.contains(TOKEN), "the token is printed: {out} {err}");
    (ok, out, err)
}

#[test]
fn the_link_has_the_checked_address_and_its_life() {
    let (addr, req) = service(answer("200 OK", &format!(r#"{{"code":"{CODE}","life_s":60}}"#)));
    let (ok, out, err) = go(&web(addr));
    assert!(ok && err.is_empty(), "{err}");
    assert!(out.lines().any(|l| l == format!("  http://{addr}/open?code={CODE}")), "{out}");
    assert!(out.contains("works once, for 60 seconds") && out.contains("sudo linkwatch web approve"), "{out}");
    let req = req.join().unwrap();
    assert!(req.starts_with("POST /api/host/link HTTP/1.0\r\n"), "{req}");
    assert!(req.contains(&format!("Authorization: Bearer {TOKEN}\r\n")) && !req.contains("Origin"), "{req}");
}

/// Every other answer: exit code 1, no link, and what to do. A code goes into an address and to the
/// terminal, so only letters and digits pass.
#[test]
fn no_link_is_printed_without_a_good_answer() {
    let bad_code = format!(r#"{{"code":"{CODE}\u001b[2J","life_s":60}}"#);
    let rows = [
        ("404 Not Found", "", "older than this command: sudo systemctl restart linkwatch"),
        ("401 Unauthorized", "token required", "refused the token"),
        ("429 Too Many Requests", "too many wrong tokens: wait 42 s", "too many wrong tokens came from the address of this command"),
        ("429 Too Many Requests", "too many wrong tokens: wait 42 s", "Wait 42 s, then run the command again"),
        ("429 Too Many Requests", "", "Wait one minute"),
        ("403 Forbidden", r#"{"error":"the token file is not valid"}"#, "said: the token file is not valid"),
        ("200 OK", "hello", "Another program answers"),
        ("200 OK", r#"{"code":"","life_s":60}"#, "Another program answers"),
        ("200 OK", bad_code.as_str(), "Another program answers"),
    ];
    for (status, body, want) in rows {
        let (addr, _req) = service(answer(status, body));
        let (ok, out, err) = go(&web(addr));
        assert!(!ok && out.is_empty() && err.contains(want), "{status} {body}: {out} {err}");
    }
}

/// The owner token goes only through the check of task 0575: another program on the port gets the
/// question without the token and nothing more.
#[test]
fn another_program_on_the_port_gets_no_token() {
    let (addr, h) = serve(vec!["HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello".into()]);
    let (ok, out, err) = go(&web(addr));
    assert!(!ok && out.is_empty() && err.contains("port busy"), "{err}");
    assert!(h.join().unwrap().1.iter().all(|r| !r.contains(TOKEN)));
}
