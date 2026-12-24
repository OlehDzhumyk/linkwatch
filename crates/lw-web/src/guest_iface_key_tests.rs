//! Task 0527 (review 0518 r1 f1, f2): a guest reads a path named by its MAC (`wlx<MAC>`) under its
//! alias, also as a key: in `/api/status`, `/api/minutes`, `/api/scan`, `/api/events`, the live
//! feed and the maps of `summary.json`. The owner reads the name as it is. The table of the alias
//! itself is `lw_model::mask_text`; these rows pin that every route uses it. Task 0528 (review 0527
//! r1 f1, f2, f3): also `/api/stats`, `/api/speed`, `?iface=` and the events of a session.

use super::guest_tests::{cookie, get, guest, start_with};
use super::test_util::{AUTH, guest_target, json, meta_at};
use super::*;
use crate::live::{IfaceLive, MinuteBucket};
use crate::model::{Envelope, EventKind, IfaceRole, Record, ScanBss, ScanReport};
use serde_json::{Value, json as j};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// An adapter named by its MAC (systemd `NamePolicy=mac`), and a second one of the same kind.
const WLX: &str = "wlx00c0ca123456";
const WLX2: &str = "wlx00c0ca654321";
/// The MAC part of both names: no reader but the owner may see it.
const MAC_PARTS: [&str; 2] = ["00c0ca123456", "00c0ca654321"];
const ALIAS: &str = "wifi-usb";

/// The keys of the object `v`, sorted.
fn keys(v: &Value) -> Vec<&str> {
    v.as_object().map(|m| m.keys().map(String::as_str).collect()).unwrap_or_default()
}

/// A guest body holds no part of an adapter name that is made from a MAC; the owner body holds `WLX`.
fn assert_alias_for_guest(target: &str, owner: &str, seen: &str) {
    assert!(owner.contains(WLX), "{target}: the owner lost the name: {owner}");
    let leaked: Vec<_> = MAC_PARTS.iter().chain(&["wlx"]).filter(|p| seen.contains(**p)).collect();
    assert!(leaked.is_empty(), "{target}: a guest got {leaked:?}: {seen}");
    assert!(seen.contains(ALIAS), "{target}: the guest lost the path: {seen}");
}

/// The sessions of [`summary_session`] by the ids that a guest has for them (task 0840).
const IDS: [(&str, &str); 2] = [("sessions/two/", "sessions/20260115T100000Z/"), ("dongle", "20260115T100000Z")];

/// `target` for the owner and for the guest `gc`; both answer 200. Gives (owner body, guest body).
async fn both(addr: SocketAddr, gc: &str, target: &str) -> (String, String) {
    let (c, owner) = get(addr, target, AUTH).await;
    assert_eq!(c, 200, "{target}: {owner}");
    let (c, seen) = get(addr, &guest_target(target, &IDS), gc).await;
    assert_eq!(c, 200, "{target}: {seen}");
    (owner, seen)
}

fn wlx_sample(name: &str) -> crate::model::Sample {
    crate::demo::sample(name, IfaceRole::Wifi)
}

/// A live state with the paths `WLX` and `wlo1`, one minute bucket each, and a scan of `WLX`.
fn live_with_wlx() -> Live {
    let live = Live::new();
    live.update(|s| {
        for name in [WLX, "wlo1"] {
            let wifi = crate::model::WifiStation { iface: name.into(), ..Default::default() };
            let minutes = std::iter::once(MinuteBucket { t: chrono::Utc::now(), ticks: 60, ..Default::default() }).collect();
            let path = IfaceLive { name: name.into(), last: Some(wlx_sample(name)), wifi: Some(wifi), minutes, ..Default::default() };
            s.ifaces.insert(name.into(), path);
        }
        let near = ScanBss { bssid: "02:00:00:00:00:bb".into(), freq_mhz: 2412, ..Default::default() };
        s.last_scan.insert(WLX.into(), ScanReport { iface: WLX.into(), bss: vec![near], fresh: true, reason: None });
        let roam = EventKind::Roam { iface: WLX.into(), from_bssid: None, to_bssid: None, not_before: None };
        let env = Envelope { v: 1, run: "r".into(), seq: 1, ts: chrono::Utc::now(), mono_ns: 0, rec: Record::Event(roam) };
        s.events.push_back(env);
    });
    live
}

async fn server_with_wlx() -> (tempfile::TempDir, SocketAddr, Live, String) {
    let dir = tempfile::tempdir().unwrap();
    let live = live_with_wlx();
    let (addr, _) = start_with(dir.path(), false, live.clone()).await;
    let gc = cookie(&guest(addr, "guest-k3y5").await);
    (dir, addr, live, gc)
}

#[tokio::test]
async fn a_guest_gets_the_alias_as_the_path_key_of_the_status() {
    let (_d, addr, _, gc) = server_with_wlx().await;
    let (owner, seen) = both(addr, &gc, "/api/status").await;
    assert_alias_for_guest("/api/status", &owner, &seen);
    assert_eq!(keys(&json(&owner)["ifaces"]), ["wlo1", WLX], "the owner view changed: {owner}");
    let v = json(&seen);
    assert_eq!(keys(&v["ifaces"]), ["wifi-usb", "wlo1"], "{seen}");
    assert_eq!(v["ifaces"][ALIAS]["name"], ALIAS, "the name inside the path: {seen}");
    assert_eq!(v["ifaces"][ALIAS]["last"]["iface"], ALIAS, "the iface of the last sample: {seen}");
}

#[tokio::test]
async fn a_guest_gets_the_alias_as_the_path_key_of_the_minutes() {
    let (_d, addr, _, gc) = server_with_wlx().await;
    let (owner, seen) = both(addr, &gc, "/api/minutes").await;
    assert_alias_for_guest("/api/minutes", &owner, &seen);
    assert_eq!(keys(&json(&owner)["ifaces"]), ["wlo1", WLX], "the owner view changed: {owner}");
    let v = json(&seen);
    assert_eq!(keys(&v["ifaces"]), ["wifi-usb", "wlo1"], "{seen}");
    assert_eq!(v["ifaces"][ALIAS][0]["ticks"], 60, "the buckets stay under the alias: {seen}");
}

#[tokio::test]
async fn a_guest_gets_the_alias_in_the_scan_and_the_events() {
    let (_d, addr, _, gc) = server_with_wlx().await;
    let (owner, seen) = both(addr, &gc, "/api/scan").await;
    assert_alias_for_guest("/api/scan", &owner, &seen);
    assert_eq!(keys(&json(&seen)["scan"]), [ALIAS], "{seen}");
    let (owner, seen) = both(addr, &gc, "/api/events").await;
    assert_alias_for_guest("/api/events", &owner, &seen);
    assert!(seen.contains("roam"), "the event stays: {seen}");
}

/// The first `data:` line of the live feed of a reader with `auth` that holds `marker`, after a
/// sample of the path `WLX` goes on the feed.
async fn first_live_data(addr: SocketAddr, auth: &str, live: &Live, marker: &str) -> String {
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
            let rec = Record::Sample(wlx_sample(WLX));
            let _ = live.feed.send(Arc::new(Envelope { v: 1, run: "r".into(), seq: 9, ts: chrono::Utc::now(), mono_ns: 0, rec }));
        }
        if let Some(line) = text.lines().find(|l| l.starts_with("data:") && l.contains(marker)) {
            return line.to_string();
        }
    }
}

#[tokio::test]
async fn a_guest_gets_the_alias_in_the_live_feed() {
    let (_d, addr, live, gc) = server_with_wlx().await;
    let owner = first_live_data(addr, AUTH, &live, "\"type\":\"sample\"").await;
    assert!(owner.contains(WLX), "the owner view changed: {owner}");
    let seen = first_live_data(addr, &gc, &live, "\"type\":\"sample\"").await;
    assert_alias_for_guest("/api/live", &owner, &seen);
}

/// A stopped session `id` of ten minutes (the list leaves out a tiny one) with the `summary.json` `summary`.
fn summary_session(data_dir: &std::path::Path, id: &str, summary: &Value) {
    let dir = data_dir.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let meta = meta_at(id, None, "2026-01-15T10:00:00Z".parse().unwrap());
    std::fs::write(dir.join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();
    std::fs::write(dir.join("heartbeat"), r#"{"ts":"2026-01-15T10:09:59Z","boot_id":"b","mono_ns":0}"#).unwrap();
    std::fs::write(dir.join("summary.json"), summary.to_string()).unwrap();
}

/// The maps of `summary.json` that `lw-run` keys by the path.
fn path_maps() -> Value {
    j!({
        "v": 1, "verdict": "all_ok",
        "state_seconds": { WLX: { "ok": 90.0 }, "wlo1": { "ok": 80.0 }, "203.0.113.9": { "ok": 1.0 } },
        "transitions": { WLX: 4, "wlo1": 2 },
        "no_link_s": { WLX: 12.5, "eth0": 0.0 },
    })
}

#[tokio::test]
async fn a_guest_keeps_the_entry_of_a_mac_form_path_in_the_summary_maps() {
    let dir = tempfile::tempdir().unwrap();
    summary_session(dir.path(), "dongle", &path_maps());
    let (addr, _) = start_with(dir.path(), false, Live::new()).await;
    let gc = cookie(&guest(addr, "guest-sum1").await);
    let (owner, seen) = both(addr, &gc, "/api/sessions/dongle/summary").await;
    let o = json(&owner);
    assert_eq!(keys(&o["state_seconds"]), ["203.0.113.9", "wlo1", WLX], "the owner view changed: {owner}");
    assert_eq!(keys(&o["no_link_s"]), ["eth0", WLX], "the owner view changed: {owner}");
    let v = json(&seen);
    // The entry of the address key goes (it names a network); the others stay, the MAC-form one by its alias.
    assert_eq!(v["state_seconds"], j!({ ALIAS: { "ok": 90.0 }, "wlo1": { "ok": 80.0 } }), "{seen}");
    assert_eq!(v["transitions"], j!({ ALIAS: 4, "wlo1": 2 }), "{seen}");
    assert_eq!(v["no_link_s"], j!({ ALIAS: 12.5, "eth0": 0.0 }), "{seen}");
    assert!(!seen.contains("wlx") && !seen.contains(MAC_PARTS[0]), "{seen}");
}

#[tokio::test]
async fn a_guest_keeps_the_entry_of_a_mac_form_path_in_the_session_list() {
    let dir = tempfile::tempdir().unwrap();
    summary_session(dir.path(), "dongle", &path_maps());
    let (addr, _) = start_with(dir.path(), false, Live::new()).await;
    let gc = cookie(&guest(addr, "guest-sum2").await);
    let (owner, seen) = both(addr, &gc, "/api/sessions").await;
    assert!(owner.contains(WLX), "the owner view changed: {owner}");
    let v = json(&seen);
    let row = v["sessions"].as_array().and_then(|r| r.iter().find(|s| s["id"] == "20260115T100000Z")).cloned().unwrap_or_default();
    assert_eq!(row["summary"]["transitions"], j!({ ALIAS: 4, "wlo1": 2 }), "{seen}");
    assert!(!seen.contains("wlx"), "{seen}");
}

/// Hard case: two adapters of one kind share their alias (the pack does the same: no MAC part
/// stays to tell them apart). The map keeps one entry, the first by name, not a random one.
#[tokio::test]
async fn two_adapters_of_one_kind_keep_one_entry_under_the_shared_alias() {
    let dir = tempfile::tempdir().unwrap();
    summary_session(dir.path(), "two", &j!({ "v": 1, "transitions": { WLX2: 7, WLX: 4, "wlo1": 2 } }));
    let (addr, _) = start_with(dir.path(), false, Live::new()).await;
    let gc = cookie(&guest(addr, "guest-sum3").await);
    let (owner, seen) = both(addr, &gc, "/api/sessions/two/summary").await;
    assert_eq!(keys(&json(&owner)["transitions"]), ["wlo1", WLX, WLX2], "the owner view changed: {owner}");
    assert_eq!(json(&seen)["transitions"], j!({ ALIAS: 4, "wlo1": 2 }), "{seen}");
}

// ---------- task 0528 (review 0527 r1 f1, f2, f3): stats, speed, `?iface=`, session events ----------

/// The paths in `v["paths"]`-like arrays: the `iface` field of each row, in order.
fn ifaces_of(rows: &Value) -> Vec<&str> {
    rows.as_array().map(|r| r.iter().filter_map(|x| x["iface"].as_str()).collect()).unwrap_or_default()
}

/// A stopped session `id` with the summaries of 2026-01-14 and 2026-01-15: the paths `WLX` and
/// `wlo1` (more bad seconds on the second day, so the change against the day before has both) and
/// one outage on `WLX`.
fn stats_session(data_dir: &std::path::Path, id: &str) {
    use crate::model::daily_summary::{DAILY_SCHEMA_VERSION, DailyBlame, DailyHour, DailyOutage, DailyPath, DailySummary, DailyTrust};
    summary_session(data_dir, id, &j!({ "v": 1 }));
    let path = |iface: &str, bad_s: f64| DailyPath {
        iface: iface.into(),
        measured_s: 86_400.0,
        bad_s,
        outages: 1,
        longest_s: bad_s,
        no_link_s: None,
        no_result_s: None,
        observer_s: None,
    };
    for (day, bad_s) in [("2026-01-14", 864.0), ("2026-01-15", 1728.0)] {
        let day: chrono::NaiveDate = day.parse().unwrap();
        let start = chrono::DateTime::from_naive_utc_and_offset(day.and_hms_opt(10, 0, 0).unwrap(), chrono::Utc);
        let outage = DailyOutage {
            start,
            end: start + chrono::TimeDelta::seconds(bad_s as i64),
            kind: "network".into(),
            verdict: crate::model::Verdict::WifiProblem,
            attribution: "network".into(),
            confidence: "high".into(),
            paths: vec![WLX.into()],
            cut_at_start: false,
            cut_at_end: false,
            canary: None,
            blinds: Vec::new(),
        };
        let s = DailySummary {
            v: DAILY_SCHEMA_VERSION,
            day,
            session: id.into(),
            generator: "test".into(),
            complete: true,
            paths: vec![path(WLX, bad_s), path("wlo1", 0.0)],
            outages: vec![outage],
            outages_more: 0,
            blame: DailyBlame { network_s: bad_s, ..Default::default() },
            worst_hours: vec![DailyHour { hour: 10, bad_s }],
            trust: DailyTrust::default(),
            monitor_gaps_s: 0,
            readiness: None,
        };
        crate::session::daily::write(&data_dir.join(id), &s).unwrap();
    }
}

#[tokio::test]
async fn a_guest_gets_the_alias_in_the_stats() {
    let dir = tempfile::tempdir().unwrap();
    stats_session(dir.path(), "dongle");
    let (addr, _) = start_with(dir.path(), false, Live::new()).await;
    let gc = cookie(&guest(addr, "guest-st01").await);
    let (owner, seen) = both(addr, &gc, "/api/stats?period=day&end=2026-01-15").await;
    assert_alias_for_guest("/api/stats", &owner, &seen);
    let (o, v) = (json(&owner), json(&seen));
    assert_eq!(ifaces_of(&o["paths"]), ["wlo1", WLX], "the owner view changed: {owner}");
    assert_eq!(ifaces_of(&v["paths"]), ["wlo1", ALIAS], "StatsPath.iface: {seen}");
    assert_eq!(ifaces_of(&v["change"]["paths"]), ["wlo1", ALIAS], "StatsPathChange.iface: {seen}");
    assert_eq!(v["outages"][0]["paths"], j!([ALIAS]), "StatsOutage.paths: {seen}");
}

#[tokio::test]
async fn a_guest_gets_the_alias_in_the_speed_results() {
    let (_d, addr, live, gc) = server_with_wlx().await;
    live.update(|s| {
        for name in [WLX, "wlo1"] {
            let r =
                crate::model::SpeedResult { iface: name.into(), url: "http://speed.invalid/f".into(), bytes: 1000, ..Default::default() };
            s.speed.push_back((chrono::Utc::now(), r));
        }
    });
    let (owner, seen) = both(addr, &gc, "/api/speed").await;
    assert_alias_for_guest("/api/speed", &owner, &seen);
    let v = json(&seen);
    let names: Vec<_> = v["speed"].as_array().unwrap().iter().filter_map(|r| r["result"]["iface"].as_str()).collect();
    assert_eq!(names, ["wlo1", ALIAS], "{seen}");
}

/// The keys of `ifaces` in the answer of `target` for the reader with `auth`.
async fn iface_keys(addr: SocketAddr, auth: &str, target: &str) -> Vec<String> {
    let (c, body) = get(addr, target, auth).await;
    assert_eq!(c, 200, "{target}: {body}");
    keys(&json(&body)["ifaces"]).into_iter().map(String::from).collect()
}

#[tokio::test]
async fn a_guest_filters_the_minutes_by_the_alias_and_a_raw_name_matches_nothing() {
    let (_d, addr, _, gc) = server_with_wlx().await;
    assert_eq!(iface_keys(addr, &gc, &format!("/api/minutes?iface={ALIAS}")).await, [ALIAS]);
    assert_eq!(iface_keys(addr, &gc, "/api/minutes?iface=wlo1").await, ["wlo1"], "a plain name stays");
    let raw = iface_keys(addr, &gc, &format!("/api/minutes?iface={WLX}")).await;
    assert!(raw.is_empty(), "a guest must not match a raw MAC-form name (a yes/no oracle): {raw:?}");
    // The owner reads the names as they are: the raw name works, the alias is no name.
    assert_eq!(iface_keys(addr, AUTH, &format!("/api/minutes?iface={WLX}")).await, [WLX]);
    assert!(iface_keys(addr, AUTH, &format!("/api/minutes?iface={ALIAS}")).await.is_empty());
}

/// A stopped session `id` whose newest day holds `lines` in the stream `stream`.
fn stream_session(data_dir: &std::path::Path, id: &str, stream: crate::model::Stream, lines: &[Envelope]) {
    summary_session(data_dir, id, &j!({ "v": 1 }));
    let day = chrono::Utc::now().date_naive();
    let text: String = lines.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
    std::fs::write(data_dir.join(id).join(crate::store::stream_file_name(stream, day)), text).unwrap();
}

fn record(seq: u64, rec: Record) -> Envelope {
    Envelope { v: 1, run: "r".into(), seq, ts: chrono::Utc::now(), mono_ns: 0, rec }
}

#[tokio::test]
async fn a_guest_filters_the_minutes_of_a_session_by_the_alias() {
    let dir = tempfile::tempdir().unwrap();
    let lines: Vec<_> = [WLX, "wlo1"].iter().enumerate().map(|(i, n)| record(i as u64 + 1, Record::Sample(wlx_sample(n)))).collect();
    stream_session(dir.path(), "dongle", crate::model::Stream::Samples, &lines);
    let (addr, _) = start_with(dir.path(), false, Live::new()).await;
    let gc = cookie(&guest(addr, "guest-mn01").await);
    let by = |q: &str| format!("/api/minutes?session=dongle&{q}");
    let as_guest = |q: &str| guest_target(&by(q), &IDS);
    assert_eq!(iface_keys(addr, &gc, &as_guest(&format!("iface={ALIAS}"))).await, [ALIAS]);
    assert!(iface_keys(addr, &gc, &as_guest(&format!("iface={WLX}"))).await.is_empty(), "a raw name matches nothing for a guest");
    assert_eq!(iface_keys(addr, AUTH, &by(&format!("iface={WLX}"))).await, [WLX], "the owner view changed");
}

#[tokio::test]
async fn a_guest_gets_the_alias_in_the_events_of_a_session() {
    let dir = tempfile::tempdir().unwrap();
    let roam = EventKind::Roam { iface: WLX.into(), from_bssid: None, to_bssid: None, not_before: None };
    stream_session(dir.path(), "dongle", crate::model::Stream::Events, &[record(1, Record::Event(roam))]);
    let (addr, _) = start_with(dir.path(), false, Live::new()).await;
    let gc = cookie(&guest(addr, "guest-ev01").await);
    let (owner, seen) = both(addr, &gc, "/api/sessions/dongle/events").await;
    assert_alias_for_guest("/api/sessions/dongle/events", &owner, &seen);
    assert!(seen.contains("roam"), "the event stays: {seen}");
}
