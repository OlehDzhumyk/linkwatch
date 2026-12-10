//! Task 0483 f1: a view-only guest reads `path_trace` events without hop addresses, in the live
//! events, the events of a session and the live feed; the owner reads them with the addresses.
//! Task 0462: a guest reads no IPv6 address of the host.

use super::guest_tests::{cookie, get, guest, start_with};
use super::test_util::{AUTH, meta_at};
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
    };
    Envelope { v: 1, run: "r".into(), seq, ts: chrono::Utc::now(), mono_ns: 0, rec: Record::Event(EventKind::PathTrace(trace)) }
}

/// A stopped session `past` with one `path_trace` event line.
fn past_session(data_dir: &Path) {
    let dir = data_dir.join("past");
    std::fs::create_dir_all(&dir).unwrap();
    let now = chrono::Utc::now();
    std::fs::write(dir.join("meta.json"), serde_json::to_vec(&meta_at("past", None, now)).unwrap()).unwrap();
    let line = serde_json::to_string(&trace_env(1)).unwrap() + "\n";
    std::fs::write(dir.join(store::stream_file_name(Stream::Events, now.date_naive())), line).unwrap();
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
    past_session(dir.path());
    let live = Live::new();
    live.update(|s| s.events.push_back(trace_env(5)));
    let (addr, _) = start_with(dir.path(), false, live.clone()).await;
    let gc = cookie(&guest(addr, "guest-k7mq").await);
    for target in ["/api/events", "/api/sessions/past/events"] {
        let (c, owner) = get(addr, target, AUTH).await;
        assert_eq!(c, 200, "{target}: {owner}");
        assert!(owner.contains("path_trace") && owner.contains(HOP), "{target}: the owner keeps the hop: {owner}");
        let (c, seen) = get(addr, target, &gc).await;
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
    s.link.v6 = Link6 { ipv6: Some(V6.parse().unwrap()), ipv6_dad_failed: false, gateway6: Some(GW6.parse().unwrap()) };
    let change = EventKind::LinkChange { iface: "wlo1".into(), from: LinkState::default(), to: s.link.clone() };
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
