//! Tests of the live tab (`api/live.rs`): the SSE feed and the minutes history.

use crate::api::iface_filter::IfaceFilter;
use crate::live::Live;
use crate::model::{Envelope, Record, SessionMeta};
use crate::test_util::*;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[tokio::test]
async fn sse_streams_envelopes_and_ends_on_shutdown() {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    let (addr, stop) = start(live.clone(), d.path().to_path_buf(), None).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    s.write_all(b"GET /api/live HTTP/1.1\r\nHost: t\r\n\r\n").await.unwrap();
    let mut got = String::new();
    let mut buf = [0u8; 4096];
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !got.contains("hello-sse") {
        assert!(tokio::time::Instant::now() < deadline, "no SSE data: {got}");
        let _ = live.feed.send(Arc::new(note_env(1, "hello-sse")));
        if let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(100), s.read(&mut buf)).await {
            assert!(n > 0, "connection closed early");
            got.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
    }
    assert!(got.contains("text/event-stream"));
    let _ = stop.send(());
    // The stream ends after shutdown; the server closes the connection.
    let r = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            match s.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
        }
    })
    .await;
    assert!(r.is_ok(), "SSE connection still open after shutdown");
}

/// Writes the session `old_sess` of 2023 under `data_dir`: its meta, one Wi-Fi sample line and
/// one LAN line, all at the same old time.
fn write_old_session(data_dir: &std::path::Path) {
    let sdir = data_dir.join("old_sess");
    std::fs::create_dir_all(&sdir).unwrap();
    let old_t = chrono::DateTime::from_timestamp(1_700_000_000, 0).unwrap();
    let meta = SessionMeta {
        v: 1,
        session: "old_sess".into(),
        started: old_t,
        host: "h".into(),
        version: "0".into(),
        point: None,
        label: None,
        note: None,
        config: serde_json::json!({}),
        host_id: None,
        tz_offset_s: None,
        clock_synced: None,
        network: None,
        targets: Vec::new(),
        signals: None,
        adapters: Vec::new(),
    };
    std::fs::write(sdir.join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();
    let env = Envelope {
        v: 1,
        run: "r".into(),
        seq: 1,
        ts: old_t,
        mono_ns: 0,
        rec: Record::Sample(crate::model::Sample {
            v6: Default::default(),
            iface: "wlo1".into(),
            role: crate::model::IfaceRole::Wifi,
            link: Some(crate::model::LinkState::default()),
            gw: Some(crate::model::ProbeResult::ok(4.0)),
            isp: None,
            net: crate::model::MultiResult { ok: 3, of: 3, rtt_ms: Some(12.0), host_ms: None },
            tcp: None,
            dns: None,
            rx_delta: Some(0),
            tx_delta: Some(0),
            state: crate::model::PathState::Ok,
            speedtest_active: false,
            overrun: false,
            scan_active: false,
            scan_external: None,
            t: Some(old_t),
            freq_mhz: Some(5180),
            dns_class: None,
            dns_answer: None,
            dns_used: None,
            pkt_delta: None,
        }),
    };
    let day_name = format!("samples-{}.jsonl", old_t.format("%Y%m%d"));
    std::fs::write(sdir.join(day_name), format!("{}\n", serde_json::to_string(&env).unwrap())).unwrap();
    let lan_env = Envelope {
        v: 1,
        run: "r".into(),
        seq: 2,
        ts: old_t,
        mono_ns: 0,
        rec: Record::Lan(crate::model::LanSample {
            iface: "enp1s0".into(),
            prefix_len: Some(24),
            probed: 253,
            ping_alive: 4,
            arp_alive: 9,
            unique_seen: 9,
        }),
    };
    let host_name = format!("host-{}.jsonl", old_t.format("%Y%m%d"));
    std::fs::write(sdir.join(host_name), format!("{}\n", serde_json::to_string(&lan_env).unwrap())).unwrap();
}

#[tokio::test]
async fn old_session_minutes_still_readable() {
    let d = tempfile::tempdir().unwrap();
    write_old_session(d.path());

    let (addr, stop) = start(Live::new(), d.path().to_path_buf(), None).await;
    let (c, body) = get(addr, "/api/minutes?session=old_sess&hours=6").await;
    assert_eq!(c, 200);
    let v = json(&body);
    assert_eq!(v["ifaces"]["wlo1"].as_array().unwrap().len(), 1);
    assert_eq!(v["lan"].as_array().unwrap().len(), 1);
    assert_eq!(v["lan"][0]["arp_alive"], 9);

    let (c, body) = get(addr, "/api/minutes?session=old_sess&minutes=15").await;
    assert_eq!(c, 200);
    assert_eq!(json(&body)["ifaces"]["wlo1"].as_array().unwrap().len(), 1);

    let (c, body) = get(addr, "/api/report?session=old_sess").await;
    assert_eq!(c, 200);
    let rep = json(&body);
    assert_eq!(rep["session"], "old_sess");
    assert_eq!(rep["ifaces"][0]["iface"], "wlo1");
    assert!(!rep["verdict_summary"].as_str().unwrap().is_empty());
    assert_eq!(rep["lan"]["arp_alive_max"], 9);
    let _ = stop.send(());
}

/// A samples line of `wlo1` at `ts`.
fn sample_line(seq: u64, ts: chrono::DateTime<chrono::Utc>) -> String {
    let rec = Record::Sample(crate::model::Sample {
        v6: Default::default(),
        iface: "wlo1".into(),
        role: crate::model::IfaceRole::Wifi,
        link: Some(crate::model::LinkState::default()),
        gw: Some(crate::model::ProbeResult::ok(4.0)),
        isp: None,
        net: crate::model::MultiResult { ok: 3, of: 3, rtt_ms: Some(12.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: crate::model::PathState::Ok,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: Some(ts),
        freq_mhz: Some(5180),
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    });
    serde_json::to_string(&Envelope { v: 1, run: "r".into(), seq, ts, mono_ns: 0, rec }).unwrap()
}

#[test]
fn minutes_from_a_long_session_keep_the_newest_lines_and_count_the_cut() {
    let d = tempfile::tempdir().unwrap();
    // A whole minute, so that the bucket times equal the line times.
    let t0 = chrono::DateTime::from_timestamp(1_700_000_040, 0).unwrap();
    let minute = |i: i64| t0 + chrono::TimeDelta::minutes(i);
    let mut lines: Vec<String> = (0..10).map(|i| sample_line(i as u64 + 1, minute(i))).collect();
    // Task 0328: a line of a newer format is named and does not count as a kept line.
    lines.push(format!(r#"{{"v":{},"seq":11,"time":"x"}}"#, crate::model::SCHEMA_VERSION + 1));
    std::fs::write(d.path().join(format!("samples-{}.jsonl", t0.format("%Y%m%d"))), lines.join("\n") + "\n").unwrap();

    let h = super::super::live_history::minutes_from_disk(d.path(), &IfaceFilter::all(), 60, 4);
    let buckets = &h.ifaces["wlo1"];
    let times: Vec<_> = buckets.iter().map(|b| b.t).collect();
    assert_eq!(times, [minute(6), minute(7), minute(8), minute(9)], "the newest four lines stay, the oldest six go");
    assert_eq!((h.cut_lines, h.newer_lines), (6, 1));
    let all = super::super::live_history::minutes_from_disk(d.path(), &IfaceFilter::all(), 60, 10);
    assert_eq!((all.ifaces["wlo1"].len(), all.cut_lines, all.newer_lines), (10, 0, 1));
}

/// Task 0461: the status gives the canary mark of the last tick and the mark of the open outage
/// alert; a mark that is not healthy has its reason, and no mark is `null` (unknown).
#[tokio::test]
async fn the_status_gives_the_canary_mark_of_the_tick_and_of_the_open_alert() {
    use crate::live::{AlertEntry, AlertKind, AlertWords};
    use crate::model::daily_summary::DailyCanary;
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    let (addr, _stop) = start(live.clone(), d.path().to_path_buf(), None).await;
    let (_, body) = get(addr, "/api/status").await;
    assert_eq!(json(&body)["canary"], serde_json::Value::Null, "no tick yet: unknown");
    let bad = DailyCanary { healthy: false, reason: Some("host_alert".into()) };
    live.update(|s| {
        s.canary = Some(bad.clone());
        let words = AlertWords { title: "t".into(), body: "b".into() };
        let at = chrono::Utc::now();
        s.push_alert(AlertEntry {
            at,
            kind: AlertKind::Network,
            verdict: crate::model::Verdict::WifiProblem,
            en: words.clone(),
            uk: words,
            canary: Some(bad),
        });
    });
    let v = json(&get(addr, "/api/status").await.1);
    let want = serde_json::json!({"healthy": false, "reason": "host_alert"});
    assert_eq!((&v["canary"], &v["outage_alert"]["canary"]), (&want, &want), "{v}");
}

/// Task 0486 r2 (f3, f4) and r3 (f1): a guest gets no ISP hop, SSID, BSSID, router model or DNS
/// server from `/api/status` and `/api/scan`, also not from `session.network`; the owner gets each.
#[tokio::test]
async fn a_guest_gets_no_isp_hop_network_name_router_model_or_dns_server() {
    use crate::Role;
    use crate::api::live::{scan, status};
    use crate::live::IfaceLive;
    use crate::model::{IfaceRole, ProbeResult, RouterSample, ScanBss, ScanReport, WifiStation};
    use axum::extract::{Extension, State};
    const ISP: [u8; 4] = [203, 0, 113, 77];
    const DNS: [u8; 4] = [149, 112, 112, 112];
    const MODEL: &str = "RT-PLANTED-9";
    const SSID: &str = "planted-ssid";
    const BSSID: &str = "02:00:00:00:00:aa";
    const NEAR_SSID: &str = "planted-neighbour";
    const NEAR_BSSID: &str = "02:00:00:00:00:bb";
    const NET_GW: [u8; 4] = [10, 77, 0, 1];
    const NET_GW_MAC: &str = "02:00:00:00:00:cc";
    const NET_BSSID: &str = "02:00:00:00:00:dd";
    const NET_ISP: [u8; 4] = [198, 51, 100, 9];
    let live = Live::new();
    live.update(|s| {
        let network = crate::model::NetworkFingerprint {
            gateway_ip: Some(NET_GW.into()),
            gateway_mac: Some(NET_GW_MAC.into()),
            subnet: None,
            bssids: vec![NET_BSSID.into()],
            isp_hop: Some(NET_ISP.into()),
        };
        s.session = Some(SessionMeta { network: Some(network), ..meta_at("cur", None, chrono::Utc::now()) });
        s.isp_hop = Some(ISP.into());
        s.router = Some(RouterSample { model: Some(MODEL.into()), ..Default::default() });
        let mut last = crate::demo::sample("wlo1", IfaceRole::Wifi);
        last.dns = Some(ProbeResult::ok(5.0).from_server(DNS.into()));
        let wifi = WifiStation { iface: "wlo1".into(), ssid: Some(SSID.into()), bssid: Some(BSSID.into()), ..Default::default() };
        s.ifaces.insert("wlo1".into(), IfaceLive { name: "wlo1".into(), last: Some(last), wifi: Some(wifi), ..Default::default() });
        let near = ScanBss { bssid: NEAR_BSSID.into(), ssid: Some(NEAR_SSID.into()), freq_mhz: 2412, ..Default::default() };
        s.last_scan.insert("wlo1".into(), ScanReport { iface: "wlo1".into(), bss: vec![near], fresh: true, reason: None });
    });
    let d = tempfile::tempdir().unwrap();
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let st = crate::AppState::new(live, d.path().to_path_buf(), None, Some("t".into()), None, Default::default(), rx);
    let text = |r: axum::response::Response| async {
        String::from_utf8(axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap()
    };
    let addr = |a: [u8; 4]| std::net::Ipv4Addr::from(a).to_string();
    let hidden = [
        addr(ISP),
        addr(DNS),
        MODEL.into(),
        SSID.into(),
        BSSID.into(),
        NEAR_SSID.into(),
        NEAR_BSSID.into(),
        addr(NET_GW),
        NET_GW_MAC.into(),
        NET_BSSID.into(),
        addr(NET_ISP),
    ];
    for role in [Role::Owner, Role::View] {
        let body =
            text(status(State(st.clone()), Extension(role)).await).await + &text(scan(State(st.clone()), Extension(role)).await).await;
        assert!(body.contains("wlo1") && body.contains("2412"), "{role:?}: the rest stays: {body}");
        for h in &hidden {
            assert_eq!(body.contains(h.as_str()), role.owner(), "{role:?} and {h}: {body}");
        }
    }
}

/// Opens `GET /api/live` with the header `extra` and reads the head. Returns the status and the
/// open connection: the slot stays taken while the caller keeps it.
async fn open_live(addr: std::net::SocketAddr, extra: &str) -> (u16, TcpStream) {
    let mut s = TcpStream::connect(addr).await.unwrap();
    s.write_all(format!("GET /api/live HTTP/1.1\r\nHost: {addr}\r\n{extra}\r\n\r\n").as_bytes()).await.unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut b = [0u8; 1];
        let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut b)).await.unwrap().unwrap();
        assert_eq!(n, 1, "the connection closed in the head: {}", String::from_utf8_lossy(&head));
        head.push(b[0]);
    }
    let code = String::from_utf8_lossy(&head).split(' ').nth(1).unwrap().parse().unwrap();
    (code, s)
}

/// Release security review should 6: readers that are not the owner never take the last live
/// slots. 16 guest streams: 12 open, 4 are refused, and the owner still opens a stream; the owner
/// can use every slot that is left. A guest who leaves frees its slot.
#[tokio::test]
async fn guests_leave_live_slots_for_the_owner() {
    use crate::guest_tests::{cookie, guest, start_with};
    let dir = tempfile::tempdir().unwrap();
    let live = Live::new();
    let (addr, _) = start_with(dir.path(), false, live.clone()).await;
    let gc = cookie(&guest(addr, "guest-k7mq").await);
    let mut held = Vec::new();
    let mut guest_codes = Vec::new();
    for _ in 0..16 {
        let (code, s) = open_live(addr, &gc).await;
        guest_codes.push(code);
        held.push(s);
    }
    let (owner, s) = open_live(addr, AUTH).await;
    held.push(s);
    assert_eq!(owner, 200, "16 guest streams took the slot of the owner; guests: {guest_codes:?}");
    let want: Vec<u16> = [200; 12].into_iter().chain([503; 4]).collect();
    assert_eq!(guest_codes, want);
    // 12 guests and the owner hold 13 of 16 slots: the owner opens 3 more, then the total limit holds.
    let mut owner_codes = Vec::new();
    for _ in 0..4 {
        let (code, s) = open_live(addr, AUTH).await;
        owner_codes.push(code);
        held.push(s);
    }
    assert_eq!(owner_codes, [200, 200, 200, 503]);
    // Task 0493 r1 f9: a guest who leaves frees its guest slot; the server sees it at its next write.
    drop(held.remove(0));
    let mut every = tokio::time::interval(Duration::from_millis(50));
    let free = async {
        loop {
            every.tick().await;
            let _ = live.feed.send(Arc::new(note_env(1, "wake")));
            let (code, s) = open_live(addr, &gc).await;
            if code == 200 {
                return s;
            }
        }
    };
    let _again = tokio::time::timeout(Duration::from_secs(10), free).await.expect("the slot of the guest that left is not free");
}

/// One scan record of `bss` (name, channel, signal) at `mins` minutes ago, as the store writes it.
fn scan_env(seq: u64, mins: i64, bss: &[(&str, u32, f64)]) -> Envelope {
    use crate::model::{ScanBss, ScanReport};
    let bss = bss
        .iter()
        .map(|&(id, ch, dbm)| ScanBss {
            bssid: format!("02:00:00:00:00:{id}"),
            channel: Some(ch),
            signal_dbm: Some(dbm),
            // Task 0557: bb announces no clients and an idle channel; the others announce nothing.
            bss_load_stations: (id == "bb").then_some(0),
            bss_load_util_255: (id == "bb").then_some(0),
            ..Default::default()
        })
        .collect();
    let rec = Record::Scan(ScanReport { iface: "wlo1".into(), bss, fresh: true, reason: None });
    Envelope { v: 1, run: "r".into(), seq, ts: chrono::Utc::now() - chrono::TimeDelta::minutes(mins), mono_ns: 0, rec }
}

/// Task 0515: `/api/scan` lists every network of the last scans, not only the last one. Three scans
/// each miss a different network: the list is the union, a network that is not in the last scan is
/// marked with the age of its last sighting, and the same BSSID takes its newest channel.
#[tokio::test]
async fn the_scan_list_is_the_union_of_the_last_scans_and_marks_the_networks_missing_now() {
    use crate::Role;
    use crate::api::live::scan;
    use crate::store::Sink;
    use axum::extract::{Extension, State};
    let live = Live::new();
    // aa is our own AP; bb, cc and dd each miss one scan; cc moves from channel 6 to channel 11.
    let mut scans = [
        scan_env(1, 30, &[("aa", 36, -40.0), ("bb", 1, -60.0), ("cc", 6, -70.0)]),
        scan_env(2, 20, &[("aa", 36, -41.0), ("cc", 6, -71.0), ("dd", 44, -80.0)]),
        scan_env(3, 10, &[("bb", 1, -62.0), ("cc", 11, -72.0), ("dd", 44, -82.0)]),
    ];
    // Task 0558: the last scan is an extra one.
    if let Record::Scan(rep) = &mut scans[2].rec {
        rep.reason = Some(crate::model::ScanReport::BUSY_CHANNEL.into());
    }
    for env in scans {
        let Record::Scan(rep) = &env.rec else { unreachable!() };
        let rep = rep.clone();
        live.update(|s| {
            s.last_scan.insert("wlo1".into(), rep);
        });
        live.written(Arc::new(env));
    }
    let d = tempfile::tempdir().unwrap();
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let st = crate::AppState::new(live, d.path().to_path_buf(), None, Some("t".into()), None, Default::default(), rx);
    let body = axum::body::to_bytes(scan(State(st), Extension(Role::Owner)).await.into_body(), usize::MAX).await.unwrap();
    let v = json(core::str::from_utf8(&body).unwrap());
    let entry = &v["scan"]["wlo1"];
    assert_eq!(entry["report"]["reason"], "busy_channel", "why the last scan ran");
    let rows: Vec<(String, u64, bool, i64)> = entry["report"]["bss"]
        .as_array()
        .unwrap()
        .iter()
        .zip(entry["sightings"].as_array().unwrap_or(&Vec::new()).iter().chain(std::iter::repeat(&serde_json::Value::Null)))
        .map(|(b, s)| {
            (
                b["bssid"].as_str().unwrap()[15..].to_string(),
                b["channel"].as_u64().unwrap(),
                s["in_last"].as_bool().unwrap_or(true),
                s["age_s"].as_i64().unwrap_or(-1),
            )
        })
        .collect();
    let near = |age: i64, want: i64| (age - want).abs() <= 5;
    let mut by: Vec<_> = rows.iter().map(|r| (r.0.as_str(), r.1, r.2)).collect();
    by.sort();
    assert_eq!(
        by,
        [("aa", 36, false), ("bb", 1, true), ("cc", 11, true), ("dd", 44, true)],
        "the union of the last scans, the newest values, and aa marked as missing now: {v}"
    );
    let age = |id: &str| rows.iter().find(|r| r.0 == id).map(|r| r.3).unwrap();
    for b in entry["report"]["bss"].as_array().unwrap() {
        let want = b["bssid"].as_str().unwrap().ends_with("bb").then(|| serde_json::json!(0));
        assert_eq!((b.get("bss_load_stations"), b.get("bss_load_util_255")), (want.as_ref(), want.as_ref()), "0 is not absent: {b}");
    }
    assert!(near(age("aa"), 20 * 60) && near(age("bb"), 10 * 60), "ages are the time since the last sighting: {rows:?}");
}
