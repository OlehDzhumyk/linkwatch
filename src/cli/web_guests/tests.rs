//! `linkwatch web revoke`, `web devices` and `web guests` (tasks 0443, 0566): a
//! test `TcpListener` plays the service; the token file is a fake.

use super::*;
use crate::cli::web_approve::test_util::{TOKEN, answer, good, host, service, web};
use std::net::TcpListener;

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
    let (ok, out, err) = printed(|o, e| revoke(&web(addr), &Revoke::Name("guest-k7mq"), &host(good), o, e));
    assert!(ok, "{err}");
    assert!(out.contains("Revoked guest-k7mq") && !out.contains("Also revoked"), "{out}");
    let req = req.join().unwrap();
    assert!(req.starts_with("POST /api/credentials/revoke HTTP/1.0\r\n"), "{req}");
    assert!(req.contains(&format!("Authorization: Bearer {TOKEN}\r\n")), "{req}");
    assert!(req.ends_with(r#"{"name":"guest-k7mq"}"#), "{req}");

    let (addr, req) = service(answer("200 OK", r#"{"revoked":3}"#));
    let (ok, out, _) = printed(|o, e| revoke(&web(addr), &Revoke::All, &host(good), o, e));
    assert!(ok && out.contains("Revoked every device and every older sign-in"), "{out}");
    assert!(out.contains("Browsers on this computer (web open) stay signed in, but not when the key file was not valid"), "{out}");
    assert!(req.join().unwrap().ends_with(r#"{"all":true}"#));

    // The keys ended, but not the choice of home mode (task 0576): both are said, and the exit code is 1.
    for stays in [false, true] {
        let (addr, _req) = service(answer("200 OK", &format!(r#"{{"revoked":3,"everyone_stays":{stays}}}"#)));
        let (ok, out, err) = printed(|o, e| revoke(&web(addr), &Revoke::All, &host(good), o, e));
        assert!(ok != stays && out.contains("Revoked every device and every older sign-in"), "{out} {err}");
        assert_eq!(err.contains("sudo linkwatch web home everyone off"), stays, "{err}");
    }

    let (addr, _req) = service(answer("200 OK", r#"{"revoked":3}"#));
    let (ok, out, _) = printed(|o, e| revoke(&web(addr), &Revoke::Name("laptop"), &host(good), o, e));
    assert!(ok && out.contains("that it approved: 2."), "{out}");

    let (addr, _req) = service(answer("404 Not Found", r#"{"error":"no device with this name"}"#));
    let (ok, _, err) = printed(|o, e| revoke(&web(addr), &Revoke::Name("phone"), &host(good), o, e));
    assert!(!ok && err.contains("No device named phone"), "{err}");
}

#[test]
fn a_bad_name_sends_nothing() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    let (ok, _, err) = printed(|o, e| revoke(&web(l.local_addr().unwrap()), &Revoke::Name("Guest K7MQ"), &host(good), o, e));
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
        let (ok, out, err) = printed(|o, e| super::list(&web(addr), show, &host(good), o, e));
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
        let (ok, out, _) = printed(|o, e| super::list(&web(addr), show, &host(good), o, e));
        assert!(ok && out.contains(want), "{out}");
    }
}
