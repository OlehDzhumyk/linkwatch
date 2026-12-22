//! `linkwatch web home` (task 0571): a test `TcpListener` plays the service, the token file is a fake.
//! Documentation values only.

use super::*;
use crate::cli::web_approve::test_util::{TOKEN, answer, good, host, serve, service, service_for, web};
use serde_json::json;

fn go(web: &Web, action: &Action, typed: &str) -> (bool, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut input = typed.as_bytes();
    let ok = run(web, action, &host(good), &mut Io { out: &mut out, err: &mut err, input: &mut input });
    let (out, err) = (String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap());
    assert!(!out.contains(TOKEN) && !err.contains(TOKEN), "the token is printed: {out} {err}");
    (ok, out, err)
}

/// One Wi-Fi path in `state`; with `reason` it gives no offer.
fn body(state: &str, change: &str, ssid: &str, reason: Option<&str>) -> String {
    let mac = "00:00:5e:00:53:02";
    let saved = json!({ "router_mac": "00:00:5e:00:53:01", "ssids": ["TestNet", "TestNet-5"], "confirmed": "2026-12-01" });
    let path = json!({ "iface": "wlo1", "role": "wifi", "ssid": ssid, "router_ip": "192.0.2.1", "router_mac": mac, "state": state, "reason": reason });
    let offer = json!({ "change": change, "router_mac": mac, "ssids": [ssid], "seen": "5ee9", "declined": false });
    let details = json!({
        "saved": if state == "off" { Value::Null } else { saved },
        "bad_file": false,
        "networks": [path],
        "offer": if reason.is_some() { Value::Null } else { offer },
    });
    json!({ "state": state, "via": "host", "details": details }).to_string()
}

fn ok(body: &str) -> String {
    answer("200 OK", body)
}

/// Each state, and the next step for it. The cause of "not known" is that of the service.
#[test]
fn the_state_names_the_networks_and_the_next_step() {
    const PERMANENT: &str = "the router has a permanent neighbour entry (ip neigh), so linkwatch cannot tell which router answers";
    let on = "sudo linkwatch web home on";
    // (state, change, reason, texts of the output, the output names the command `on`)
    let rows = [
        ("off", "first", None, vec!["Home mode is off.", "wlo1 (Wi-Fi \"TestNet\"), router 192.0.2.1 (00:00:5e:00:53:02)\n"], true),
        (
            "home",
            "same",
            None,
            vec!["This computer is at home.", "Wi-Fi \"TestNet\" or \"TestNet-5\" (confirmed 2026-12-01)", ": home\n"],
            false,
        ),
        ("router_changed", "new_router", None, vec!["the router is different", ": another router\n", "Did you replace the router?"], true),
        ("away", "other_network", None, vec!["is not in the home network now", ": not home\n", "your home instead"], true),
        ("unknown", "", Some(PERMANENT), vec!["does not know now", ": not known\n", PERMANENT], false),
    ];
    for (state, change, reason, texts, command) in rows {
        let (addr, req) = service(ok(&body(state, change, "TestNet", reason)));
        let (done, out, err) = go(&web(addr), &Action::Show, "");
        assert!(done && err.is_empty(), "{state}: {err}");
        assert!(texts.iter().all(|t| out.contains(t)), "{state}: {out}");
        assert_eq!(out.contains(on), command, "{state}: {out}");
        assert!(req.join().unwrap().starts_with("GET /api/home HTTP/1.0\r\n"));
    }
    // At home, the reason why the Wi-Fi cannot be saved again is noise; "on" needs it.
    let why = "linkwatch does not know yet if this Wi-Fi has a password";
    for (action, shown) in [(Action::Show, false), (Action::On { yes: true }, true)] {
        let (addr, _req) = service(ok(&body("home", "", "TestNet", Some(why))));
        assert_eq!(go(&web(addr), &action, "").1.contains(why), shown);
    }
    let bad = body("off", "first", "TestNet", None).replace(r#""bad_file":false"#, r#""bad_file":true"#);
    let (addr, _req) = service(ok(&bad));
    let (_, out, _) = go(&web(addr), &Action::Show, "");
    assert!(out.starts_with("Home mode is off: the file of the home network is not valid (see: sudo linkwatch check)."), "{out}");
}

/// `web home on` shows the network and what changes, asks, and sends back what it showed. Only `yes` or
/// `--yes` sends it.
#[test]
fn on_asks_and_confirms_the_shown_network() {
    // (change, `--yes`, typed, sent, texts before the question)
    let rows = [
        ("first", false, "yes\n", true, vec!["Network now: router 00:00:5e:00:53:02, Wi-Fi \"TestNet\"", "New devices still ask once."]),
        ("first", false, "y\n", false, vec!["Type yes to go on"]),
        ("first", false, "", false, vec![]),
        ("first", true, "", true, vec!["Make this network your home?"]),
        ("same", true, "", true, vec!["This is your home network already."]),
        ("new_router", false, "yes\n", true, vec!["Confirm only if you replaced it.", "Home until now: router 00:00:5e:00:53:01"]),
        ("other_network", false, "no\n", false, vec!["another network than your home", "Home until now: router 00:00:5e:00:53:01"]),
    ];
    for (change, yes, typed, sent, texts) in rows {
        let case = format!("{change}, --yes {yes}, typed {typed:?}");
        let state = if change == "first" { "off" } else { "away" };
        let mut replies = vec![ok(&body(state, change, "TestNet", None))];
        replies.extend(sent.then(|| ok(&body("home", "same", "TestNet", None))));
        let (addr, reqs) = service_for(replies);
        let (done, out, err) = go(&web(addr), &Action::On { yes }, typed);
        assert_eq!((done, err.as_str()), (sent, if sent { "" } else { "nothing changed\n" }), "{case}: {out}");
        assert!(texts.iter().all(|t| out.contains(t)), "{case}: {out}");
        assert_eq!((out.contains("Type yes"), out.contains("Home mode is on.")), (!yes, sent), "{case}: {out}");
        let reqs = reqs.join().unwrap();
        assert!(reqs[0].starts_with("GET /api/home "), "{case}: {}", reqs[0]);
        let Some(post) = reqs.get(1) else { continue };
        assert!(post.starts_with("POST /api/home HTTP/1.0\r\n") && post.contains(&format!("Bearer {TOKEN}\r\n")), "{case}: {post}");
        let sent: Value = serde_json::from_str(post.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(sent, json!({ "on": true, "seen": "5ee9" }), "{case}: \"everyone\" is never sent");
    }
}

/// Without an offer the command says why and asks nothing.
#[test]
fn on_without_a_possible_network_gives_the_reason() {
    let why = "linkwatch does not know if this Wi-Fi has a password, and scan_s = 0 in the configuration prevents the scan that shows it";
    let (addr, _req) = service(ok(&body("off", "", "TestNet", Some(why))));
    let (done, out, err) = go(&web(addr), &Action::On { yes: true }, "");
    assert!(!done && out.contains(why) && err.contains("no network can be your home now; nothing changed"), "{out} {err}");
}

#[test]
fn off_asks_nothing() {
    let (addr, req) = service(ok(&body("off", "first", "TestNet", None)));
    let (done, out, err) = go(&web(addr), &Action::Off, "");
    assert!(done && err.is_empty() && out.starts_with("Home mode is off."), "{out} {err}");
    let req = req.join().unwrap();
    assert!(req.starts_with("POST /api/home ") && req.ends_with(r#"{"on":false}"#), "{req}");
}

/// Every other answer: exit code 1 and what to do. A long reason is whole.
#[test]
fn an_error_of_the_service_is_shown_whole() {
    let changed = "the network changed after you looked at it; look again, nothing was saved";
    let error = |why: &str| json!({ "error": why }).to_string();
    let rows = [
        ("404 Not Found", String::new(), "older than this command: sudo systemctl restart linkwatch"),
        ("401 Unauthorized", "token required".into(), "refused the token"),
        ("409 Conflict", error(changed), changed),
        (
            "500 Internal Server Error",
            error("web-home.toml: no space left on device"),
            "did not save the change: web-home.toml: no space left",
        ),
        ("503 Service Unavailable", error("home mode is not available in this process"), "home mode is not available"),
        ("200 OK", "hello".into(), "Another program answers"),
        ("200 OK", r#"{"state":"home","via":"view"}"#.into(), "Another program answers"),
    ];
    for (status, body, want) in rows {
        for action in [Action::Show, Action::On { yes: true }, Action::Off] {
            let (addr, _req) = service(answer(status, &body));
            let (done, out, err) = go(&web(addr), &action, "");
            assert!(!done && out.is_empty() && err.contains(want), "{status} {body}: {out} {err}");
        }
    }
}

/// The name of a Wi-Fi comes from the radio: it stays readable in every language and moves no cursor.
#[test]
fn a_wifi_name_reaches_the_terminal_as_text_only() {
    let (addr, _req) = service(ok(&body("off", "first", "Дім \u{1b}[2J\u{202e}\n7", None)));
    let (_, out, _) = go(&web(addr), &Action::Show, "");
    assert!(out.contains("\"Дім ?[2J??7\""), "{out:?}");
}

/// The owner token goes only through the check of task 0575: another program on the port gets the
/// question without the token and nothing more.
#[test]
fn another_program_on_the_port_gets_no_token() {
    for action in [Action::Show, Action::On { yes: true }, Action::Off] {
        let (addr, h) = serve(vec!["HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello".into()]);
        let (done, out, err) = go(&web(addr), &action, "");
        assert!(!done && out.is_empty() && err.contains("port busy"), "{err}");
        assert!(h.join().unwrap().1.iter().all(|r| !r.contains(TOKEN)));
    }
}
