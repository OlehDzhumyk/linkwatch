//! "Full access for everyone" at the routes (task 0576, docs/design/home-mode.md §3, §6): E1-E7, D1-D15,
//! the rights without a key, the life of the choice and the live stream. The rules alone are tested in
//! `lw_core::home_network`. Documentation values only.

use super::pairing_routes::log_tests::capture;
use super::test_keys::*;
use super::test_util::{AUTH, TOK, json};
use super::*;
use crate::caller::{By, Caller, Ends, LocalAddr};
use crate::guests::owner_fingerprint;
use crate::model::{HomeFacts, HomePath, HomeRecord, IfaceRole, OwnAddr, PeerRoute, WifiPassword};
use axum::extract::ConnectInfo;
use futures::StreamExt as _;
use futures::future::join_all;
use lw_config::home;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tokio::sync::Semaphore;
use tower_service::Service as _;

pub(crate) mod world;
use world::*;

const OFF: &str = r#"{"on":false}"#;
const EVERYONE_OFF: &str = r#"{"everyone":false}"#;

/// The requests of each row: reads, a live stream, and one that changes something (home mode off).
fn requests() -> [Try; 4] {
    [Try::get("/api/status"), Try::head("/api/status"), Try::get("/api/live"), Try::post("/api/home", OFF)]
}

// ---------- the rules at the routes ----------

/// A row of [`each_rule_alone_refuses_a_request_without_a_key`]: the change of the host, the change of the
/// request.
type Rule = (&'static str, fn(&mut World), fn(&mut Try));

/// Another route or no route: E5. A late answer: [`a_slow_route_answer_holds_nothing_else`].
fn e5_routes() -> [Rule; 5] {
    [
        ("E5 the route leaves by a VPN", |w| w.route = Some(|_, _| Some(PeerRoute { iface: "wg0".into(), via_gateway: false })), |_| {}),
        ("E5 the route has a gateway", |w| w.route = Some(|_, _| Some(PeerRoute { iface: "eth0".into(), via_gateway: true })), |_| {}),
        ("E5 the lookup failed", |w| w.route = Some(|_, _| None), |_| {}),
        ("E5 the lookup has a fault", |w| w.route = Some(|_, _| panic!("a fault of the test")), |_| {}),
        ("E5 this system has no lookup", |w| w.route = None, |_| {}),
    ]
}

fn host_rules() -> Vec<Rule> {
    vec![
        ("E1 the choice is off", |w| w.record.everyone_for = None, |_| {}),
        ("E1 the choice of another owner token", |w| w.record.everyone_for = Some("fedcba9876543210".into()), |_| {}),
        ("E1 home mode is off", |w| w.record = w.record.turned_off(), |_| {}),
        ("E2 the network is not home", |w| w.eth().gateway_mac = Some(OTHER_ROUTER.into()), |_| {}),
        ("E2 the peer is of another subnet", |_| {}, |t| t.peer = "203.0.113.50"),
        ("E2 the facts are 15.1 s old", |w| w.facts.read_boot_ns = Some(BOOT_NS.get() - 15_100_000_000), |_| {}),
        ("E2 the facts are of the future", |w| w.facts.read_boot_ns = Some(BOOT_NS.get() + 1), |_| {}),
        ("E2 no facts yet: the service started again", |w| w.facts = HomeFacts::default(), |_| {}),
        ("E2 the own addresses are not known", |w| w.facts.own_addrs = None, |_| {}),
        ("E3 the password of the Wi-Fi is not known", |w| w.wifi().password = WifiPassword::NotKnown, |_| {}),
        ("E3 the Wi-Fi has no password", |w| w.wifi().password = WifiPassword::No, |_| {}),
        ("E4 the peer is the router", |_| {}, |t| t.peer = ROUTER_IP),
        ("E4 a router is not known", |w| w.wifi().gateway_ip = None, |_| {}),
        ("E5 an interface that is not measured", |w| w.add_addr("usb0", "192.0.2.77"), |_| {}),
        ("E5 a path that is not home", |w| w.wifi().ssid = Some("OtherNet".into()), |_| {}),
    ]
}

/// E6: a wrong `Host`, a proxy.
fn request_rules() -> Vec<Rule> {
    fn host(t: &mut Try, value: &str) {
        t.without("Host");
        t.headers.push(format!("Host: {value}"));
    }
    vec![
        (
            "E6 a web page with an equal Origin",
            |_| {},
            |t| {
                t.headers.iter_mut().for_each(|h| *h = h.replace("192.0.2.10:8080", "evil.example"));
            },
        ),
        ("E6 no Host", |_| {}, |t| t.without("Host")),
        ("E6 an empty Host", |_| {}, |t| host(t, "")),
        ("E6 a Host without a name", |_| {}, |t| host(t, ":8080")),
        ("E6 two Hosts", |_| {}, |t| t.headers.push("Host: evil.example".into())),
        ("E6 Forwarded", |_| {}, |t| t.headers.push("Forwarded: for=203.0.113.9".into())),
        ("E6 X-Forwarded-For", |_| {}, |t| t.headers.push("X-Forwarded-For: 203.0.113.9".into())),
        ("E6 X-Real-IP", |_| {}, |t| t.headers.push("X-Real-IP: 203.0.113.9".into())),
        ("E6 Via", |_| {}, |t| t.headers.push("Via: 1.1 proxy".into())),
        ("a proxy on the host, to loopback", |_| {}, |t| (t.peer, t.local) = ("127.0.0.1", "127.0.0.1")),
        ("a proxy on the host, to the LAN address", |_| {}, |t| t.peer = CABLE),
        ("a proxy on the host, from one own address to the other", |_| {}, |t| t.peer = WIFI),
    ]
}

/// One fact is wrong in each row, all others are those of D1: no read, no stream, no change, no cookie.
#[tokio::test]
async fn each_rule_alone_refuses_a_request_without_a_key() {
    let good: Rule = ("nothing is wrong", |_| {}, |_| {});
    for (case, world, ask) in [good].into_iter().chain(host_rules()).chain(e5_routes()).chain(request_rules()) {
        let dir = tempfile::tempdir().unwrap();
        let w = World::with(world);
        let st = w.server(dir.path());
        let good = case == good.0;
        for mut t in requests() {
            ask(&mut t);
            let r = t.send(&st).await;
            assert_eq!(r.status(), if good { 200 } else { 401 }, "{case}: {:?}", t.line);
        }
        assert!(in_file(dir.path()) == if good { w.record.turned_off() } else { w.record }, "{case}: the file");
    }
}

/// E7: a change needs the `Origin` of this UI and its body type. A read needs no `Origin`, but the API gives
/// nothing to a page of another site; with a key it does as before.
#[tokio::test]
async fn a_change_needs_the_origin_of_this_ui() {
    // (case, header, its value, the answer to a read of the API)
    let rows: [(&str, &str, Option<&str>, u16); 6] = [
        ("no Origin", "Origin", None, 200),
        ("another site", "Origin", Some("Origin: http://evil.example"), 401),
        ("another port of this host", "Origin", Some("Origin: http://192.0.2.10:9090"), 401),
        ("null", "Origin", Some("Origin: null"), 401),
        ("a form", "Content-Type", Some("Content-Type: text/plain"), 200),
        ("no body type", "Content-Type", None, 200),
    ];
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    let st = w.server(dir.path());
    for (case, name, instead, read) in rows {
        let mut t = Try::post("/api/home", OFF);
        t.without(name);
        t.headers.extend(instead.map(String::from));
        assert_eq!(t.code(&st).await, 401, "{case}");
        let api = [("GET", "/api/status"), ("HEAD", "/api/status"), ("GET", "/api/live")].map(|line| (line, read));
        for (line, want) in api.into_iter().chain([(("GET", "/"), 200)]) {
            let t = Try { line, body: String::new(), ..t.clone() };
            assert_eq!(t.code(&st).await, want, "{case}: {line:?}");
            assert_eq!(t.add(&with(LAPTOP)).code(&st).await, 200, "{case}: {line:?} with a key");
        }
    }
    assert!(in_file(dir.path()) == w.record, "a refused change was saved");
}

/// The state table D1-D15: the answer to the cable address and to the Wi-Fi address. None: the interface has
/// no address.
#[tokio::test]
async fn the_d_rows_hold_for_both_own_addresses() {
    type Row = (&'static str, fn(&mut World), &'static str, Option<bool>, Option<bool>);
    const VPN: RouteReader = |_, _| Some(PeerRoute { iface: "wg0".into(), via_gateway: false });
    fn wifi_elsewhere_and_vpn(w: &mut World) {
        w.wifi_elsewhere();
        w.route = Some(VPN);
    }
    fn no_wifi_and_vpn(w: &mut World) {
        w.no_ipv4("wlo1");
        w.route = Some(VPN);
    }
    let (yes, no) = (Some(true), Some(false));
    let rows: [Row; 26] = [
        ("D1", |_| {}, DEVICE, yes, yes),
        ("D1 over an IPv6 socket", |_| {}, "::ffff:192.0.2.50", yes, yes),
        ("D2 C", |_| {}, CABLE, no, no),
        ("D2 W", |_| {}, WIFI, no, no),
        ("D2 another own address", |w| w.add_addr("wg0", "203.0.113.9"), "203.0.113.9", no, no),
        ("D3", |_| {}, "127.0.0.1", no, no),
        ("D4", |_| {}, ROUTER_IP, no, no),
        ("D5 not known", |w| w.wifi().password = WifiPassword::NotKnown, DEVICE, no, no),
        ("D5 no password", |w| w.wifi().password = WifiPassword::No, DEVICE, no, no),
        ("D6 a guest network", |w| w.wifi().ssid = Some("TestNet-guest".into()), DEVICE, no, no),
        ("D6 another router", |w| w.wifi().gateway_mac = Some(OTHER_ROUTER.into()), DEVICE, no, no),
        ("D7", |w| w.eth().gateway_mac = Some(OTHER_ROUTER.into()), DEVICE, no, no),
        ("D8", World::wifi_elsewhere, DEVICE, yes, no),
        ("D9", World::wifi_elsewhere, "198.51.100.50", no, no),
        ("D10", |w| w.no_ipv4("wlo1"), DEVICE, yes, None),
        ("D11", |w| w.no_ipv4("eth0"), DEVICE, None, yes),
        ("D12", |w| w.add_addr("usb0", "192.0.2.77"), DEVICE, no, no),
        ("D13 the cable", |w| w.eth().gateway_mac = None, DEVICE, no, no),
        ("D13 the Wi-Fi", |w| w.wifi().gateway_mac = None, DEVICE, no, no),
        ("D13 old facts", |w| w.facts.read_boot_ns = Some(BOOT_NS.get() - 15_100_000_000), DEVICE, no, no),
        ("D14 another subnet", |_| {}, "203.0.113.50", no, no),
        ("D14 VPN", |w| w.add_addr("wg0", "203.0.113.9"), "203.0.113.50", no, no),
        ("D14 IPv6", |_| {}, "2001:db8::50", no, no),
        ("D15 as D1", |w| w.route = Some(VPN), DEVICE, no, no),
        ("D15 as D8", wifi_elsewhere_and_vpn, DEVICE, no, no),
        ("D15 as D10", no_wifi_and_vpn, DEVICE, no, None),
    ];
    for (case, change, peer, to_cable, to_wifi) in rows {
        let mut w = World::with(change);
        let wifi_ip = if w.wifi().ip == WIFI_ELSEWHERE.parse().ok() { WIFI_ELSEWHERE } else { WIFI };
        let mapped = peer.starts_with("::ffff:");
        for (local, want) in [(CABLE, to_cable), (wifi_ip, to_wifi)] {
            let Some(want) = want else { continue };
            let dir = tempfile::tempdir().unwrap();
            let st = w.server(dir.path());
            for t in requests() {
                let mut t = Try { peer, ..t.to(local) };
                if mapped {
                    t.local = if local == CABLE { "::ffff:192.0.2.10" } else { "::ffff:192.0.2.11" };
                }
                assert_eq!(t.code(&st).await, if want { 200 } else { 401 }, "{case}: to {local}: {:?}", t.line);
            }
        }
    }
}

// ---------- the credential beside the choice ----------

/// Who wins when a request has a credential too. A wrong Bearer or `?token=` gets nothing. No cookie is
/// compared, so a right owner token in it has the same answer as an old one.
#[tokio::test]
async fn a_credential_beside_the_choice() {
    let get = || Try::get("/api/home");
    let cookie = |s: &str| get().add(&with(s));
    let in_url = |path| Try::get(path);
    // (case, request, the way in or None for 401, the key gets a new end date)
    let rows = [
        ("no credential", get(), Some("everyone"), false),
        ("a cookie that ended", cookie("stalesecretstalesecret2345"), Some("everyone"), false),
        ("the owner token in a cookie", cookie(TOK), Some("everyone"), false),
        ("two cookies", cookie(TOK).add(&with("other")), Some("everyone"), false),
        ("a host key from another device", cookie(DESK), Some("everyone"), false),
        ("a view key", cookie(VIEW), Some("everyone"), false),
        ("a full key", cookie(LAPTOP), Some("full"), true),
        ("the owner token as Bearer", get().add(AUTH), Some("full"), false),
        ("a wrong Bearer", get().add("Authorization: Bearer wrong"), None, false),
        ("a wrong Bearer and an old cookie", cookie("stale").add("Authorization: Bearer wrong"), None, false),
        ("another kind of Authorization", get().add("Authorization: Basic d3Jvbmc="), None, false),
        ("a wrong token in the URL", in_url("/api/home?token=wrong"), None, false),
        ("an empty token in the URL", in_url("/api/home?token="), None, false),
        ("a wrong token in the URL and an old cookie", in_url("/api/home?token=wrong").add(&with("stale")), None, false),
    ];
    for (case, t, via, renewed) in rows {
        let dir = tempfile::tempdir().unwrap();
        let st = World::new().server(dir.path());
        let before = keys_in(dir.path());
        let r = t.send(&st).await;
        assert_eq!(r.headers().contains_key("set-cookie"), renewed, "{case}: a cookie");
        let (code, body) = text(r).await;
        assert_eq!(code, if via.is_some() { 200 } else { 401 }, "{case}: {body}");
        if let Some(via) = via {
            let v = json(&body);
            assert_eq!((v["via"].as_str(), v["everyone"].as_bool()), (Some(via), Some(true)), "{case}");
            assert!(v["details"]["saved"].is_object(), "{case}: an owner reads the networks: {v}");
        }
        assert_eq!(keys_in(dir.path()) == before, !renewed, "{case}: the key file");
    }
}

/// An old cookie on many requests is no guess while everyone is let in; a wrong Bearer is one as before.
#[tokio::test]
async fn an_old_cookie_does_not_count_as_a_wrong_token() {
    let dir = tempfile::tempdir().unwrap();
    let st = World::new().server(dir.path());
    let max = limits::WRONG_TOKEN_MAX;
    for n in 0..3 * max {
        let t = Try::get("/api/status").add(&with(&format!("stale{n}")));
        assert_eq!(t.code(&st).await, 200, "request {n}");
    }
    let wrong = |n: u32| Try::get("/api/status").add(&format!("Authorization: Bearer wrong{n}")).add(&with("stale"));
    for n in 0..max {
        assert_eq!(wrong(n).code(&st).await, 401, "wrong Bearer {n}: the cookies before it count");
    }
    assert_eq!(wrong(max).code(&st).await, 429);
    assert_eq!(Try::get("/api/status").add(&with("stale")).code(&st).await, 200, "it gives no token, so it does not wait");
}

// ---------- the rights without a key ----------

/// The routes of the keys, of pairing and of the sign-in link, with a body that is good for a host request.
fn key_routes(code: &str) -> Vec<Try> {
    let approve = format!(r#"{{"code":"{code}","kind":"view"}}"#);
    let mut form = Try::post("/pair", &format!("code={code}&kind=view"));
    form.without("Content-Type");
    vec![
        Try::get("/api/pair"),
        Try::post("/api/pair/match", &format!(r#"{{"code":"{code}"}}"#)),
        Try::post("/api/pair/approve", &approve),
        Try::post("/api/pair/reject", r#"{"id":"none"}"#),
        Try::get("/api/credentials"),
        Try::post("/api/credentials/revoke", r#"{"name":"tv"}"#),
        Try::post("/api/credentials/revoke", r#"{"all":true}"#),
        Try::post("/api/host/link", ""),
        Try::get("/pair"),
        form.add("Content-Type: application/x-www-form-urlencoded"),
    ]
}

/// The routes alone, with the caller that a guard with a fault would give.
async fn past_the_guard(st: &AppState, t: &Try, caller: Caller) -> Response {
    let mut r = t.request();
    let ip = t.peer.parse().unwrap();
    r.extensions_mut().insert(Peer { ip, local: t.local.parse().ok() });
    r.extensions_mut().insert(Role::Owner);
    r.extensions_mut().insert(caller);
    routes(st).with_state(st.clone()).call(r).await.unwrap()
}

fn everyone_caller() -> Caller {
    let end = |ip: &str, port| SocketAddr::new(ip.parse().unwrap(), port);
    let ends = Ends { peer: end(DEVICE, 40000), local: end(CABLE, 8080) };
    Caller { by: Some(By::Everyone(ends)), ..Caller::default() }
}

/// Without a key: no right over keys and pairing, by the guard and by each handler alone. A host request
/// past the same guard is not refused, so the request itself is good.
#[tokio::test]
async fn no_right_over_keys_without_a_key() {
    for n in 0..key_routes("").len() {
        for by_guard in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let st = World::new().server(dir.path());
            let (code, wait) = waiting(&st).await;
            let t = key_routes(&code).remove(n);
            let case = format!("{:?} {}, by the guard {by_guard}", t.line, t.body);
            let before = keys_in(dir.path());
            let r = if by_guard { t.send(&st).await } else { past_the_guard(&st, &t, everyone_caller()).await };
            assert!(!r.headers().contains_key("set-cookie"), "{case}: a cookie");
            let (got, body) = text(r).await;
            assert_eq!((got, body.contains("it has no sign-in of its own")), (403, true), "{case}: {body}");
            assert!(keys_in(dir.path()) == before && in_file(dir.path()).everyone_for.is_some(), "{case}: a file changed");
            let claimed = ask(&st, FAR, ("GET", "/signin/pair/done"), &[&wait], "").await;
            assert_eq!(claimed.cookie, None, "{case}: it let a browser in");
            let host = Caller { host: true, by: Some(By::Bearer), ..Caller::default() };
            assert_ne!(past_the_guard(&st, &t, host).await.status(), 403, "{case}: as a host request");
        }
    }
    // The guard closes the paths, so a later route without a check of its own is closed too.
    let dir = tempfile::tempdir().unwrap();
    let st = World::new().server(dir.path());
    for path in ["/api/pair/later", "/api/credentials/later", "/api/host/later"] {
        assert_eq!(Try::get(path).code(&st).await, 403, "{path}");
        assert_eq!(Try::get(path).add(&with(LAPTOP)).code(&st).await, 404, "{path}: with a key");
    }
}

/// The rest of the column "everyone": only a host request turns something on, and each owner turns it off.
#[tokio::test]
async fn the_home_rights_without_a_key() {
    let dir = tempfile::tempdir().unwrap();
    let seen = {
        let st = World::new().server(dir.path());
        let v = json(&Try::get("/api/home").text(&st).await.1);
        (v["details"]["saved"]["seen"].as_str().unwrap().to_string(), v["details"]["offer"]["seen"].as_str().unwrap_or("none").to_string())
    };
    let rows = [
        (format!(r#"{{"everyone":true,"seen":"{}"}}"#, seen.0), 403),
        (format!(r#"{{"on":true,"seen":"{}"}}"#, seen.1), 403),
        (r#"{"decline":true}"#.to_string(), 403),
        (EVERYONE_OFF.to_string(), 200),
        (OFF.to_string(), 200),
    ];
    for (body, want) in rows {
        let dir = tempfile::tempdir().unwrap();
        let w = World::new();
        let st = w.server(dir.path());
        let (code, answer) = Try::post("/api/home", &body).text(&st).await;
        assert_eq!(code, want, "{body}: {answer}");
        let after = in_file(dir.path());
        if want == 200 {
            assert_eq!((after.enabled, after.everyone_for), (body == EVERYONE_OFF, None), "{body}");
            assert_eq!(json(&answer)["everyone"], false, "{body}: {answer}");
            assert_eq!(Try::get("/api/status").code(&st).await, 401, "{body}: the next request");
        } else {
            assert!(after == w.record, "{body}: a refused request changed the file");
        }
    }
}

/// `POST /api/router/probe` without a key: only the router of the home path, and nothing goes out for another
/// target. The slot of the probe is taken, so an accepted request ends with 429 before its first packet.
#[cfg(feature = "router-audit")]
#[tokio::test]
async fn a_probe_without_a_key_goes_only_to_the_home_router() {
    const SELF: &str = r#"{"host":"127.0.0.1"}"#;
    const LINK_LOCAL: &str = r#"{"host":"169.254.0.77"}"#;
    const ROUTER: &str = r#"{"host":" 192.0.2.1 "}"#;
    const ELSEWHERE: &str = r#"{"host":"198.51.100.1","adapter":"http","username":"u","password":"p"}"#;
    let same: fn(&mut World) = |_| {};
    let no_router: fn(&mut World) = |w| w.eth().gateway_ip = None;
    let old: fn(&mut World) = |w| w.facts.read_boot_ns = Some(BOOT_NS.get() - 15_100_000_000);
    // (case, host, body, without a key, with a key)
    let rows = [
        ("the router", same, ROUTER, 429, None),
        ("no host: the router", same, "{}", 429, None),
        ("an empty host: the router", same, r#"{"host":" "}"#, 429, None),
        ("this host", same, SELF, 403, Some(429)),
        ("another LAN address", same, r#"{"host":"192.0.2.77"}"#, 403, None),
        ("another local address", same, LINK_LOCAL, 403, Some(429)),
        ("a name", same, r#"{"host":"router.lan"}"#, 403, Some(400)),
        ("the router of the other path", World::wifi_elsewhere, ELSEWHERE, 403, None),
        ("the home router, the Wi-Fi is elsewhere", World::wifi_elsewhere, ROUTER, 429, None),
        ("the router is not known", no_router, ROUTER, 403, None),
        ("the router is not known, no host", no_router, "{}", 403, None),
        ("the facts are old", old, ROUTER, 403, None),
    ];
    for (case, change, body, keyless, full) in rows {
        let dir = tempfile::tempdir().unwrap();
        let st = World::with(change).server(dir.path());
        let t = Try::post("/api/router/probe", body);
        // Past the guard too: it refuses the last rows itself.
        if keyless == 403 {
            let (code, text) = text(past_the_guard(&st, &t, everyone_caller()).await).await;
            assert_eq!((code, text.contains("it has no sign-in of its own")), (403, true), "{case}: {text}");
            let quiet = st.last_probe.lock().unwrap().is_none() && st.router_audit.lock().await.is_none();
            assert!(quiet, "{case}: a refused probe started");
        }
        assert!(crate::api::rate_limit(&st.last_probe, Duration::from_secs(5), "probe").is_none(), "{case}");
        let code = past_the_guard(&st, &t, everyone_caller()).await.status();
        assert_eq!(code, keyless, "{case}");
        if let Some(full) = full {
            assert_eq!(t.code(&st).await, keyless, "{case}: by the server");
            assert_eq!(t.add(&with(LAPTOP)).code(&st).await, full, "{case}: with a key");
        }
    }
}

// ---------- the life of the choice ----------

/// The owner token in a plain file.
pub(crate) fn token_file(dir: &Path) -> TokenFile {
    let read = |p: &Path| match std::fs::read_to_string(p) {
        Ok(t) if t.is_empty() => TokenRead::Bad("empty".into()),
        Ok(t) => TokenRead::Good(t),
        Err(_) => TokenRead::Missing,
    };
    TokenFile { path: dir.join("token"), recheck: Duration::ZERO, read, open_if_missing: false }
}

fn flag(st: &AppState) -> bool {
    st.live.read(|s| s.home.everyone_on)
}

/// The owner tokens A, B, A: the choice of A ends in the file with B, so it does not come back. A token file
/// that is not valid now is no other token.
#[tokio::test]
async fn an_owner_token_that_comes_back_does_not_bring_the_choice_back() {
    let dir = tempfile::tempdir().unwrap();
    let put = |tok: &str| std::fs::write(dir.path().join("token"), tok).unwrap();
    put(TOK);
    let st = World::new().server_with(dir.path(), Some(token_file(dir.path())));
    // (case, token file, the write works, `note` is satisfied, the choice is on, it is in the file)
    let steps = [
        ("A", TOK, true, true, true, true),
        ("not readable: A stays in use", "", true, true, true, true),
        ("A again", TOK, true, true, true, true),
        ("B, the disk is full", "another-owner-token-0123", false, false, false, true),
        ("B", "another-owner-token-0123", true, true, false, false),
        ("A comes back", TOK, true, true, false, false),
    ];
    for (case, tok, writes, satisfied, on, in_the_file) in steps {
        put(tok);
        let blocker = dir.path().join(".web-home.toml.new");
        match (writes, blocker.exists()) {
            (true, true) => std::fs::remove_dir(&blocker).unwrap(),
            (false, false) => block_writes(dir.path()),
            _ => {}
        }
        assert_eq!(everyone::note(&st), satisfied, "{case}");
        assert_eq!((flag(&st), in_file(dir.path()).everyone_for.is_some()), (on, in_the_file), "{case}");
        assert_eq!(Try::get("/api/status").code(&st).await, if on { 200 } else { 401 }, "{case}");
        assert!(in_file(dir.path()).enabled, "{case}: home mode stays");
    }
}

/// A server that has no owner token at its start: without a file it is open, so there is no choice; with a
/// bad file the token is not known, so the choice is only off until the file is good again.
#[tokio::test]
async fn a_server_without_an_owner_token_has_no_choice() {
    for (case, open, stays) in [("open", true, false), ("locked", false, true)] {
        let dir = tempfile::tempdir().unwrap();
        let file = TokenFile { open_if_missing: open, ..token_file(dir.path()) };
        let st = World::new().server_with(dir.path(), Some(file));
        assert!(everyone::note(&st) && !flag(&st), "{case}");
        assert_eq!(in_file(dir.path()).everyone_for.is_some(), stays, "{case}");
        std::fs::write(dir.path().join("token"), TOK).unwrap();
        assert!(everyone::note(&st), "{case}");
        assert_eq!(flag(&st), stays, "{case}: the token came");
    }
}

/// The service itself looks at the choice and the token: at its start, and later without a request.
#[tokio::test]
async fn the_service_keeps_the_flag_of_the_5_s_pass() {
    async fn within_3_s(what: &str, done: impl Fn() -> bool) {
        let mut look = tokio::time::interval(Duration::from_millis(20));
        let looks = async {
            while !done() {
                look.tick().await;
            }
        };
        tokio::time::timeout(Duration::from_secs(3), looks).await.unwrap_or_else(|_| panic!("{what}"));
    }
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("token"), TOK).unwrap();
    // The choice is on, and there are no facts yet.
    let w = World::with(|w| w.facts = HomeFacts::default());
    let st = w.server_with(dir.path(), Some(token_file(dir.path())));
    let (stop, stop_rx) = watch::channel(false);
    let kept = tokio::spawn(everyone::keep(st.clone(), stop_rx));
    within_3_s("the flag at the start", || flag(&st)).await;
    assert_eq!(Try::get("/api/status").code(&st).await, 401, "no facts yet");
    st.live.update(|s| {
        let f = World::new().facts;
        s.home.set_pass(f.read_boot_ns, f.paths, f.own_addrs);
    });
    assert_eq!(Try::get("/api/status").code(&st).await, 200, "after the first pass");
    std::fs::write(dir.path().join("token"), "another-owner-token-0123").unwrap();
    within_3_s("the end with a new token", || !flag(&st) && in_file(dir.path()).everyone_for.is_none()).await;
    stop.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(1), kept).await.expect("it stops with the server").unwrap();
}

/// A command of root on the host.
async fn command(st: &AppState, path: &'static str, body: &str) -> (u16, serde_json::Value) {
    let t = if body.is_empty() { Try::get(path) } else { Try::post(path, body) };
    let (code, text) = Try { peer: CABLE, ..t }.add(AUTH).text(st).await;
    (code, serde_json::from_str(&text).unwrap_or_default())
}

/// Each change of the choice is in the file, in the answer and in the flag at once; "on" for the same home
/// and "Revoke all" end it. The journal says it, without a private value.
#[tokio::test]
async fn each_change_of_the_choice() {
    let (lines, _g) = capture();
    let dir = tempfile::tempdir().unwrap();
    let st = World::with(|w| w.record.everyone_for = None).server(dir.path());
    st.live.update(|s| {
        let bss = crate::model::ScanBss { bssid: "00:00:5e:00:53:a0".into(), security: Some("WPA2".into()), ..Default::default() };
        s.last_scan.insert("wlo1".into(), crate::model::ScanReport { iface: "wlo1".into(), bss: vec![bss], ..Default::default() });
    });
    let (_, v) = command(&st, "/api/home", "").await;
    let everyone_on = format!(r#"{{"everyone":true,"seen":"{}"}}"#, v["details"]["saved"]["seen"].as_str().unwrap());
    let on_again = format!(r#"{{"on":true,"seen":"{}"}}"#, v["details"]["offer"]["seen"].as_str().unwrap());
    let steps = [
        (r#"{"everyone":true,"seen":"another home"}"#, 409, false),
        (&everyone_on, 200, true),
        (EVERYONE_OFF, 200, false),
        (&everyone_on, 200, true),
        (&on_again, 200, false),
        (&everyone_on, 200, true),
        (r#"{"all":true}"#, 200, false),
        (&everyone_on, 200, true),
        (OFF, 200, false),
        (&everyone_on, 409, false),
    ];
    for (n, (body, want, on)) in steps.into_iter().enumerate() {
        let path = if body.contains("all") { "/api/credentials/revoke" } else { "/api/home" };
        let (code, v) = command(&st, path, body).await;
        assert_eq!(code, want, "step {n}: {body}: {v}");
        assert_eq!((flag(&st), in_file(dir.path()).everyone_for.is_some()), (on, on), "step {n}: {body}");
        assert_eq!(v["everyone"].as_bool(), (path == "/api/home" && code == 200).then_some(on), "step {n}: the answer: {v}");
        assert_eq!(Try::get("/api/status").code(&st).await, if on { 200 } else { 401 }, "step {n}: {body}");
    }
    let all = lines.lines();
    for said in ["everyone on the home network is on", "everyone on the home network is off", "access revoked"] {
        assert!(all.iter().any(|(_, t)| t.contains(said)), "no line says: {said}");
    }
    for (level, t) in all {
        for private in ["TestNet", "00:00:5e", "192.0.2.", TOK, &owner_fingerprint(TOK)] {
            assert!(!t.contains(private), "a {level} line has {private}: {t}");
        }
    }
}

/// "Revoke all" ends the keys, but the record of the home cannot be written: the answer and the journal say
/// both.
#[tokio::test]
async fn a_revoke_that_cannot_end_the_choice_says_it() {
    for (body, fails, stays) in [(r#"{"all":true}"#, true, true), (r#"{"all":true}"#, false, false), (r#"{"name":"tv"}"#, true, false)] {
        let case = format!("{body}, the write fails {fails}");
        let (lines, _g) = capture();
        let dir = tempfile::tempdir().unwrap();
        let st = World::new().server(dir.path());
        if fails {
            block_writes(dir.path());
        }
        let (code, v) = command(&st, "/api/credentials/revoke", body).await;
        assert_eq!((code, v["everyone_stays"].as_bool()), (200, Some(stays)), "{case}: {v}");
        assert!(v["revoked"].as_u64() > Some(0) && keys_in(dir.path()).entries.iter().all(|k| k.name != "tv"), "{case}: {v}");
        let shown = lines.visible();
        assert!(shown.iter().any(|t| t.contains("access revoked")), "{case}: {shown:?}");
        assert_eq!(shown.iter().any(|t| t.contains("could not be turned off")), stays, "{case}: {shown:?}");
    }
}

// ---------- live streams ----------

/// Whether the server ends the stream within `limit`.
async fn ends_in(body: axum::body::Body, limit: Duration) -> bool {
    tokio::time::timeout(limit, axum::body::to_bytes(body, 1 << 20)).await.is_ok()
}

/// An open stream without a key ends within 1 s after a rule stops to hold, and not before.
#[tokio::test]
async fn an_open_stream_without_a_key_ends_with_the_rules() {
    static ROUTE_LOST: AtomicBool = AtomicBool::new(false);
    const ROUTE: RouteReader = |p, l| by_local(p, l).filter(|_| !ROUTE_LOST.load(Ordering::SeqCst));
    type Change = fn(&AppState, &Path);
    let rows: [(&str, Change); 8] = [
        ("nothing", |_, _| {}),
        ("the choice", |st, _| st.home.end_everyone().unwrap()),
        ("home mode", |st, _| st.home.turn_off().unwrap()),
        ("the route", |_, _| ROUTE_LOST.store(true, Ordering::SeqCst)),
        ("the password", |st, _| st.live.update(|s| s.home.paths[1].password = WifiPassword::NotKnown)),
        ("the router", |st, _| st.live.update(|s| s.home.paths[0].gateway_mac = Some(OTHER_ROUTER.into()))),
        ("the facts are old", |st, _| st.live.update(|s| s.home.read_boot_ns = Some(BOOT_NS.get() - 15_100_000_000))),
        ("the token of the choice", |_, dir| {
            let other = HomeRecord { everyone_for: Some("fedcba9876543210".into()), ..in_file(dir) };
            home::write(&home::path(dir), &other).unwrap();
        }),
    ];
    let one = |(case, change): (&'static str, Change)| async move {
        let dir = tempfile::tempdir().unwrap();
        // Only the row of the route uses the static answer.
        let route = if case == "the route" { ROUTE } else { by_local };
        let st = World::with(|w| w.route = Some(route)).server(dir.path());
        let r = Try::get("/api/live").send(&st).await;
        assert_eq!(r.status(), 200, "{case}");
        let mut body = r.into_body().into_data_stream();
        let quiet = tokio::time::timeout(Duration::from_millis(900), body.next()).await;
        assert!(quiet.is_err(), "{case}: it ended before the change");
        change(&st, dir.path());
        let ended = ends_in(axum::body::Body::from_stream(body), Duration::from_secs(1)).await;
        assert_eq!(ended, case != "nothing", "{case}: the end within 1 s");
    };
    join_all(rows.map(one)).await;
}

/// The choice ends between the guard and the handler: the stream has nothing to say.
#[tokio::test]
async fn a_stream_that_starts_after_the_end_of_the_choice_ends_at_once() {
    let dir = tempfile::tempdir().unwrap();
    for on in [true, false] {
        let w = World::with(|w| w.record = if on { w.record.clone() } else { w.record.without_everyone() });
        let r = past_the_guard(&w.server(dir.path()), &Try::get("/api/live"), everyone_caller()).await;
        assert_eq!(ends_in(r.into_body(), Duration::from_millis(200)).await, !on, "the choice is on: {on}");
    }
}

/// Streams without a key do not take the last places of the owner.
#[tokio::test]
async fn streams_without_a_key_leave_places_for_the_owner() {
    let dir = tempfile::tempdir().unwrap();
    let st = World::new().server(dir.path());
    let mut open = Vec::new();
    for _ in 0..MAX_SSE - limits::LIVE_OWNER_SLOTS {
        open.push(Try::get("/api/live").send(&st).await);
    }
    assert!(open.iter().all(|r| r.status() == 200));
    assert_eq!(Try::get("/api/live").code(&st).await, 503);
    assert_eq!(Try::get("/api/live").add(&with(LAPTOP)).code(&st).await, 200, "the owner");
}

// ---------- a slow kernel ----------

/// Many requests while the kernel gives no answer: each one gets no access after a bounded wait, few threads
/// ask, and the other requests and the writers of the live state and of the record do not wait.
#[tokio::test]
async fn a_slow_route_answer_holds_nothing_else() {
    /// One permit for each question that the kernel got.
    static ASKED: Semaphore = Semaphore::const_new(0);
    /// The kernel answers when this is set.
    static ANSWERS: OnceLock<()> = OnceLock::new();
    const SLOW: RouteReader = |p, l| {
        ASKED.add_permits(1);
        ANSWERS.wait();
        by_local(p, l)
    };
    /// Also after a failed assert: the runtime waits for its blocking threads.
    struct Answer;
    impl Drop for Answer {
        fn drop(&mut self) {
            let _ = ANSWERS.set(());
        }
    }
    let answer = Answer;
    let places = u32::try_from(limits::ROUTE_LOOKUPS).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let st = World::with(|w| w.route = Some(SLOW)).server(dir.path());
    let asked = Try::get("/api/status");
    let refused = AtomicUsize::new(0);
    let slow = join_all((0..40).map(|_| async {
        assert_eq!(asked.code(&st).await, 401);
        refused.fetch_add(1, Ordering::SeqCst);
    }));
    let other = async {
        let _all = ASKED.acquire_many(places).await.unwrap();
        st.live.update(|s| s.started = Some(chrono::Utc::now()));
        assert_eq!(Try::get("/api/status").add(&with(LAPTOP)).code(&st).await, 200);
        st.home.change(|_, _| Ok(None)).unwrap();
        assert_eq!(refused.load(Ordering::SeqCst), 0, "another request waited for the kernel");
    };
    let both = async { tokio::join!(slow, other) };
    tokio::time::timeout(Duration::from_secs(10), both).await.expect("a request waits without an end");
    drop(answer);
    let free = st.route_lookups.acquire_many(places).await.unwrap();
    assert_eq!(ASKED.available_permits(), limits::ROUTE_LOOKUPS, "a question for a request that has ended");
    drop(free);
    assert_eq!(asked.code(&st).await, 200, "the kernel answers again");
}
