//! Server-level web tests over a real local socket: static files, the token and Host checks,
//! the UI module table. The tests of each API tab are in `web/api/tests/`.

use super::test_util::{
    AUTH, JSON, TOK, connect_from, get, get_auth, json, meta_at, note_env, post, raw, slow_body, start, start_control, status_and_body,
    status_from,
};
use super::*;
use crate::access::host_allowed;
use crate::live::{IfaceLive, MinuteBucket};
use crate::model::{Envelope, EventKind, Record};

/// Host, router and LAN values of the live snapshot of `static_and_status_endpoints`.
fn fill_observer(s: &mut crate::live::LiveSnapshot) {
    s.host = Some(crate::model::HostSample {
        cpu_pct: Some(15.0),
        mem_used_pct: Some(42.0),
        temp_c: Some(41.5),
        clock_synced: Some(true),
        ..Default::default()
    });
    s.router = Some(crate::model::RouterSample {
        source: Some("upnp_igd".into()),
        model: Some("Example GW".into()),
        wan_status: Some("Connected".into()),
        phy_status: Some("Up".into()),
        uptime_s: Some(3600),
        wan_rx_pps: Some(420.0),
        wan_tx_pps: Some(90.0),
        bytes_saturated: true,
        ..Default::default()
    });
    s.lan = Some(crate::model::LanSample {
        iface: "eth0".into(),
        prefix_len: Some(24),
        probed: 253,
        ping_alive: 6,
        arp_alive: 14,
        unique_seen: 19,
    });
    s.lan_history.push_back(crate::live::LanPoint {
        t: chrono::Utc::now() - chrono::TimeDelta::minutes(90),
        arp_alive: 8,
        ping_alive: 3,
        unique_seen: 12,
    });
    s.lan_history.push_back(crate::live::LanPoint {
        t: chrono::Utc::now() - chrono::TimeDelta::minutes(10),
        arp_alive: 14,
        ping_alive: 6,
        unique_seen: 19,
    });
}

/// A Wi-Fi path with 120 minutes, a scan and an associated station.
fn fill_wifi(s: &mut crate::live::LiveSnapshot) {
    let mut i = IfaceLive { name: "wlan0".into(), ..Default::default() };
    for m in 0..120 {
        i.minutes.push_back(MinuteBucket { t: chrono::Utc::now() - chrono::TimeDelta::minutes(120 - m), ticks: 60, ..Default::default() });
    }
    s.ifaces.insert("wlan0".into(), i);
    s.last_scan.insert(
        "wlan0".into(),
        crate::model::ScanReport {
            iface: "wlan0".into(),
            fresh: true,
            reason: None,
            bss: vec![crate::model::ScanBss {
                bssid: "02:00:00:00:00:10".into(),
                ssid: Some("HomeNet".into()),
                freq_mhz: 5180,
                channel: Some(36),
                width_mhz: Some(80),
                signal_dbm: Some(-42.0),
                associated: true,
                seen_ms_ago: Some(100),
                ..Default::default()
            }],
        },
    );
    if let Some(iface) = s.ifaces.get_mut("wlan0") {
        iface.wifi = Some(crate::model::WifiStation {
            iface: "wlan0".into(),
            connected: true,
            bssid: Some("02:00:00:00:00:10".into()),
            ssid: Some("HomeNet".into()),
            freq_mhz: Some(5180),
            channel: Some(36),
            ..Default::default()
        });
    }
}

/// The page, the headers of the UI modules and the 404s of the static files. Each UI module and its
/// HTML sinks: `fs_f02_` in `fs_web_tests.rs`.
async fn check_static_files(addr: std::net::SocketAddr) {
    let (c, body) = get(addr, "/").await;
    assert_eq!(c, 200);
    assert!(body.contains("<html"));
    assert!(body.contains(r#"<script type="module" src="/js/main.js"></script>"#));
    let r = raw(addr, "GET /js/main.js HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n").await.to_ascii_lowercase();
    assert!(r.contains("content-type: text/javascript; charset=utf-8"), "{r}");
    assert!(r.contains("content-security-policy: default-src 'self'"), "{r}");
    for path in ["/js/nope.js", "/js/..%2Fmod.rs", "/js/../index.html", "/js/", "/js/api/Envelope.js", "/app.js"] {
        assert_eq!(get(addr, path).await.0, 404, "{path}");
    }
    assert_eq!(get(addr, "/style.css").await.0, 200);
    assert_eq!(get(addr, "/nope").await.0, 404);
}

#[tokio::test]
async fn static_and_status_endpoints() {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    live.update(|s| {
        fill_observer(s);
        fill_wifi(s);
        s.events.push_back(note_env(1, "a"));
        s.events.push_back(note_env(2, "b"));
        s.events.push_back(Envelope {
            v: 1,
            run: "r".into(),
            seq: 3,
            ts: chrono::Utc::now(),
            mono_ns: 0,
            rec: Record::Event(EventKind::Security {
                detector: "gateway_mac_change".into(),
                severity: "high".into(),
                iface: Some("wlan0".into()),
                detail: "test".into(),
            }),
        });
    });
    let (addr, stop) = start(live, d.path().to_path_buf(), None).await;

    check_static_files(addr).await;

    let (c, body) = get(addr, "/api/status").await;
    assert_eq!(c, 200);
    let v = json(&body);
    assert!(v["ifaces"]["wlan0"].get("minutes").is_none());
    assert_eq!(v["ifaces"]["wlan0"]["minutes_count"], 120);
    assert_eq!(v["host"]["cpu_pct"], 15.0);
    assert_eq!(v["router"]["model"], "Example GW");
    assert_eq!(v["router"]["bytes_saturated"], true);
    assert_eq!(v["lan"]["arp_alive"], 14);
    assert_eq!(v["lan"]["unique_seen"], 19);

    let v = json(&get(addr, "/api/scan").await.1);
    assert_eq!(v["scan"]["wlan0"]["our_ssid"], "HomeNet");
    assert_eq!(v["scan"]["wlan0"]["our_bssid"], "02:00:00:00:00:10");
    assert_eq!(v["scan"]["wlan0"]["report"]["bss"][0]["width_mhz"], 80);

    let v = json(&get(addr, "/api/minutes?iface=wlan0&hours=1").await.1);
    assert_eq!(v["ifaces"]["wlan0"].as_array().unwrap().len(), 60);
    assert_eq!(v["lan"].as_array().unwrap().len(), 1);
    assert_eq!(v["lan"][0]["arp_alive"], 14);

    let v = json(&get(addr, "/api/events?limit=1").await.1);
    assert_eq!(v["events"][0]["seq"], 3);
    assert_eq!(v["events"][0]["kind"], "security");

    assert_eq!(get(addr, "/api/site").await.0, 404);
    assert_eq!(get(addr, "/api/sessions/..%2Fetc/summary").await.0, 400);
    assert_eq!(get(addr, "/api/sessions/missing/summary").await.0, 404);
    let _ = stop.send(());
}

#[test]
fn example_config_parses() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/linkwatch.toml");
    let cfg = lw_config::Config::load(Some(&path)).unwrap();
    assert_eq!(cfg.interfaces.len(), 2);
}

#[tokio::test]
async fn bind_failure_is_an_error() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let r = serve(addr, Live::new(), PathBuf::from("/tmp"), None, None, None, async {}).await;
    let e = r.unwrap_err().to_string();
    assert!(e.contains("cannot listen"), "{e}");
}

#[tokio::test]
async fn fs_f01_token_host_check_and_security_headers() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let tok = "abcdefghijklmnop1234".to_string();
    tokio::spawn(serve_on(listener, Live::new(), PathBuf::from("/nonexistent"), None, Some(tok.clone()), None, std::future::pending()));
    let r = raw(addr, "GET /api/status HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").await;
    assert!(r.starts_with("HTTP/1.1 401"), "{r}");
    // Task 0439: the token in a page URL gives a cookie and a redirect without it.
    let r = raw(addr, &format!("GET /?token={tok} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")).await;
    assert!(r.starts_with("HTTP/1.1 303"), "{r}");
    assert!(r.to_ascii_lowercase().contains("set-cookie: linkwatch_token="), "{r}");
    assert!(r.to_ascii_lowercase().contains("content-security-policy"), "{r}");
    let r =
        raw(addr, &format!("GET /api/status HTTP/1.1\r\nHost: x\r\nCookie: a=b; linkwatch_token={tok}\r\nConnection: close\r\n\r\n")).await;
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    let r = raw(addr, &format!("GET /api/status HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {tok}\r\nConnection: close\r\n\r\n")).await;
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    let r = raw(addr, "GET /api/status?token=wrongwrongwrongwrong HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").await;
    assert!(r.starts_with("HTTP/1.1 401"), "{r}");
}

#[tokio::test]
async fn foreign_host_is_refused_without_token() {
    let (addr, _stop) = start(Live::new(), PathBuf::from("/nonexistent"), None).await;
    let r = raw(addr, "GET /api/status HTTP/1.1\r\nHost: evil.example.com\r\nConnection: close\r\n\r\n").await;
    assert!(r.starts_with("HTTP/1.1 403"), "{r}");
    for h in ["192.168.0.10:8080", "localhost:8080", "lab", "box.local", "[::1]:8080"] {
        assert!(host_allowed(h), "{h}");
    }
    assert!(!host_allowed("rebind.attacker.net:8080"));
    assert!(!host_allowed("[::1].evil.com"));
}

/// The served module table is exactly the compiled UI (src/web/ui/dist), each module comes from
/// a TypeScript source, and every relative import names a served module (with `.js`).
#[test]
fn ui_module_table_matches_dist() {
    use std::collections::BTreeSet;
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/web/ui");
    let names = |dir: &str, ext: &str| -> BTreeSet<String> {
        std::fs::read_dir(ui.join(dir))
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter_map(|n| n.strip_suffix(ext).map(str::to_string))
            .collect()
    };
    let served: BTreeSet<String> = UI_MODULES.iter().map(|(n, _)| n.strip_suffix(".js").unwrap().to_string()).collect();
    assert_eq!(served, names("dist", ".js"), "UI_MODULES in crates/lw-web/src/lib.rs vs src/web/ui/dist");
    assert_eq!(served, names("src", ".ts"), "src/web/ui/src/*.ts vs src/web/ui/dist (run `npm run build`)");
    assert!(served.contains("main"));
    for (name, body) in UI_MODULES {
        for line in body.lines().map(str::trim_start) {
            let Some(rest) = line.strip_prefix("import ").or_else(|| line.strip_prefix("export ")) else { continue };
            let Some((_, spec)) = rest.split_once(" from \"") else { continue };
            let spec = spec.split('"').next().unwrap();
            let target = spec.strip_prefix("./").unwrap_or_else(|| panic!("{name}: import {spec:?} is not ./<module>.js"));
            assert!(UI_MODULES.iter().any(|(n, _)| *n == target), "{name}: import {spec:?} is not a served module");
        }
    }
}

#[tokio::test]
async fn open_view_reads_without_token_but_changes_need_it() {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    live.update(|s| s.session = Some(meta_at("cur", Some("B1/F2/R3"), chrono::Utc::now())));
    let (ctl, _rx) = crate::control::channel();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let opts = WebRouterOpts { open_view: true, ..Default::default() };
    tokio::spawn(serve_on_with_opts(
        listener,
        live,
        d.path().to_path_buf(),
        None,
        Some(TOK.to_string()),
        Some(ctl),
        opts,
        std::future::pending(),
    ));

    // Viewing works without the token, and the UI learns that control is off for this client.
    let (c, body) = get(addr, "/api/status").await;
    assert_eq!(c, 200, "{body}");
    let v = json(&get(addr, "/api/control").await.1);
    assert_eq!(v["enabled"], false);
    assert!(v["reason"].as_str().unwrap().contains("read-only"), "{v}");
    assert_eq!(v["off"], "read_only", "{v}");
    // With the token the same client may control.
    assert_eq!(json(&get_auth(addr, "/api/control").await.1)["enabled"], true);

    // Every change still needs the token.
    assert_eq!(post(addr, "/api/control/session", &[JSON], r#"{"point":"B1/F2/R1"}"#).await.0, 401);
    assert_eq!(post(addr, "/api/router/probe", &[JSON], r#"{"adapter":"auto"}"#).await.0, 401);

    // Open view still refuses foreign Host names (DNS rebinding).
    let r = raw(addr, "GET /api/status HTTP/1.1\r\nHost: evil.example.com\r\nConnection: close\r\n\r\n").await;
    assert_eq!(status_and_body(&r).0, 403);
}

#[tokio::test]
async fn fs_f03_session_ids_with_path_parts_are_refused() {
    let (addr, stop) = start(Live::new(), PathBuf::from("/nonexistent"), None).await;
    assert_eq!(get(addr, "/api/sessions/..%2Fetc/summary").await.0, 400);
    assert_eq!(get(addr, "/api/sessions/.hidden/summary").await.0, 400);
    assert_eq!(get(addr, "/api/sessions/missing/summary").await.0, 404);
    let _ = stop.send(());
}

/// True when the server closed `s`: EOF or a reset within `wait`. False: still open.
async fn closed_within(s: &mut tokio::net::TcpStream, wait: std::time::Duration) -> bool {
    use tokio::io::AsyncReadExt;
    let mut buf = [0u8; 4096];
    loop {
        match tokio::time::timeout(wait, s.read(&mut buf)).await {
            Err(_) => return false,
            Ok(Ok(0) | Err(_)) => return true,
            Ok(Ok(_)) => {} // the rest of a response: read on
        }
    }
}

/// Release arch review C f3 (task 0499): a LAN peer with no credential cannot hold the file
/// descriptors of the measuring process. Over the cap a new connection closes at once; slow
/// headers and idle kept-alive connections close after the header timeout; then a new client works.
/// A live stream is not idle: it stays open past the header timeout.
#[tokio::test]
async fn slow_clients_cannot_hold_more_than_the_connection_limit() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;
    let live = Live::new();
    let (addr, stop) = start(live.clone(), PathBuf::from("/nonexistent"), None).await;
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET /api/live HTTP/1.0\r\nHost: t\r\n\r\n").await.unwrap();
    let mut stream = tokio::io::BufReader::new(stream);
    // One idle kept-alive connection after a full request.
    let mut idle = TcpStream::connect(addr).await.unwrap();
    idle.write_all(b"GET /api/status HTTP/1.1\r\nHost: t\r\n\r\n").await.unwrap();
    let mut slow = Vec::new();
    for _ in 2..limits::MAX_CONNECTIONS {
        let mut s = TcpStream::connect(addr).await.unwrap();
        s.write_all(b"G").await.unwrap(); // a header that never ends
        slow.push(s);
    }
    let mut over = TcpStream::connect(addr).await.unwrap();
    assert!(closed_within(&mut over, Duration::from_secs(3)).await, "a connection over the limit stays open");

    let t = limits::HEADER_READ_TIMEOUT + Duration::from_secs(2);
    assert!(closed_within(&mut idle, t).await, "an idle kept-alive connection stays open after the header timeout");
    for s in &mut slow {
        assert!(closed_within(s, Duration::from_secs(2)).await, "a slow header stays open after the header timeout");
    }
    assert_eq!(get(addr, "/api/status").await.0, 200, "a new client after the header timeout");
    live.feed.send(Arc::new(note_env(1, "mark-after-timeout"))).unwrap();
    let mut line = String::new();
    while !line.contains("mark-after-timeout") {
        line.clear();
        let n = tokio::time::timeout(Duration::from_secs(5), stream.read_line(&mut line)).await.unwrap().unwrap();
        assert!(n > 0, "the live stream closed at the header timeout");
    }
    let _ = stop.send(());
}

const FORM: &str = "Content-Type: application/x-www-form-urlencoded";

/// Review 0499 f1 (task 0501): one address with no credential cannot take every connection with
/// slow request bodies: another address still gets the sign-in page. When one of its connections
/// closes, the address gets a place again.
#[tokio::test]
async fn one_address_cannot_hold_every_connection() {
    use std::net::Ipv4Addr;
    let (addr, _d, _count) = start_control(None, Some(TOK)).await;
    let (one, two) = (Ipv4Addr::new(127, 0, 0, 1), Ipv4Addr::new(127, 0, 0, 2));
    let mut held = Vec::new();
    for _ in 0..limits::MAX_CONNECTIONS {
        held.push(slow_body(one, addr, "/signin", &[FORM]).await);
    }
    assert_eq!(status_from(two, addr, "/signin").await, Some(200), "another address after 64 slow bodies from one");
    assert_eq!(status_from(one, addr, "/signin").await, None, "an address over its share gets one more connection");
    // The client ends its body early; the server answers and closes. The place is free right after
    // the close: each next try of the same address is a new connection.
    let mut first = held.swap_remove(0);
    tokio::io::AsyncWriteExt::shutdown(&mut first).await.unwrap();
    assert!(closed_within(&mut first, Duration::from_secs(5)).await, "a body that ended early keeps its connection");
    let mut again = None;
    for _ in 0..100 {
        again = status_from(one, addr, "/signin").await;
        if again.is_some() {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert_eq!(again, Some(200), "a closed connection did not give its place back");
}

/// Review 0499 f1 (task 0501): slow request bodies from 4 addresses (16 each) fill every
/// connection. Each one closes after the body timeout, on the sign-in form and on a control POST,
/// and a new client then gets an answer. A 4 KiB body that comes in parts (a full request of
/// another client between two parts) still signs in.
#[tokio::test]
async fn slow_request_bodies_close_after_the_body_timeout() {
    use std::net::Ipv4Addr;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (addr, _d, _count) = start_control(None, Some(TOK)).await;
    let mut slow = Vec::new();
    for i in 0..limits::MAX_CONNECTIONS {
        let src = Ipv4Addr::new(127, 0, 0, 1 + (i % 4) as u8);
        let s = match i % 2 {
            0 => slow_body(src, addr, "/signin", &[FORM]).await,
            _ => slow_body(src, addr, "/api/control/session", &[AUTH, JSON]).await,
        };
        slow.push(s);
    }
    let new = Ipv4Addr::new(127, 0, 0, 5);
    assert_eq!(status_from(new, addr, "/signin").await, None, "a client over the connection limit gets an answer");
    let t = limits::BODY_READ_TIMEOUT + Duration::from_secs(3);
    for (i, s) in slow.iter_mut().enumerate() {
        assert!(closed_within(s, t).await, "slow body {i} holds its connection after the body timeout");
    }
    assert_eq!(status_from(new, addr, "/signin").await, Some(200), "a new client after the body timeout");

    let body = format!("token={TOK}&next=%2F&pad={}", "x".repeat(3900));
    assert!(body.len() <= api::CONTROL_BODY_LIMIT);
    let mut s = connect_from(new, addr).await;
    let head = format!("POST /signin HTTP/1.1\r\nHost: {addr}\r\n{FORM}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    s.write_all(head.as_bytes()).await.unwrap();
    for part in body.as_bytes().chunks(1000) {
        s.write_all(part).await.unwrap();
        assert_eq!(status_from(Ipv4Addr::new(127, 0, 0, 6), addr, "/signin").await, Some(200));
    }
    let mut buf = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut buf)).await.unwrap().unwrap();
    let (code, _) = status_and_body(&String::from_utf8_lossy(&buf));
    assert_eq!(code, 303, "a large body within the time does not sign in");
}

/// Review 0499 f2 (task 0501): at the stop signal the listener closes at once, also while a
/// connection is still open: a new client gets "connection refused", not a wait with no answer.
/// The open connection then ends too.
#[tokio::test]
async fn the_listener_closes_at_the_stop_signal() {
    let (addr, stop) = start(Live::new(), PathBuf::from("/nonexistent"), None).await;
    let mut open = slow_body(std::net::Ipv4Addr::LOCALHOST, addr, "/signin", &[FORM]).await;
    // The server accepts in order: this answer comes after it took the open connection.
    assert_eq!(get(addr, "/api/status").await.0, 200);
    let _ = stop.send(());
    // The stop goes through a few tasks; each try gives them a turn. Fewer tries than the listen
    // backlog (128 on the CI host): an open listener with a full queue refuses too.
    let mut refused = false;
    for _ in 0..50 {
        refused = tokio::net::TcpStream::connect(addr).await.is_err();
        if refused {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert!(refused, "a new client can connect after the stop signal");
    assert!(closed_within(&mut open, limits::BODY_READ_TIMEOUT + Duration::from_secs(2)).await, "an open connection stays after stop");
}
