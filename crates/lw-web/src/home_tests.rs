//! Home mode in the service (task 0571, docs/design/home-mode.md §3, §6). The state table is in
//! `caller`; the rules of a network are tested in `lw_core::home_network`. Documentation values only.

use super::pairing_routes::log_tests::capture;
use super::test_keys::*;
use super::test_util::{AUTH, TOK, json};
use super::*;
use crate::guests::owner_fingerprint;
use crate::model::{HomePath, HomeRecord, IfaceRole, OwnAddr, ScanBss, ScanReport, WifiPassword};
use lw_config::home;
use std::path::Path;

const DESK: &str = "hostsecrethostsecrethost23";
const LAPTOP: &str = "fullsecretfullsecretfull23";
const VIEW: &str = "viewsecretviewsecretview23";
const ROUTER: &str = "00:00:5e:00:53:01";
const OTHER_ROUTER: &str = "00:00:5e:00:53:02";
const AP: &str = "00:00:5e:00:53:a0";
const LOOPBACK: &str = "127.0.0.1";
/// The values that only an owner reads.
const PRIVATE: [&str; 4] = ["TestNet", "OtherNet", "00:00:5e", "192.0.2.1\""];
const STATES: [&str; 5] = ["off", "home", "router_changed", "away", "unknown"];

/// The host has one Wi-Fi path with the address [`AT_HOST`].
fn wifi(mac: Option<&str>, ssid: &str, security: Option<&str>) -> Live {
    let live = Live::new();
    let router = Some("192.0.2.1".parse().unwrap());
    let path = HomePath {
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        ip: Some(AT_HOST.parse().unwrap()),
        prefix: Some(24),
        gateway_ip: router,
        route_gateway_ip: router,
        gateway_mac: mac.map(Into::into),
        gateway_permanent: false,
        ssid: Some(ssid.into()),
        bssid: Some(AP.into()),
        password: WifiPassword::NotKnown,
    };
    let own = |iface: &str, ip: &str, prefix| OwnAddr { iface: iface.into(), ip: ip.parse().unwrap(), prefix: Some(prefix) };
    let bss = vec![ScanBss { bssid: AP.into(), security: security.map(Into::into), ..Default::default() }];
    live.update(|s| {
        s.home.set_pass(Some(BOOT_NS.get()), vec![path], Some(vec![own("lo", LOOPBACK, 8), own("wlo1", AT_HOST, 24)]));
        s.last_scan.insert("wlo1".into(), ScanReport { iface: "wlo1".into(), bss, ..Default::default() });
    });
    set_synced(&live, Some(true));
    live
}

/// The network that gives `state` to the home of [`record`].
fn network(state: &str) -> Live {
    let (mac, ssid) = match state {
        "router_changed" => (Some(OTHER_ROUTER), "TestNet"),
        "away" => (Some(OTHER_ROUTER), "OtherNet"),
        "unknown" => (None, "TestNet"),
        _ => (Some(ROUTER), "TestNet"),
    };
    wifi(mac, ssid, Some("WPA2"))
}

/// The home of the tests. "Everyone" is on, so each row shows whether it stays.
fn record() -> HomeRecord {
    let on = HomeRecord::default().turned_on(ROUTER.into(), vec!["TestNet".into()], "2026-12-01".into());
    HomeRecord { everyone_for: Some(owner_fingerprint(TOK)), ..on }
}

fn in_file(dir: &Path) -> Option<HomeRecord> {
    match home::read(&home::path(dir)) {
        home::HomeRead::Good(r) => Some(r),
        home::HomeRead::Missing => None,
        home::HomeRead::Bad(why) | home::HomeRead::NoAccess(why) => panic!("not a good home file: {why}"),
    }
}

fn write_record(dir: &Path, r: &HomeRecord) {
    home::write(&home::path(dir), r).unwrap();
}

/// A server in `state` with a key of each kind.
fn server(dir: &Path, state: &str) -> AppState {
    write_list(dir, &list(vec![key("desk", KeyKind::Host, DESK), key("laptop", KeyKind::Full, LAPTOP), key("tv", KeyKind::View, VIEW)]));
    if state != "off" {
        write_record(dir, &record());
    }
    state_in(dir, network(state))
}

/// A command of root on the host.
async fn command(st: &AppState, method: &str, body: &str) -> Got {
    let at = Place { peer: LOOPBACK, local: LOOPBACK, host: "127.0.0.1:8080" };
    ask_at(st, at, (method, "/api/home"), &[AUTH, NO_ORIGIN], body).await
}

/// The body of "everyone on" for the saved home.
async fn everyone_body(st: &AppState) -> String {
    let v = json(&command(st, "GET", "").await.body);
    format!(r#"{{"everyone":true,"seen":"{}"}}"#, v["details"]["saved"]["seen"].as_str().unwrap_or("none"))
}

/// The body of "on" for the offer of now.
async fn on_body(st: &AppState) -> String {
    let v = json(&command(st, "GET", "").await.body);
    format!(r#"{{"on":true,"seen":"{}"}}"#, v["details"]["offer"]["seen"].as_str().unwrap_or("none"))
}

#[derive(Clone, Copy, PartialEq)]
enum Who {
    Host,
    Full,
    /// It controls, but an approval needs a key.
    OldCookie,
    View,
    Nobody,
}

/// One caller of state table 5 in one state of the home network.
struct Asker {
    case: String,
    at: Place<'static>,
    credential: String,
    query: String,
    who: Who,
    /// The connection came in on the path of the home network, from its subnet.
    by_path: bool,
    state: &'static str,
    open_view: bool,
    /// The files of the server before the request.
    files: std::rc::Rc<tempfile::TempDir>,
}

impl Asker {
    fn host(&self) -> bool {
        self.who == Who::Host
    }

    fn owner(&self) -> bool {
        !matches!(self.who, Who::View | Who::Nobody)
    }

    /// A new server with the same files.
    fn server(&self) -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        for f in std::fs::read_dir(self.files.path()).unwrap().map(Result::unwrap) {
            std::fs::copy(f.path(), dir.path().join(f.file_name())).unwrap();
        }
        let st = AppState { open_view: self.open_view, ..state_in(dir.path(), network(self.state)) };
        (dir, st)
    }

    async fn ask(&self, st: &AppState, method: &str, path: &str, body: &str) -> Got {
        ask_at(st, self.at, (method, &format!("{path}{}", self.query)), &[&self.credential], body).await
    }
}

/// Each caller in each state, with and without `view = "open"`.
fn askers() -> Vec<Asker> {
    let none = || "X-None: 1".to_string();
    // (case, address, credential, the token in the URL, who, by the path)
    let callers = || {
        [
            ("a command on the host", LOOPBACK, AUTH.to_string(), false, Who::Host, false),
            ("a command to the own address", AT_HOST, AUTH.to_string(), false, Who::Host, false),
            ("a host key", LOOPBACK, with(DESK), false, Who::Host, false),
            ("Bearer from the LAN", FAR, AUTH.to_string(), false, Who::Full, true),
            ("a full key", FAR, with(LAPTOP), false, Who::Full, true),
            ("a full key, IPv4-mapped", "::ffff:192.0.2.77", with(LAPTOP), false, Who::Full, true),
            ("a full key on the host, or through a proxy there", AT_HOST, with(LAPTOP), false, Who::Full, false),
            ("a full key through a VPN", "198.51.100.7", with(LAPTOP), false, Who::Full, false),
            ("the token in the URL, on the host", LOOPBACK, none(), true, Who::Full, false),
            ("an old cookie", FAR, with(TOK), false, Who::OldCookie, true),
            ("a view key", FAR, with(VIEW), false, Who::View, true),
            ("a host key from the LAN", FAR, with(DESK), false, Who::Nobody, true),
            ("nobody at home", FAR, none(), false, Who::Nobody, true),
            ("nobody on the host", LOOPBACK, none(), false, Who::Nobody, false),
        ]
    };
    let mut all = Vec::new();
    for state in STATES {
        let files = std::rc::Rc::new(tempfile::tempdir().unwrap());
        server(files.path(), state);
        for open_view in [false, true] {
            all.extend(callers().map(|(name, peer, credential, in_url, who, by_path)| Asker {
                case: format!("{name}, {state}, open view {open_view}"),
                at: Place { peer, local: if peer == LOOPBACK { LOOPBACK } else { AT_HOST }, host: HOST },
                query: if in_url { format!("?token={TOK}") } else { String::new() },
                files: files.clone(),
                credential,
                who,
                by_path,
                state,
                open_view,
            }));
        }
    }
    all
}

/// State table 5 of `caller`, "read the state": an owner reads the networks, a view key the state only, and
/// nobody learns that this is a home.
#[tokio::test]
async fn who_reads_the_state_of_home_mode() {
    for a in askers() {
        let (case, (_dir, st)) = (&a.case, a.server());
        let got = a.ask(&st, "GET", "/api/home", "").await;
        assert_eq!(got.code, if a.who == Who::Nobody { 401 } else { 200 }, "{case}: {}", got.body);
        assert_eq!(PRIVATE.iter().any(|p| got.body.contains(p)), a.owner(), "{case}: {}", got.body);
        if a.who == Who::Nobody {
            assert!(STATES.iter().all(|s| !got.body.contains(&format!("\"{s}\""))), "{case}: {}", got.body);
            continue;
        }
        let here = if a.state == "off" || a.by_path || a.host() { a.state } else { "away" };
        let via = match a.who {
            Who::Host => "host",
            Who::View => "view",
            _ => "full",
        };
        let v = json(&got.body);
        assert_eq!((v["state"].as_str(), v["via"].as_str()), (Some(here), Some(via)), "{case}");
    }
}

/// State table 5 of `caller`: "on, a new router, decline", "off", and "everyone" on and off. A refused
/// request changes no file, and only "everyone on" turns the choice on.
#[tokio::test]
async fn who_changes_home_mode() {
    const DECLINE: &str = r#"{"decline":true}"#;
    const EVERYONE_OFF: &str = r#"{"everyone":false}"#;
    for a in askers() {
        let (case, state) = (&a.case, a.state);
        let on = on_body(&a.server().1).await;
        let everyone_on = everyone_body(&a.server().1).await;
        let refused = if a.who == Who::Nobody { 401 } else { 403 };
        let of_host = |nothing_to_do: bool| match (a.host(), nothing_to_do) {
            (false, _) => refused,
            (true, true) => 409,
            (true, false) => 200,
        };
        let rows = [
            (on.as_str(), of_host(state == "unknown")),
            (DECLINE, of_host(matches!(state, "home" | "unknown"))),
            (r#"{"on":false}"#, if a.owner() { 200 } else { refused }),
            (EVERYONE_OFF, if a.owner() { 200 } else { refused }),
            (everyone_on.as_str(), of_host(state == "off")),
        ];
        for (body, want) in rows {
            let (dir, st) = a.server();
            if body == everyone_on && state != "off" {
                write_record(dir.path(), &record().without_everyone());
            }
            let before = in_file(dir.path());
            let got = a.ask(&st, "POST", "/api/home", body).await;
            assert_eq!(got.code, want, "{case}: {body}: {}", got.body);
            let after = in_file(dir.path());
            if want != 200 {
                assert!(after == before, "{case}: {body}: a refused request changed the file");
                continue;
            }
            let everyone = after.as_ref().and_then(|r| r.everyone_for.clone());
            let want = match body {
                DECLINE => before.and_then(|r| r.everyone_for),
                _ => (body == everyone_on).then(|| owner_fingerprint(TOK)),
            };
            assert_eq!(everyone, want, "{case}: {body}: everyone");
            let enabled = after.is_some_and(|r| r.enabled);
            assert_eq!(enabled, if body.contains("\"on\"") { body == on } else { state != "off" }, "{case}: {body}");
        }
    }
}

/// State table 5 of `caller`, "approve view access" (home-mode.md §10, decision 1): while home mode is on, a
/// device that is not at home approves nothing. The page says it before the choice.
#[tokio::test]
async fn who_approves_view_access() {
    for a in askers() {
        let case = &a.case;
        let away = !a.host() && a.state != "off" && !(a.state == "home" && a.by_path);
        let want = match a.who {
            Who::Nobody => 401,
            Who::View | Who::OldCookie => 403,
            _ if away => 403,
            _ => 200,
        };
        for (path, body) in [("/pair", "code={code}&kind=view"), ("/api/pair/approve", r#"{"code":"{code}","kind":"view"}"#)] {
            let (dir, st) = a.server();
            let (code, wait) = waiting(&st).await;
            let got = a.ask(&st, "POST", path, &body.replace("{code}", &code)).await;
            assert_eq!(got.code, want, "{case}: {path}: {}", got.body);
            let not_home = a.owner() && a.who != Who::OldCookie && away;
            assert_eq!(got.body.contains("sudo linkwatch web open"), not_home, "{case}: {path}: {}", got.body);
            if path == "/api/pair/approve" && a.owner() && want == 403 {
                let why = if not_home { "not_home" } else { "old_sign_in" };
                assert_eq!(json(&got.body)["code"], why, "{case}: {}", got.body);
            }
            let claimed = ask(&st, FAR, ("GET", "/signin/pair/done"), &[&wait], "").await;
            assert_eq!(claimed.cookie.is_some(), want == 200, "{case}: {path}");
            assert_eq!(keys_in(dir.path()).entries.len(), 3 + usize::from(want == 200), "{case}: {path}");
        }
        if a.owner() && a.who != Who::OldCookie && a.query.is_empty() {
            let (_dir, st) = a.server();
            let (code, _) = waiting(&st).await;
            let page = a.ask(&st, "GET", &format!("/pair?code={code}"), "").await;
            assert_eq!(page.body.contains("<form"), !away, "{case}: the page: {}", page.body);
            assert_eq!(page.body.contains("--view"), away, "{case}: the command gives view access only");
        }
    }
}

/// "Wi-Fi without a password" and "not known" have a reason, also for `on`, and nothing is saved.
#[tokio::test]
async fn a_wifi_that_cannot_be_a_home_has_a_reason() {
    const NO: &str = "this Wi-Fi has no password";
    const IN_1_MIN: &str = "the next scan comes in about 1 min";
    // (case, security, scan_s, the last scan is this old, the service runs this long, code, text, next scan)
    let rows = [
        ("Open", Some("Open"), 1800, Some(0), 600, "no_password", NO, None),
        ("OWE", Some("OWE"), 1800, Some(0), 600, "no_password", NO, None),
        ("WEP", Some("WEP"), 1800, Some(0), 600, "no_password", NO, None),
        ("no security in the scan", None, 1800, Some(600), 700, "security_unknown", "in about 20 min", Some(1200)),
        ("the next scan is late", None, 1800, Some(1900), 2000, "security_unknown", IN_1_MIN, Some(0)),
        ("before the first scan", None, 1800, None, 10, "security_unknown", IN_1_MIN, Some(20)),
        ("the first scan failed", None, 1800, None, 600, "security_unknown", "in about 30 min", Some(1800)),
        ("no scan at all", None, 0, None, 600, "security_unknown", "scan_s = 0", None),
    ];
    for (case, security, scan_s, scan_age, up, code, text, next) in rows {
        let dir = tempfile::tempdir().unwrap();
        let live = wifi(Some(ROUTER), "TestNet", security);
        let ago = |s: i64| chrono::Utc::now() - chrono::TimeDelta::seconds(s);
        live.update(|s| {
            s.started = Some(ago(up));
            match scan_age {
                Some(age) => {
                    let scan = s.last_scan["wlo1"].clone();
                    s.scan_log.entry("wlo1".into()).or_default().push(ago(age), scan);
                }
                None => s.last_scan.clear(),
            }
        });
        let opts = WebRouterOpts { home: Some(HomeStore { scan_s, ..home_store(dir.path()) }), ..Default::default() };
        let (_stop, stop) = watch::channel(false);
        let st = AppState::new(live, dir.path().into(), None, Some(TOK.into()), None, opts, stop);
        let v = json(&command(&st, "GET", "").await.body);
        let network = &v["details"]["networks"][0];
        assert_eq!((v["details"]["offer"].is_null(), network["blocker"].as_str()), (true, Some(code)), "{case}: {v}");
        assert!(network["reason"].as_str().unwrap().contains(text), "{case}: {v}");
        // The clock moves between the setup and the answer.
        let got = network["next_scan_s"].as_u64();
        assert!(got.is_some() == next.is_some() && got.zip(next).is_none_or(|(a, b)| a.abs_diff(b) <= 5), "{case}: {v}");
        let got = command(&st, "POST", r#"{"on":true,"seen":"any"}"#).await;
        assert!(got.code == 409 && got.body.contains(text), "{case}: {} {}", got.code, got.body);
        assert!(in_file(dir.path()).is_none(), "{case}: it was saved");
    }
}

/// A permanent neighbour entry of the router is named, with what to do.
#[tokio::test]
async fn a_permanent_neighbour_entry_has_a_reason() {
    let dir = tempfile::tempdir().unwrap();
    let live = network("off");
    live.update(|s| s.home.paths.iter_mut().for_each(|p| (p.gateway_mac, p.gateway_permanent) = (None, true)));
    let st = state_in(dir.path(), live);
    let v = json(&command(&st, "GET", "").await.body);
    let network = &v["details"]["networks"][0];
    assert_eq!((v["details"]["offer"].is_null(), network["blocker"].as_str()), (true, Some("permanent_router")), "{v}");
    let reason = network["reason"].as_str().unwrap();
    for part in ["permanent neighbour entry (ip neigh)", "the same on each network", "delete this entry"] {
        assert!(reason.contains(part), "no \"{part}\": {reason}");
    }
    let got = command(&st, "POST", r#"{"on":true,"seen":"any"}"#).await;
    assert!(got.code == 409 && got.body.contains("permanent neighbour entry"), "{} {}", got.code, got.body);
}

/// Task 0648: the constant that macOS gives in place of the router MAC names no router: no offer, a
/// clear text, and nothing is saved.
#[tokio::test]
async fn a_placeholder_router_mac_cannot_be_the_home() {
    let dir = tempfile::tempdir().unwrap();
    let st = state_in(dir.path(), wifi(Some("02:00:00:00:00:00"), "TestNet", Some("WPA2")));
    let v = json(&command(&st, "GET", "").await.body);
    let network = &v["details"]["networks"][0];
    assert_eq!((v["details"]["offer"].is_null(), network["blocker"].as_str()), (true, Some("router_unknown")), "{v}");
    let got = command(&st, "POST", r#"{"on":true,"seen":"any"}"#).await;
    assert!(got.code == 409 && got.body.contains("the MAC address of the router is not known now"), "{} {}", got.code, got.body);
    assert!(in_file(dir.path()).is_none(), "it was saved");
}

/// Another network between the look and the "yes": 409, and nothing is saved. A record that cannot be
/// written: an error, and the old state stays.
#[tokio::test]
async fn only_what_the_person_saw_is_saved() {
    for state in ["off", "home"] {
        let dir = tempfile::tempdir().unwrap();
        let st = server(dir.path(), state);
        let before = in_file(dir.path());
        let looks = on_body(&st).await;
        for other in [wifi(Some(OTHER_ROUTER), "TestNet", Some("WPA2")), wifi(Some(ROUTER), "OtherNet", Some("WPA2")), network("unknown")] {
            let st = AppState { live: other, ..st.clone() };
            let got = command(&st, "POST", &looks).await;
            assert_eq!(got.code, 409, "{state}: {}", got.body);
            assert!(in_file(dir.path()) == before, "{state}: the file changed");
        }

        let blocker = dir.path().join(".web-home.toml.new");
        std::fs::create_dir(&blocker).unwrap();
        for body in [looks.as_str(), r#"{"on":false}"#, r#"{"decline":true}"#] {
            let writes = !(state == "off" && body.contains("false")) && !(state == "home" && body.contains("decline"));
            let got = command(&st, "POST", body).await;
            assert_eq!(got.code >= 500, writes, "{state}: {body}: {} {}", got.code, got.body);
            assert_eq!(json(&command(&st, "GET", "").await.body)["state"], state, "{state}: {body}");
            assert!(in_file(dir.path()) == before, "{state}: {body}");
        }
        std::fs::remove_dir(&blocker).unwrap();
        assert_eq!(command(&st, "POST", &looks).await.code, 200);
        let saved = in_file(dir.path()).unwrap();
        assert!(saved.enabled && saved.gateway_mac.as_deref() == Some(ROUTER) && saved.ssids == ["TestNet"]);
    }
}

/// The same router and Wi-Fi name, but another kind of change: a person who saw "make this your home" did
/// not confirm "keep this home", and the other way round.
#[tokio::test]
async fn a_look_counts_for_its_kind_of_change_only() {
    for (before, after) in [(None, Some(record())), (Some(record()), None)] {
        let dir = tempfile::tempdir().unwrap();
        let st = state_in(dir.path(), network("home"));
        let put = |r: &Option<HomeRecord>| match r {
            Some(r) => write_record(dir.path(), r),
            None => write_record(dir.path(), &HomeRecord::default()),
        };
        put(&before);
        let v = json(&command(&st, "GET", "").await.body);
        let looks = on_body(&st).await;
        put(&after);
        let now = json(&command(&st, "GET", "").await.body);
        let network = |v: &serde_json::Value| (v["details"]["offer"]["router_mac"].clone(), v["details"]["offer"]["ssids"].clone());
        assert_eq!(network(&v), network(&now), "only the kind of the change differs");
        assert_ne!(v["details"]["offer"]["change"], now["details"]["offer"]["change"]);
        let got = command(&st, "POST", &looks).await;
        assert_eq!(got.code, 409, "{}", got.body);
        assert!(in_file(dir.path()) == Some(after.unwrap_or_default()), "the file changed");
    }
}

/// "No" is for this network only, and the offer says it.
#[tokio::test]
async fn a_declined_network_is_marked_and_another_one_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let st = server(dir.path(), "off");
    let declined = |got: Got| json(&got.body)["details"]["offer"]["declined"].as_bool();
    assert_eq!(declined(command(&st, "GET", "").await), Some(false));
    assert_eq!(declined(command(&st, "POST", r#"{"decline":true}"#).await), Some(true));
    let text = std::fs::read_to_string(home::path(dir.path())).unwrap();
    assert!(PRIVATE.iter().all(|p| !text.contains(p)), "{text}");
    command(&st, "POST", r#"{"decline":true}"#).await;
    assert_eq!(in_file(dir.path()).unwrap().declined.len(), 1, "the same network twice");
    for other in [wifi(Some(OTHER_ROUTER), "TestNet", Some("WPA2")), wifi(Some(ROUTER), "OtherNet", Some("WPA2"))] {
        let st = AppState { live: other, ..st.clone() };
        assert_eq!(declined(command(&st, "GET", "").await), Some(false));
    }
}

/// A body that is not one of the five forms changes nothing.
#[tokio::test]
async fn a_body_of_another_form_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let st = server(dir.path(), "home");
    let bodies = [
        "{}",
        r#"{"on":true}"#,
        r#"{"seen":"x"}"#,
        r#"{"on":false,"seen":"x"}"#,
        r#"{"on":false,"decline":true}"#,
        r#"{"decline":false}"#,
        r#"{"everyone":true}"#,
        r#"{"everyone":false,"seen":"x"}"#,
        r#"{"everyone":false,"decline":true}"#,
        r#"{"on":false,"everyone":true}"#,
        r#"{"on":true,"seen":"x","everyone":true}"#,
    ];
    for body in bodies {
        let got = command(&st, "POST", body).await;
        assert_eq!(got.code, 400, "{body}: {}", got.body);
        assert!(in_file(dir.path()) == Some(record()), "{body}");
    }
}

/// A server without an owner token has no home mode, whatever the file says.
#[tokio::test]
async fn an_open_and_a_locked_server_have_no_home_mode() {
    let locked = || TokenFile { path: "none".into(), recheck: Duration::ZERO, read: |_| TokenRead::Missing, open_if_missing: false };
    for (case, token_file, open_view, get, post) in [
        ("open", None, false, 403, 403),
        ("locked", Some(locked()), false, 401, 401),
        ("locked, open view", Some(locked()), true, 401, 401),
    ] {
        let dir = tempfile::tempdir().unwrap();
        write_record(dir.path(), &record());
        let opts = WebRouterOpts { home: Some(home_store(dir.path())), token_file, open_view, ..Default::default() };
        let (_stop, stop) = watch::channel(false);
        let st = AppState::new(network("home"), dir.path().into(), None, None, None, opts, stop);
        for (method, body, want) in [("GET", "", get), ("POST", r#"{"on":false}"#, post)] {
            let got = ask(&st, AT_HOST, (method, "/api/home"), &[AUTH], body).await;
            assert_eq!(got.code, want, "{case}: {method}: {}", got.body);
            assert!(PRIVATE.iter().all(|p| !got.body.contains(p)), "{case}: {}", got.body);
        }
        assert!(in_file(dir.path()) == Some(record()), "{case}");
    }
}

/// The facts count for 15 s of the boot clock; after it a phone is no longer at home.
#[tokio::test]
async fn old_facts_are_not_home() {
    let dir = tempfile::tempdir().unwrap();
    let st = server(dir.path(), "home");
    let read = BOOT_NS.get();
    for (now, want) in [(read + 15_000_000_000, "home"), (read + 15_100_000_000, "unknown"), (read - 1, "unknown")] {
        BOOT_NS.set(now);
        for (peer, credential) in [(FAR, with(LAPTOP)), (AT_HOST, with(DESK))] {
            let got = ask(&st, peer, ("GET", "/api/home"), &[&credential], "").await;
            assert_eq!(json(&got.body)["state"], want, "{peer} at {now}");
        }
    }
    BOOT_NS.set(read);
}

/// State table 5, "the first request of a day": the cookie of each kind of key in each state, and one
/// file write for two requests. A key that ended gets nothing.
#[tokio::test]
async fn the_first_request_of_a_day_at_home_renews_the_key() {
    let day = |days: i64| (chrono::Utc::now() + chrono::TimeDelta::days(days)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let kinds = [("host", KeyKind::Host, LOOPBACK, DESK), ("full", KeyKind::Full, FAR, LAPTOP), ("view", KeyKind::View, FAR, VIEW)];
    for state in STATES {
        for (name, kind, peer, secret) in kinds {
            for (life, synced) in [("2 days left", true), ("2 days left", false), ("ended", true)] {
                let case = format!("{name}, {state}, {life}, clock synced {synced}");
                let dir = tempfile::tempdir().unwrap();
                let st = server(dir.path(), state);
                set_synced(&st.live, Some(synced));
                let (created, expires) = if life == "ended" { (day(-91), day(-1)) } else { (day(-88), day(2)) };
                write_list(dir.path(), &list(vec![GuestEntry { created, expires: expires.clone(), ..key(name, kind, secret) }]));
                let line = ("GET", "/api/status");
                let first = ask(&st, peer, line, &[&with(secret)], "").await;
                assert_eq!(first.code, if life == "ended" { 401 } else { 200 }, "{case}");
                let renews = state == "home" && synced && life != "ended";
                assert_eq!(first.cookie.as_deref(), renews.then_some(secret), "{case}: the cookie");
                assert_eq!(first.cache == "no-store", renews, "{case}: {}", first.cache);
                let after = &keys_in(dir.path()).entries[0];
                assert_eq!(after.expires[..10], if renews { day(90) } else { expires }[..10], "{case}: the end date");
                let again = ask(&st, peer, line, &[&with(secret)], "").await;
                assert_eq!(again.cookie, None, "{case}: a second request");
            }
        }
    }
}

/// A new cookie does not take the place of another one: a refused POST keeps its status, and the pages that
/// set a cookie of their own keep it. No cache may keep an answer with the secret, also one that has
/// another `Cache-Control` without it (a page, a module).
#[tokio::test]
async fn a_renewed_cookie_goes_with_any_answer() {
    let old = |name: &str, kind, secret: &str| GuestEntry { expires: "2199-01-01T00:00:00Z".into(), ..key(name, kind, secret) };
    let mut tv = old("tv", KeyKind::View, VIEW);
    tv.expires = (chrono::Utc::now() + chrono::TimeDelta::days(1)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let rows = [
        (("POST", "/api/control/session"), "{}", 403),
        (("GET", "/api/credentials"), "", 403),
        (("GET", "/signin"), "", 200),
        (("GET", "/"), "", 200),
        (("GET", "/js/main.js"), "", 200),
        (("GET", "/style.css"), "", 200),
        (("GET", "/api/status"), "", 200),
    ];
    for (line, body, code) in rows {
        let dir = tempfile::tempdir().unwrap();
        let st = server(dir.path(), "home");
        write_list(dir.path(), &list(vec![tv.clone()]));
        let got = ask(&st, FAR, line, &[&with(VIEW)], body).await;
        assert_eq!((got.code, got.cookie.as_deref()), (code, Some(VIEW)), "{line:?}");
        assert_eq!(got.cache, "no-store", "{line:?}");
        assert_eq!(got.pair.is_some(), line.1 == "/signin", "{line:?}: the cookie of the pairing code");
    }
    // The token in the URL gives a key that has all rights; it is a new one, and stays.
    let dir = tempfile::tempdir().unwrap();
    let st = server(dir.path(), "home");
    write_list(dir.path(), &list(vec![tv]));
    let got = ask(&st, FAR, ("GET", &format!("/?token={TOK}")), &[&with(VIEW)], "").await;
    assert!(got.cookie.is_some_and(|c| c != VIEW), "the old view key took the place of the new key");
}

/// A request that ends its own key gets no cookie of it back; the end of another key keeps the renewal.
#[tokio::test]
async fn a_request_that_ends_its_own_key_gets_no_cookie_back() {
    let tomorrow = (chrono::Utc::now() + chrono::TimeDelta::days(1)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let soon = |name: &str, kind, secret: &str| GuestEntry { expires: tomorrow.clone(), ..key(name, kind, secret) };
    let rows = [
        ("host", LOOPBACK, DESK, "desk", None),
        ("host", LOOPBACK, DESK, "tv", Some(DESK)),
        ("full", FAR, LAPTOP, "laptop", None),
        ("full", FAR, LAPTOP, "tv", Some(LAPTOP)),
    ];
    for (who, peer, secret, ends, cookie) in rows {
        let dir = tempfile::tempdir().unwrap();
        let st = server(dir.path(), "home");
        let keys = [("desk", KeyKind::Host, DESK), ("laptop", KeyKind::Full, LAPTOP), ("tv", KeyKind::View, VIEW)];
        write_list(dir.path(), &list(keys.map(|(name, kind, secret)| soon(name, kind, secret)).into()));
        let body = format!(r#"{{"name":"{ends}"}}"#);
        let got = ask(&st, peer, ("POST", "/api/credentials/revoke"), &[&with(secret)], &body).await;
        assert_eq!((got.code, got.cookie.as_deref()), (200, cookie), "{who} ends {ends}: {}", got.body);
    }
}

/// "Revoke all" ends the choice "everyone" and keeps the home; the end of one key does not touch it.
#[tokio::test]
async fn revoke_all_ends_the_choice_everyone() {
    for (body, stays) in [(r#"{"name":"tv"}"#, true), (r#"{"old_sign_ins":true}"#, true), (r#"{"all":true}"#, false)] {
        let dir = tempfile::tempdir().unwrap();
        let st = server(dir.path(), "home");
        let got = ask(&st, AT_HOST, ("POST", "/api/credentials/revoke"), &[AUTH], body).await;
        assert_eq!(got.code, 200, "{body}: {}", got.body);
        let after = in_file(dir.path()).unwrap();
        assert_eq!((after.enabled, after.everyone_for.is_some()), (true, stays), "{body}");
    }
}

/// No line at any level has a value of the record or of the network.
#[tokio::test]
async fn no_log_line_has_a_private_value() {
    let (lines, _g) = capture();
    for state in STATES {
        let dir = tempfile::tempdir().unwrap();
        let st = server(dir.path(), state);
        let decline = r#"{"decline":true}"#;
        command(&st, "POST", decline).await;
        let on = on_body(&st).await;
        for body in [on.as_str(), decline, r#"{"on":false}"#, "{"] {
            command(&st, "POST", body).await;
        }
        std::fs::create_dir(dir.path().join(".web-home.toml.new")).unwrap();
        command(&st, "POST", &on_body(&st).await).await;
    }
    let all = lines.lines();
    for said in ["home mode is on", "home mode is off", "declined", "was not saved"] {
        assert!(all.iter().any(|(_, t)| t.contains(said)), "no line says: {said}");
    }
    for (level, t) in all {
        assert!(PRIVATE.iter().all(|p| !t.contains(p)) && !t.contains(&owner_fingerprint(TOK)), "a {level} line: {t}");
    }
}
