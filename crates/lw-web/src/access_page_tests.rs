//! What the access page asks (task 0568, docs/design/home-mode.md §5): the waiting browsers without
//! their codes, the match and the approval by 4 characters, and the rejection. The rows of the table
//! itself are in `pairing_tests`.

use super::test_keys::*;
use super::test_util::{AUTH, TOK, json};
use super::*;
use crate::model::{IfaceRole, WifiStation};
use serde_json::Value;

const DESK: &str = "hostsecrethostsecrethost23";
const LAPTOP: &str = "fullsecretfullsecretfull23";
const VIEW: &str = "viewsecretviewsecretview23";
const OTHER_PHONE: &str = "192.0.2.78";

fn keys() -> GuestList {
    list(vec![key("desk", KeyKind::Host, DESK), key("laptop", KeyKind::Full, LAPTOP), key("tv", KeyKind::View, VIEW)])
}

async fn post(st: &AppState, peer: &str, who: &str, what: &str, body: &str) -> Got {
    ask(st, peer, ("POST", &format!("/api/pair/{what}")), &[who], body).await
}

fn by_code(code: &str) -> String {
    format!(r#"{{"code":"{code}"}}"#)
}

fn approve(code: &str) -> String {
    format!(r#"{{"code":"{code}","kind":"view"}}"#)
}

/// The id of the browser with `code`, as the access page gets it.
async fn id_of(st: &AppState, code: &str) -> String {
    let got = post(st, FAR, &with(LAPTOP), "match", &by_code(code)).await;
    assert_eq!(got.code, 200, "{}", got.body);
    json(&got.body)["id"].as_str().unwrap().to_string()
}

/// No 4 characters of the code in the answer, with or without the hyphen. `name` is left out: a
/// default name holds the 4 characters that the caller typed.
fn assert_no_code(body: &str, code: &str, case: &str) {
    let mut v: Value = json(body);
    if let Some(o) = v.as_object_mut() {
        o.remove("name");
        o.remove("id");
    }
    let text = v.to_string();
    for part in [&code[..4], &code[5..]] {
        assert!(!text.contains(part), "{case}: the answer holds {part} of {code}: {text}");
    }
}

/// Each route with each credential: who gets an answer, and that only the command on the host gets a
/// code. `view = "open"` gives nobody more.
#[tokio::test]
async fn only_the_command_on_the_host_gets_a_code() {
    // (who, address, header, the list, match and reject, a view approval, codes)
    let rows = [
        ("the command", "127.0.0.1", AUTH.to_string(), 200, 200, 200, true),
        ("the command, own address", AT_HOST, AUTH.to_string(), 200, 200, 200, true),
        ("Bearer from another device", FAR, AUTH.to_string(), 200, 200, 200, false),
        ("a host key", AT_HOST, with(DESK), 200, 200, 200, false),
        ("a host key from another device", FAR, with(DESK), 401, 401, 401, false),
        ("a full key", FAR, with(LAPTOP), 200, 200, 200, false),
        ("a full key on the host", AT_HOST, with(LAPTOP), 200, 200, 200, false),
        ("an old cookie", FAR, with(TOK), 200, 200, 403, false),
        ("a view key", FAR, with(VIEW), 403, 403, 403, false),
        ("nobody", FAR, "X-None: 1".into(), 401, 401, 401, false),
        ("nobody on the host", "127.0.0.1", "X-None: 1".into(), 401, 401, 401, false),
    ];
    for open_view in [false, true] {
        for (who, peer, header, reads, changes, approves, codes) in &rows {
            let case = format!("{who}, open view {open_view}");
            let dir = tempfile::tempdir().unwrap();
            write_list(dir.path(), &keys());
            let st = AppState { open_view, ..state_in(dir.path(), Live::new()) };
            let (code, wait) = waiting(&st).await;
            let (id, head) = (id_of(&st, &code).await, &code[..4]);

            let got = ask(&st, peer, ("GET", "/api/pair"), &[header], "").await;
            assert_eq!(got.code, *reads, "{case}: the list: {}", got.body);
            assert_eq!(got.body.contains(&code), *codes, "{case}: {}", got.body);
            if *reads == 200 && !codes {
                assert_no_code(&got.body, &code, &case);
                assert_eq!(json(&got.body)[0]["id"], id.as_str(), "{case}: {}", got.body);
            }
            let got = post(&st, peer, header, "match", &by_code(head)).await;
            assert_eq!(got.code, *changes, "{case}: match: {}", got.body);
            if got.code == 200 {
                assert_no_code(&got.body, &code, &case);
            }
            let got = post(&st, peer, header, "approve", &approve(head)).await;
            assert_eq!(got.code, *approves, "{case}: approve: {}", got.body);
            if got.code == 200 {
                assert_eq!(got.body.contains(&code), *codes, "{case}: {}", got.body);
                let again = post(&st, peer, header, "approve", &approve(&code)).await;
                assert!(again.code == 409 && !again.body.contains(head), "{case}: {} {}", again.code, again.body);
            }
            let got = post(&st, peer, header, "reject", &format!(r#"{{"id":"{id}"}}"#)).await;
            assert_eq!(got.code, *changes, "{case}: reject: {}", got.body);
            let state = ask(&st, FAR, ("GET", "/signin/pair/status"), &[&wait], "").await;
            assert_eq!(json(&state.body)["state"], if *changes == 200 { "rejected" } else { "waiting" }, "{case}");
        }
    }
}

/// The fields of a waiting browser: the path is the interface with the own address of the connection,
/// with the Wi-Fi network when it has one.
#[tokio::test]
async fn a_waiting_browser_has_its_label_address_and_path() {
    let live = Live::new();
    let path = |name: &str, role: IfaceRole, ip: &str, ssid: Option<&str>| {
        let mut last = crate::demo::sample(name, role);
        last.link.as_mut().expect("a read link").ipv4 = Some(ip.parse().unwrap());
        let wifi = ssid.map(|s| WifiStation { iface: name.into(), connected: true, ssid: Some(s.into()), ..Default::default() });
        (name.to_string(), live::IfaceLive { name: name.into(), last: Some(last), wifi, ..Default::default() })
    };
    live.update(|s| {
        s.ifaces.extend([
            path("eth0", IfaceRole::Ethernet, "192.0.2.10", None),
            path("wlo1", IfaceRole::Wifi, "192.0.2.11", Some("example-net")),
        ]);
    });
    // (own address of the connection, the path)
    let rows = [
        ("192.0.2.10", serde_json::json!({"iface": "eth0", "network": null})),
        ("192.0.2.11", serde_json::json!({"iface": "wlo1", "network": "example-net"})),
        ("::ffff:192.0.2.11", serde_json::json!({"iface": "wlo1", "network": "example-net"})),
        ("198.51.100.1", Value::Null),
    ];
    for (local, want) in rows {
        let dir = tempfile::tempdir().unwrap();
        write_list(dir.path(), &keys());
        let st = state_in(dir.path(), live.clone());
        ask_at(&st, Place { peer: FAR, local, host: HOST }, ("GET", "/signin"), &[PHONE], "").await;
        let got = ask(&st, FAR, ("GET", "/api/pair"), &[&with(LAPTOP)], "").await;
        let list = json(&got.body);
        let e = &list[0];
        assert_eq!((&e["label"], &e["ip"], &e["path"]), (&"Chrome, Android".into(), &FAR.into(), &want), "{local}: {list}");
        assert!(e["age_s"].is_u64(), "{list}");
        let mut fields: Vec<_> = e.as_object().unwrap().keys().map(String::as_str).collect();
        fields.sort_unstable();
        assert_eq!(fields, ["age_s", "id", "ip", "label", "path"], "{local}");
    }
}

/// 4 characters find a browser that waits, and nothing else: not after an approval or a rejection, and
/// not when the page showed another browser. Other lengths are 400.
#[tokio::test]
async fn four_characters_approve_only_the_browser_that_waits() {
    let dir = tempfile::tempdir().unwrap();
    write_list(dir.path(), &keys());
    let st = state_in(dir.path(), Live::new());
    let laptop = with(LAPTOP);
    let (code, wait) = waiting(&st).await;
    let (other, _) = waiting(&st).await;
    let (id, other_id) = (id_of(&st, &code).await, id_of(&st, &other).await);
    let typed = code[..4].to_ascii_uppercase().replace('0', "O").replace('1', "l");
    for (what, body) in [("match", by_code(&code[..3])), ("approve", approve(&code[..6])), ("match", by_code("")), ("match", "{}".into())] {
        let got = post(&st, FAR, &laptop, what, &body).await;
        assert_eq!(got.code, 400, "{what} {body}: {}", got.body);
    }
    let with_id = |id: &str| format!(r#"{{"code":"{typed}","kind":"view","id":"{id}"}}"#);
    assert_eq!(post(&st, FAR, &laptop, "match", &by_code(&typed)).await.code, 200);
    assert_eq!(post(&st, FAR, &laptop, "approve", &with_id(&other_id)).await.code, 404, "the page showed another browser");
    let got = post(&st, FAR, &laptop, "approve", &with_id(&id)).await;
    assert_eq!(got.code, 200, "{}", got.body);
    for (what, body, want) in [("match", by_code(&typed), 404), ("approve", approve(&typed), 409)] {
        assert_eq!(post(&st, FAR, &laptop, what, &body).await.code, want, "{what} of an approved browser");
    }
    assert_eq!(ask(&st, FAR, ("GET", "/signin/pair/done"), &[&wait], "").await.code, 303);
    for (what, body) in [("match", by_code(&typed)), ("approve", approve(&typed)), ("reject", format!(r#"{{"id":"{id}"}}"#))] {
        assert_eq!(post(&st, FAR, &laptop, what, &body).await.code, 404, "{what} of a browser that is signed in");
    }
    assert_eq!(post(&st, FAR, &laptop, "reject", &format!(r#"{{"id":"{other_id}"}}"#)).await.code, 200);
    for (what, body) in [("match", by_code(&other[..4])), ("approve", approve(&other[..4])), ("approve", approve(&other))] {
        assert_eq!(post(&st, FAR, &laptop, what, &body).await.code, 404, "{what} of a rejected browser");
    }
    // The page of the QR shows the code of its entry, so it takes no 4 characters.
    let (third, _) = {
        let got = ask(&st, OTHER_PHONE, ("GET", "/signin"), &[PHONE], "").await;
        (got.body.split_once(r#"id="pair-code">"#).unwrap().1[..9].to_string(), got.pair)
    };
    let page = ask(&st, FAR, ("GET", &format!("/pair?code={}", &third[..4])), &[&laptop], "").await;
    assert!(page.code == 400 && !page.body.contains(&third), "{}", page.body);
    let form = ask(&st, FAR, ("POST", "/pair"), &[&laptop], &format!("code={}&kind=view", &third[..4])).await;
    assert!(form.code == 400 && !form.body.contains(&third), "{}", form.body);
}

/// A rejected browser reads why, in both languages, and signs in with the token. Its address gets no
/// new code; another address, and every client of a proxy on this computer, does.
#[tokio::test]
async fn a_rejected_browser_reads_why_and_can_use_the_token() {
    // (address, blocked)
    for (peer, blocked) in [(FAR, true), ("127.0.0.1", false), ("::1", false), (AT_HOST, false)] {
        for (lang, refused, no_code) in [
            ("en", "The owner refused this browser.", "in 10 minutes at the latest"),
            ("uk", "Власник відхилив запит цього браузера.", "не пізніше ніж за 10 хвилин"),
        ] {
            let case = format!("{peer} {lang}");
            let dir = tempfile::tempdir().unwrap();
            write_list(dir.path(), &keys());
            let st = state_in(dir.path(), Live::new());
            let lang = format!("Accept-Language: {lang}");
            let page = ask(&st, peer, ("GET", "/signin"), &[PHONE, &lang], "").await;
            assert!(page.body.contains(&format!(r#"data-rejected="{refused}""#)), "{case}: the script has no text: {}", page.body);
            let wait = format!("Cookie: linkwatch_pair={}", page.pair.unwrap());
            let list = ask(&st, AT_HOST, ("GET", "/api/pair"), &[&with(DESK)], "").await;
            let id = json(&list.body)[0]["id"].as_str().unwrap().to_string();
            let got = post(&st, AT_HOST, &with(DESK), "reject", &format!(r#"{{"id":"{id}"}}"#)).await;
            assert_eq!((got.code, json(&got.body)), (200, serde_json::json!({"rejected": true, "blocked": blocked})), "{case}");

            let done = ask(&st, peer, ("GET", "/signin/pair/done"), &[&wait, &lang], "").await;
            assert!(done.code == 200 && done.cookie.is_none() && done.body.contains(refused), "{case}: {}", done.body);
            for headers in [vec![lang.as_str()], vec![wait.as_str(), lang.as_str()]] {
                let page = ask(&st, peer, ("GET", "/"), &headers, "").await;
                assert_eq!(page.body.contains(no_code), blocked, "{case}: {}", page.body);
                assert_eq!((page.body.contains(r#"id="pair-code""#), page.pair.is_some()), (!blocked, !blocked), "{case}");
                assert_eq!(page.body.contains("<details open"), blocked, "{case}: the token form: {}", page.body);
            }
            assert!(ask(&st, OTHER_PHONE, ("GET", "/signin"), &[], "").await.pair.is_some(), "{case}: another address");
            let form = ask(&st, peer, ("POST", "/signin"), &[], &format!("token={TOK}&next=%2F")).await;
            assert!(form.code == 303 && form.cookie.is_some(), "{case}: the token form: {}", form.body);
        }
    }
}

/// `signin.js` stops on every end state, and its text is in the page.
#[test]
fn the_script_knows_every_end_state() {
    let js = include_str!("signin.js");
    for state in ["approved", "waiting", "rejected", "expired", "gone"] {
        assert!(js.contains(&format!(r#"s.state === "{state}""#)), "{state}");
    }
}
