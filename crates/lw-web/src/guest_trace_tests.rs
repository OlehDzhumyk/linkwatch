//! Task 0483 f1: a view-only guest reads `path_trace` events without hop addresses, in the live
//! events, the events of a session and the live feed; the owner reads them with the addresses.
//! Task 0462: a guest reads no IPv6 address of the host.

use super::guest_tests::{cookie, get, guest, start_with};
use super::test_util::{AUTH, guest_target, meta_at};
use super::*;
use crate::model::{Envelope, EventKind, HopAnswer, HopClass, PathTrace, Record, Stream, TraceHop, TraceStop, TraceTrigger};
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A documentation address (RFC 5737): it stands for the ISP hop that the session keeps.
const HOP: &str = "198.51.100.7";

fn trace_env(seq: u64) -> Envelope {
    let hop = TraceHop {
        ttl: 2,
        class: HopClass::IspHop,
        addr: Some(HOP.parse().unwrap()),
        sent: 3,
        answered: 3,
        kind: Some(HopAnswer::TimeExceeded),
        rtt_ms: Some(4.5),
        other: false,
    };
    let trace = PathTrace {
        iface: "wlo1".into(),
        trigger: TraceTrigger::Incident,
        onset: None,
        state: None,
        target: "192.0.2.1".parse().unwrap(),
        stop: TraceStop::Silent,
        duration_ms: 900,
        hops: vec![hop],
        error: None,
    };
    Envelope { v: 1, run: "r".into(), seq, ts: chrono::Utc::now(), mono_ns: 0, rec: Record::Event(EventKind::PathTrace(trace)) }
}

/// A stopped session `past` with one `path_trace` event line. Gives its start.
fn past_session(data_dir: &Path) -> chrono::DateTime<chrono::Utc> {
    let dir = data_dir.join("past");
    std::fs::create_dir_all(&dir).unwrap();
    // Not the second of the running session of `start_with`: two sessions of one stamp have other ids.
    let now = chrono::Utc::now() - chrono::TimeDelta::hours(1);
    std::fs::write(dir.join("meta.json"), serde_json::to_vec(&meta_at("past", None, now)).unwrap()).unwrap();
    let line = serde_json::to_string(&trace_env(1)).unwrap() + "\n";
    std::fs::write(dir.join(store::stream_file_name(Stream::Events, now.date_naive())), line).unwrap();
    now
}

/// The first `data:` line of the live feed of a reader with `auth`, after `send` puts one record
/// on the feed.
async fn first_live_data(addr: SocketAddr, auth: &str, live: &Live) -> String {
    let mut sse = tokio::net::TcpStream::connect(addr).await.unwrap();
    let r = format!("GET /api/live HTTP/1.1\r\nHost: {addr}\r\n{auth}\r\nConnection: close\r\n\r\n");
    sse.write_all(r.as_bytes()).await.unwrap();
    let mut got = Vec::new();
    let mut sent = false;
    loop {
        let mut b = [0u8; 512];
        let n = tokio::time::timeout(Duration::from_secs(5), sse.read(&mut b)).await.unwrap().unwrap();
        assert!(n > 0, "the feed ended: {}", String::from_utf8_lossy(&got));
        got.extend_from_slice(&b[..n]);
        let text = String::from_utf8_lossy(&got).to_string();
        if !sent && text.contains("\r\n\r\n") {
            sent = true;
            let _ = live.feed.send(Arc::new(trace_env(9)));
        }
        if let Some(line) = text.lines().find(|l| l.starts_with("data:") && l.contains("path_trace")) {
            return line.to_string();
        }
    }
}

#[tokio::test]
async fn a_guest_gets_path_trace_events_without_hop_addresses_and_the_owner_with_them() {
    let dir = tempfile::tempdir().unwrap();
    let started = past_session(dir.path());
    let live = Live::new();
    live.update(|s| s.events.push_back(trace_env(5)));
    let (addr, _) = start_with(dir.path(), false, live.clone()).await;
    let gc = cookie(&guest(addr, "guest-k7mq").await);
    for target in ["/api/events", "/api/sessions/past/events"] {
        let (c, owner) = get(addr, target, AUTH).await;
        assert_eq!(c, 200, "{target}: {owner}");
        assert!(owner.contains("path_trace") && owner.contains(HOP), "{target}: the owner keeps the hop: {owner}");
        let stamp = started.format("%Y%m%dT%H%M%SZ").to_string();
        let (c, seen) = get(addr, &guest_target(target, &[("past", &stamp)]), &gc).await;
        assert_eq!(c, 200, "{target}: {seen}");
        assert!(seen.contains("path_trace") && seen.contains("isp_hop"), "{target}: the event and its hop class stay: {seen}");
        assert!(!seen.contains(HOP), "{target}: a guest got a hop address: {seen}");
    }
    let owner = first_live_data(addr, AUTH, &live).await;
    assert!(owner.contains(HOP), "{owner}");
    let seen = first_live_data(addr, &gc, &live).await;
    assert!(!seen.contains(HOP) && seen.contains("isp_hop"), "{seen}");
}

/// Task 0462: a guest gets no IPv6 address of the host or of its IPv6 gateway, in `/api/status`
/// (the last sample of a path) and in the live events (a `link_change`); the owner gets them.
#[tokio::test]
async fn a_guest_gets_no_ipv6_address_of_the_host() {
    use crate::model::{IfaceRole, Link6, LinkState};
    const V6: &str = "2001:db8:5::10";
    const GW6: &str = "fe80::1";
    let dir = tempfile::tempdir().unwrap();
    past_session(dir.path());
    let mut s = crate::demo::sample("wlo1", IfaceRole::Wifi);
    s.link.as_mut().expect("a read link").v6 =
        Link6 { ipv6: Some(V6.parse().unwrap()), ipv6_dad_failed: false, gateway6: Some(GW6.parse().unwrap()) };
    let change = EventKind::LinkChange { iface: "wlo1".into(), from: LinkState::default(), to: s.link.clone().expect("a read link") };
    let env = Envelope { v: 1, run: "r".into(), seq: 3, ts: chrono::Utc::now(), mono_ns: 0, rec: Record::Event(change) };
    let live = Live::new();
    live.update(|st| {
        st.events.push_back(env);
        st.ifaces.insert("wlo1".into(), crate::live::IfaceLive { last: Some(s.clone()), ..Default::default() });
    });
    let (addr, _) = start_with(dir.path(), false, live.clone()).await;
    let gc = cookie(&guest(addr, "guest-p4xz").await);
    for target in ["/api/status", "/api/events"] {
        let (c, owner) = get(addr, target, AUTH).await;
        assert!(c == 200 && owner.contains(V6) && owner.contains(GW6), "{target}: the owner keeps them: {owner}");
        let (c, seen) = get(addr, target, &gc).await;
        assert_eq!(c, 200, "{target}: {seen}");
        assert!(seen.contains("wlo1") && !seen.contains(V6) && !seen.contains(GW6), "{target}: a guest got an IPv6 address: {seen}");
    }
}

// ---------- task 0491: the session routes give a guest no value that names the home ----------

const SSID: &str = "HomeNet-7Q";
const BSSID: &str = "02:11:22:33:44:55";
/// The gateway of the samples of `synthetic-dual-path`.
const GW: &str = "192.0.2.1";
const GW_MAC: &str = "02:aa:bb:cc:dd:ee";
/// A group MAC that the gateway answered ARP with (task 0700).
const GROUP_MAC: &str = "03:bf:00:00:00:01";
const ISP: &str = "203.0.113.1";
const DNS: &str = "198.51.100.53";
const MODEL: &str = "RouterModel-X9";
const NOTE: &str = "Note-Kitchen-Window";
/// An SSID that ends in a backslash (`Cafe\`): its Debug form ends in `\\"` (review 0491 r1 f1).
const CAFE: &str = "Cafe";
/// Every value that names the home, the ISP or the router (task 0491 Rejects).
const PRIVATE: [&str; 10] = [SSID, BSSID, GW, GW_MAC, GROUP_MAC, ISP, DNS, MODEL, NOTE, CAFE];
/// An adapter name made from a MAC in a bundle of an older writer (review 0491 r1 f3).
const WLX: &str = "wlx00c0ca123456";
const WLX_MAC: &str = "00c0ca123456";

fn at(ts: &str, seq: u64, rec: Record) -> String {
    let env = Envelope { v: 1, run: "synthetic-run".into(), seq, ts: ts.parse().unwrap(), mono_ns: 0, rec };
    serde_json::to_string(&env).unwrap() + "\n"
}

fn security(detector: &str, detail: String) -> Record {
    Record::Event(EventKind::Security { detector: detector.into(), severity: "high".into(), iface: Some("wlo1".into()), detail })
}

/// The events that hold the values: the ISP hop note, the security findings, a roam next to the
/// outage at 10:01:40.
fn home_events() -> String {
    let roam = EventKind::Roam {
        iface: "wlo1".into(),
        from_bssid: Some(BSSID.into()),
        to_bssid: Some("02:00:00:00:00:56".into()),
        not_before: None,
    };
    [
        at("2026-01-15T10:00:05Z", 2, Record::Event(EventKind::Note { text: format!("isp hop {ISP} (was None)") })),
        at(
            "2026-01-15T10:00:06Z",
            3,
            security("gateway_mac_change", format!("gateway {GW} MAC changed from {GW_MAC} to 02:00:00:00:00:99")),
        ),
        at(
            "2026-01-15T10:00:07Z",
            4,
            security("evil_twin", format!("unknown BSSID {BSSID} (ch Some(6), Some(-40) dBm) advertising our SSID {SSID:?}")),
        ),
        at("2026-01-15T10:00:08Z", 5, security("dns_hijack", format!("DNS {DNS} returned non-public IP 10.0.0.1 for example.com"))),
        at(
            "2026-01-15T10:00:09Z",
            8,
            security("gateway_group_mac", format!("gateway {GW} answered ARP with the multicast MAC {GROUP_MAC}, which names no device")),
        ),
        at("2026-01-15T10:01:38Z", 6, Record::Event(roam)),
        at(
            "2026-01-15T10:01:39Z",
            7,
            security(
                "evil_twin",
                format!("unknown BSSID {BSSID} (ch Some(1), Some(-50) dBm) advertising our SSID {:?}", format!("{CAFE}\\")),
            ),
        ),
    ]
    .concat()
}

/// A bundle of an older writer (before task 0486): its lease keeps the server and DNS addresses, and
/// its path is a USB adapter named by its MAC ([`WLX`]).
fn old_bundle() -> String {
    let mut b: serde_json::Value = serde_json::from_str(include_str!("../../../testdata/compat/evidence/bundle-v1.json")).unwrap();
    b["samples"][0]["iface"] = WLX.into();
    b["aggregates"][0]["iface"] = WLX.into();
    let lease = serde_json::json!({ "ts": "2026-03-01T12:00:04.000Z", "type": "dhcp_lease", "iface": WLX,
        "lease": { "source": "networkd", "server": { "role": "public", "addr": ISP }, "dns": [{ "role": "public", "addr": DNS }] } });
    b["events"].as_array_mut().unwrap().push(lease);
    b.to_string()
}

/// The session `id`: `synthetic-dual-path` with the values of the home in its meta, events, router
/// line, summary and evidence bundle. `gw_mac`: the gateway MAC of its meta.
fn home_session(data_dir: &Path, id: &str, gw_mac: &str) {
    let dir = data_dir.join(id);
    let ev = dir.join("evidence");
    std::fs::create_dir_all(ev.join("read")).unwrap();
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/golden/synthetic-dual-path");
    for name in ["samples-20260115.jsonl", "events-20260115.jsonl", "speed-20260115.jsonl"] {
        std::fs::copy(golden.join(name), dir.join(name)).unwrap();
    }
    let mut meta = meta_at(id, Some("P1"), if id == "nest2" { "2026-01-15T10:00:01Z" } else { "2026-01-15T10:00:00Z" }.parse().unwrap());
    meta.note = Some(NOTE.into());
    meta.config = serde_json::json!({ "intervals": { "probe_ms": 1000 } });
    meta.network = Some(crate::model::NetworkFingerprint {
        gateway_ip: Some(GW.parse().unwrap()),
        gateway_mac: Some(gw_mac.into()),
        subnet: Some("192.0.2.0/24".into()),
        bssids: vec![BSSID.into()],
        isp_hop: Some(ISP.parse().unwrap()),
    });
    std::fs::write(dir.join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();
    let mut events = std::fs::OpenOptions::new().append(true).open(dir.join("events-20260115.jsonl")).unwrap();
    std::io::Write::write_all(&mut events, home_events().as_bytes()).unwrap();
    let router = crate::model::RouterSample { model: Some(MODEL.into()), uptime_s: Some(100), ..Default::default() };
    std::fs::write(dir.join("host-20260115.jsonl"), at("2026-01-15T10:00:10Z", 7, Record::Router(router))).unwrap();
    let summary = serde_json::json!({ "v": 1, "verdict": "all_ok", "availability_pct": 99.0, "isp_hop": ISP, "point": "P1" });
    std::fs::write(dir.join("summary.json"), summary.to_string()).unwrap();
    std::fs::write(dir.join("heartbeat"), r#"{"ts":"2026-01-15T10:09:59Z","boot_id":"b","mono_ns":0}"#).unwrap();
    let index = include_str!("../../../testdata/compat/evidence/index-v1.json");
    std::fs::write(ev.join("index.json"), index.replace(r#"["wlo1"]"#, &format!(r#"["{WLX}"]"#))).unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, old_bundle().as_bytes()).unwrap();
    std::fs::write(ev.join(format!("{BUNDLE_KEY}.json.gz")), gz.finish().unwrap()).unwrap();
}

const BUNDLE_KEY: &str = "outage-20260301T120000Z";

/// A server with the sessions `home` and `home2` (another gateway MAC), and a guest cookie.
async fn home_server() -> (tempfile::TempDir, SocketAddr, Live, String) {
    let dir = tempfile::tempdir().unwrap();
    home_session(dir.path(), "nest", GW_MAC);
    home_session(dir.path(), "nest2", "02:00:00:00:00:77");
    let live = Live::new();
    let (addr, _) = start_with(dir.path(), false, live.clone()).await;
    let gc = cookie(&guest(addr, "guest-h0me").await);
    (dir, addr, live, gc)
}

/// The sessions of [`home_server`] by the ids that a guest has for them (task 0840).
const IDS: [(&str, &str); 2] = [("nest2", "20260115T100001Z"), ("nest", "20260115T100000Z")];

/// The owner body of `target` holds each of `owner_has`; the guest body (`gc`) holds no value of
/// [`PRIVATE`]. Gives the guest body.
async fn owner_and_guest(addr: SocketAddr, gc: &str, target: &str, owner_has: &[&str]) -> String {
    let (c, owner) = get(addr, target, AUTH).await;
    assert_eq!(c, 200, "{target}: {owner}");
    for v in owner_has {
        assert!(owner.contains(v), "{target}: the owner lost {v}: {owner}");
    }
    let (c, seen) = get(addr, &guest_target(target, &IDS), gc).await;
    assert_eq!(c, 200, "{target}: {seen}");
    let leaked: Vec<_> = PRIVATE.iter().filter(|v| seen.contains(**v)).collect();
    assert!(leaked.is_empty(), "{target}: a guest got {leaked:?}: {seen}");
    seen
}

#[tokio::test]
async fn a_guest_gets_no_home_value_from_the_report() {
    let (_d, addr, _, gc) = home_server().await;
    let seen = owner_and_guest(addr, &gc, "/api/report?session=nest", &[MODEL, BSSID]).await;
    let v = test_util::json(&seen);
    assert!(v["verdict_code"].is_string() && v["episodes"].as_array().is_some_and(|e| !e.is_empty()), "the guest page is empty: {seen}");
    assert!(v["router"]["samples"].as_u64() == Some(1), "the guest keeps the router counts: {seen}");
}

#[tokio::test]
async fn a_guest_gets_no_home_value_from_the_report_export() {
    let (_d, addr, _, gc) = home_server().await;
    let has = [MODEL, BSSID, SSID, GW, GW_MAC, GROUP_MAC, "gateway_group_mac", DNS, CAFE];
    let seen = owner_and_guest(addr, &gc, "/api/report/export?session=nest&format=json", &has).await;
    assert!(test_util::json(&seen)["episodes"].as_array().is_some_and(|e| !e.is_empty()), "{seen}");
    let seen = owner_and_guest(addr, &gc, "/api/report/export?session=nest&format=md", &has).await;
    assert!(seen.contains("# linkwatch"), "{seen}");
}

#[tokio::test]
async fn a_guest_gets_no_home_value_from_the_session_summary() {
    let (_d, addr, _, gc) = home_server().await;
    let seen = owner_and_guest(addr, &gc, "/api/sessions/nest/summary", &[ISP]).await;
    assert_eq!(test_util::json(&seen)["verdict"], "all_ok", "{seen}");
}

#[tokio::test]
async fn a_guest_gets_no_home_value_from_the_session_list() {
    let (_d, addr, _, gc) = home_server().await;
    let seen = owner_and_guest(addr, &gc, "/api/sessions", &[NOTE, ISP]).await;
    let v = test_util::json(&seen);
    let home = v["sessions"].as_array().unwrap().iter().find(|s| s["id"] == "20260115T100000Z").cloned().unwrap_or_default();
    assert!(home["point"] == "place-1" && home["summary"]["verdict"] == "all_ok", "{seen}");
}

#[tokio::test]
async fn a_guest_gets_no_home_value_from_the_support_report() {
    let (_d, addr, _, gc) = home_server().await;
    for (format, has) in [("json", &[NOTE, SSID, GW][..]), ("md", &[NOTE, SSID, GW]), ("html", &[NOTE, GW]), ("text", &[])] {
        for audience in ["isp", "admin"] {
            let target = format!("/api/support-report?sessions=nest&format={format}&audience={audience}&redact=standard&evidence=1");
            let seen = owner_and_guest(addr, &gc, &target, has).await;
            assert!(!seen.is_empty(), "{target}");
        }
    }
}

#[tokio::test]
async fn a_guest_gets_no_home_value_from_the_comparison() {
    let (_d, addr, _, gc) = home_server().await;
    let seen = owner_and_guest(addr, &gc, "/api/compare?sessions=nest,nest2", &[BSSID]).await;
    assert_eq!(test_util::json(&seen)["network_matches"][0]["match_kind"], "same", "the guest keeps the match: {seen}");
    owner_and_guest(addr, &gc, "/api/compare?sessions=nest,nest2&format=md", &[BSSID]).await;
}

#[tokio::test]
async fn a_guest_gets_no_home_value_from_the_evidence_routes() {
    let (_d, addr, _, gc) = home_server().await;
    let seen = owner_and_guest(addr, &gc, &format!("/api/sessions/nest/evidence/{BUNDLE_KEY}"), &[ISP, DNS, WLX_MAC]).await;
    assert!(test_util::json(&seen)["bundle"]["events"].as_array().is_some_and(|e| e.len() == 4), "the guest keeps the events: {seen}");
    assert!(!seen.contains(WLX_MAC) && seen.contains("wifi-usb"), "a guest got the adapter MAC: {seen}");
    let seen = owner_and_guest(addr, &gc, "/api/sessions/nest/evidence", &[]).await;
    assert!(seen.contains(BUNDLE_KEY), "{seen}");
    // Review 0491 r2 f2: the list route aliases the interface names too.
    assert!(!seen.contains(WLX_MAC), "a guest got the adapter MAC from the list: {seen}");
}

#[tokio::test]
async fn a_guest_gets_no_owner_note_in_the_status() {
    let (_d, addr, live, gc) = home_server().await;
    live.update(|s| s.session.as_mut().unwrap().note = Some(NOTE.into()));
    let seen = owner_and_guest(addr, &gc, "/api/status", &[NOTE]).await;
    assert!(test_util::json(&seen)["session"]["point"] == "place-2", "{seen}");
}

/// Review 0491 r1 f2: the control route gives a guest no owner note.
#[tokio::test]
async fn a_guest_gets_no_owner_note_from_the_control_route() {
    let (_d, addr, live, gc) = home_server().await;
    live.update(|s| s.session.as_mut().unwrap().note = Some(NOTE.into()));
    let seen = owner_and_guest(addr, &gc, "/api/control", &[NOTE]).await;
    assert!(test_util::json(&seen)["point"] == "place-2", "{seen}");
}

/// Review 0491 r1 f8: the advice of a cached audit names the gateway; a guest gets it hidden.
#[cfg(feature = "router-audit")]
#[tokio::test]
async fn a_guest_gets_no_gateway_from_the_advice() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, st) = super::guest_tests::start_with_state(dir.path(), Live::new()).await;
    let port = crate::router::PortCheck { port: 23, service: "telnet".into(), open: true, risk: "high".into() };
    let audit = crate::router::RouterAudit { gateway_ip: Some(GW.into()), ports: vec![port], ..Default::default() };
    *st.router_audit.lock().await = Some(audit);
    let gc = cookie(&guest(addr, "guest-adv1ce").await);
    let seen = owner_and_guest(addr, &gc, "/api/advice", &[GW]).await;
    assert!(seen.contains("port_high_23"), "the guest keeps the advice: {seen}");
}

#[cfg(feature = "router-audit")]
#[tokio::test]
async fn a_guest_gets_no_gateway_from_the_router_audit() {
    use crate::model::IfaceRole;
    let (_d, addr, live, gc) = home_server().await;
    let mut s = crate::demo::sample("wlo1", IfaceRole::Wifi);
    s.link.as_mut().expect("a read link").gateway = Some(GW.parse().unwrap());
    live.update(|st| {
        st.ifaces.insert("wlo1".into(), crate::live::IfaceLive { last: Some(s.clone()), ..Default::default() });
        let net = crate::model::NetworkFingerprint { gateway_mac: Some(GW_MAC.into()), ..Default::default() };
        st.session.as_mut().unwrap().network = Some(net);
    });
    let seen = owner_and_guest(addr, &gc, "/api/router/audit", &[GW, GW_MAC]).await;
    assert!(test_util::json(&seen)["warnings"].as_array().is_some_and(|w| !w.is_empty()), "{seen}");
}

/// A reader of `web.view = "open"` (no credential) is not the owner: the same rule as a guest.
#[tokio::test]
async fn an_open_view_reader_gets_no_home_value() {
    let dir = tempfile::tempdir().unwrap();
    home_session(dir.path(), "nest", GW_MAC);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let opts = WebRouterOpts { open_view: true, ..Default::default() };
    let data = dir.path().to_path_buf();
    tokio::spawn(serve_on_with_opts(
        listener,
        Live::new(),
        data,
        None,
        Some(test_util::TOK.to_string()),
        None,
        opts,
        std::future::pending(),
    ));
    for (target, has) in [("/api/sessions", &[NOTE, ISP][..]), ("/api/report?session=nest", &[MODEL])] {
        owner_and_guest(addr, "X-None: 1", target, has).await;
    }
}
