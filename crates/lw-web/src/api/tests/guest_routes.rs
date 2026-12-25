//! Task 0540: every JSON route that a guest may call, over one fixture that holds each kind of
//! private value (an IPv4 address, a gateway, a MAC, a BSSID, an SSID, an IPv6 address with a zone,
//! a MAC-form interface name, a street address and a note of the site file) and, since task 0840, the
//! name of each kind of place, a session label and the point in a session id. No guest answer (head
//! and body) holds one of them; the owner body of each route still holds the values of its row. A route that is
//! added to the route table fails [`every_route_of_the_table_is_listed`] until it gets a row here.
//!
//! The requests go to the API routes with the role set as the guard sets it (`Extension<Role>`):
//! the guard itself and its refusals are tested in `guest_tests`.

use crate::caller::Caller;
use crate::live::{IfaceLive, Live, MinuteBucket};
use crate::model::{
    EventKind, HomePath, HostAlertKind, HostSample, IfaceRole, Link6, LinkState, Mark, MarkSource, MultiResult, NetworkFingerprint,
    PathState, PathTarget, PathTrace, ProbeResult, Record, Sample, ScanBss, ScanReport, SessionMeta, SpeedResult, TraceStop, TraceTrigger,
    WifiPassword, WifiStation,
};
use crate::start_check::{CheckLevel, CheckRun, LineLevel, StartCheck, StartCheckFeed, StartCheckItem, StartCheckLine, StartCheckPhase};
use crate::store::synth::{self, SynthSession};
use crate::{AppState, Peer, Role, WebRouterOpts};
use axum::Extension;
use chrono::{DateTime, TimeZone, Utc};
use futures::StreamExt;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tower_service::Service;

const WLX: &str = "wlx00c0ca123456";
const MAC_PART: &str = "00c0ca123456";
const IPV4: &str = "203.0.113.77";
const GATEWAY: &str = "203.0.113.254";
const TARGET: &str = "198.51.100.33";
const V6: &str = "2001:db8:5::77";
const V6_ZONE: &str = "fe80::a1b2%wlx00c0ca123456";
const MAC: &str = "02:00:5e:a1:b2:c3";
const BSSID: &str = "02:00:5e:d4:e5:f6";
const SSID: &str = "PlantedNet-7";
const ADDRESS: &str = "12 Planted Lane";
const SITE_NOTE: &str = "PLANTED-SITE-NOTE";
const KEY: &str = "outage-20260301T120000Z";

/// The point of `past` and `past2`, and the point of the running session. Each part is a marker of
/// [`PRIVATE`] that occurs nowhere else; the names of [`site`] start with the marker of their id.
const POINT: &str = "Qhouse/Qflat/Qroom";
const LIVE_POINT: &str = "Qhouse/Qflat/Qspot";
/// A point that the site file does not know.
const FREE_POINT: &str = "Qfree nook";
/// The part of [`LABEL`] that is a marker.
const LABEL_MARK: &str = "Qlabel";
const LABEL: &str = "Qlabel evening";
/// The stored ids: two sessions of one time stamp at one point, one at [`FREE_POINT`], the running one.
pub(super) const PAST: &str = "20260301T120000Z_Qhouse_Qflat_Qroom";
pub(super) const PAST2: &str = "20260301T120000Z_Qhouse_Qflat_Qroom-2";
pub(super) const FREE: &str = "20260301T130000Z_Qfree_nook";
const CUR: &str = "20260301T140000Z_Qhouse_Qflat_Qspot";
/// A session that the retention deleted: no answer can look it up.
const GONE: &str = "20260201T080000Z_Qhouse_Qflat_Qspot";

/// What no guest answer may hold, in any form that a guest copy leaves.
const PRIVATE: [&str; 22] = [
    IPV4,
    GATEWAY,
    TARGET,
    V6,
    "fe80::a1b2",
    MAC,
    BSSID,
    SSID,
    MAC_PART,
    "wlx",
    ADDRESS,
    SITE_NOTE,
    "Qhouse",
    "Qflat",
    "Qroom",
    "Qspot",
    "Qtype",
    "Qbath",
    "Qdoor",
    "Qplan",
    "Qfree",
    LABEL_MARK,
];

/// The routes that ask a reader without a credential to sign in.
const SIGN_IN: [&str; 1] = ["/api/home"];

/// `target` as the owner (`{past}` is the stored id) or a guest asks it: a guest has its own ids.
/// [`a_guest_opens_each_session_of_its_list`] proves that these are the ids of the list.
pub(super) async fn target_for(state: &AppState, target: &str, role: Role) -> String {
    let reader = crate::api::guest_names::Reader::of(state, role).await;
    [("{past2}", PAST2), ("{past}", PAST), ("{free}", FREE)]
        .into_iter()
        .fold(target.to_string(), |t, (name, id)| t.replace(name, &reader.session_id(id)))
}

/// How the test calls a route.
enum Call {
    /// A GET as the owner and as each guest role: all get the status code; the guest answer holds nothing
    /// of [`PRIVATE`]; the owner body holds each value of the list (review 0540 f4: an error body
    /// of both would pass the leak check).
    Get(&'static str, u16, &'static [&'static str]),
    /// The live feed (server-sent events): the same check on the events that the feed sends.
    Feed(&'static [&'static str]),
    /// Not a GET (the guard refuses every other method of a guest), or a GET only the owner may
    /// call (`/api/pair`, `/api/credentials`: the guard refuses a guest, `guest_tests`).
    Refused,
    /// A route of the root router outside `/api` (review 0545 f7): a file of the UI or the sign-in
    /// and pairing pages. A GET with no credential through the whole router (the guard too): the
    /// body holds nothing of [`PRIVATE`].
    Page(&'static str),
}

/// `/api/router/audit` without the feature answers 404 (`router_audit_off`).
const ROUTER_AUDIT: u16 = if cfg!(feature = "router-audit") { 200 } else { 404 };

/// Every route of the table (the root router of `lib.rs` and the routers it merges, `api/mod.rs`
/// too) and how this test calls it.
const ROUTES: &[(&str, Call)] = &[
    ("/", Call::Page("/")),
    ("/index.html", Call::Page("/index.html")),
    ("/js/{name}", Call::Page("/js/format.js")),
    ("/style.css", Call::Page("/style.css")),
    ("/signin", Call::Page("/signin")),
    ("/signin.css", Call::Page("/signin.css")),
    ("/signin.js", Call::Page("/signin.js")),
    ("/signin/pair/status", Call::Page("/signin/pair/status")),
    ("/signin/pair/done", Call::Page("/signin/pair/done")),
    ("/pair", Call::Page("/pair")),
    ("/open", Call::Page("/open?code=abc")),
    ("/api/status", Call::Get("/api/status", 200, &[IPV4, GATEWAY, V6, WLX, SSID, BSSID, MAC, CUR, LIVE_POINT, LABEL])),
    ("/api/limits", Call::Get("/api/limits", 200, &[])),
    ("/api/minutes", Call::Get("/api/minutes", 200, &[WLX])),
    ("/api/minutes", Call::Get("/api/minutes?session={past}", 200, &[WLX])),
    ("/api/events", Call::Get("/api/events", 200, &[IPV4, GATEWAY, TARGET, V6_ZONE, MAC, GONE, PAST, "Qroom", LABEL])),
    ("/api/speed", Call::Get("/api/speed", 200, &[IPV4, WLX])),
    ("/api/scan", Call::Get("/api/scan", 200, &[SSID, BSSID, WLX])),
    (
        "/api/site",
        Call::Get(
            "/api/site",
            200,
            &[ADDRESS, MAC, BSSID, SITE_NOTE, POINT, LIVE_POINT, "Qhouse name", "Qroom name", "Qtype", "Qbath", "Qdoor"],
        ),
    ),
    ("/api/sessions", Call::Get("/api/sessions", 200, &[PAST, PAST2, FREE, POINT, FREE_POINT, LABEL])),
    ("/api/report", Call::Get("/api/report?session={past}", 200, &[WLX, PAST])),
    ("/api/report", Call::Get("/api/report?session={past2}", 200, &[WLX, PAST2])),
    ("/api/report/export", Call::Get("/api/report/export?session={past}&format=md", 200, &[PAST])),
    ("/api/report/export", Call::Get("/api/report/export?session={past}&format=json", 200, &[PAST])),
    (
        "/api/compare",
        Call::Get("/api/compare?sessions={past},{past2},{free}", 200, &[PAST, POINT, FREE_POINT, "Qhouse/Qflat/Qrouter", LABEL]),
    ),
    ("/api/compare", Call::Get("/api/compare?sessions={past},{free}&format=md", 200, &[POINT, FREE_POINT, LABEL])),
    ("/api/support-report", Call::Get("/api/support-report?sessions={past}&audience=admin&format=json&evidence=1", 200, &[])),
    ("/api/support-report", Call::Get("/api/support-report?sessions={past},{free}&redact=none&format=json", 200, &[LABEL_MARK])),
    ("/api/support-report", Call::Get("/api/support-report?sessions={past}&redact=none&format=md", 200, &[PAST])),
    ("/api/support-report", Call::Get("/api/support-report?sessions={past}&redact=none&format=html", 200, &[PAST])),
    ("/api/support-report", Call::Get("/api/support-report?sessions={past},{past2}&redact=none&format=text", 200, &[])),
    ("/api/sessions/{id}/summary", Call::Get("/api/sessions/{past}/summary", 200, &[TARGET, IPV4, WLX, PAST, POINT, LABEL])),
    ("/api/sessions/{id}/events", Call::Get("/api/sessions/{past}/events", 200, &[IPV4, GATEWAY, TARGET, V6_ZONE, MAC, GONE, PAST])),
    ("/api/sessions/{id}/evidence", Call::Get("/api/sessions/{past}/evidence", 200, &[WLX])),
    ("/api/sessions/{id}/evidence/{key}", Call::Get("/api/sessions/{past}/evidence/outage-20260301T120000Z", 200, &[WLX])),
    ("/api/live", Call::Feed(&[IPV4, TARGET, V6_ZONE, WLX, GONE, PAST, LABEL])),
    ("/api/stats", Call::Get("/api/stats", 200, &[])),
    ("/api/plan", Call::Get("/api/plan", 200, &[POINT, LIVE_POINT, FREE_POINT, "Qhouse name", "Qflat label", "Qplan note", PAST2])),
    ("/api/control", Call::Get("/api/control", 200, &[CUR, POINT, LIVE_POINT, FREE_POINT, LABEL])),
    ("/api/control/session", Call::Refused),
    ("/api/control/cancel", Call::Refused),
    ("/api/advice", Call::Get("/api/advice", 200, &[])),
    ("/api/pair", Call::Refused),
    ("/api/pair/approve", Call::Refused),
    ("/api/pair/match", Call::Refused),
    ("/api/pair/reject", Call::Refused),
    ("/api/credentials", Call::Refused),
    ("/api/credentials/revoke", Call::Refused),
    ("/api/home", Call::Get("/api/home", 200, &[GATEWAY, MAC, SSID, WLX])),
    ("/api/host/link", Call::Refused),
    ("/api/start-check", Call::Refused),
    ("/api/level", Call::Get("/api/level", 200, &[])),
    ("/api/mark", Call::Refused),
    ("/api/marks", Call::Get("/api/marks?session={past}", 200, &[WLX, PAST])),
    ("/api/router/audit", Call::Get("/api/router/audit", ROUTER_AUDIT, &[])),
    ("/api/router/probe", Call::Refused),
    ("/api/router/cve", Call::Refused),
];

/// The paths of the route table: [`route_paths`] from the root router (`lib.rs`) over every source
/// of the crate (review 0545 f7: a route of the root router is read too).
fn table_paths() -> std::collections::BTreeSet<String> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    let mut dirs = vec![src.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let name = path.strip_prefix(&src).unwrap().to_string_lossy().into_owned();
                files.push((name, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let files: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    route_paths(&files, "lib.rs").unwrap_or_else(|e| panic!("the route table cannot be read: {e}"))
}

/// The paths of every `.route(` call in the file `start` and in each file that defines a router
/// that it merges (`.merge(x::name())`: the files with `fn name(`), to any depth. The path may
/// stand on the next line (rustfmt). An error: a merged router that no file defines, a route path
/// that is not a string, or `.nest(` / `.route_service(`, which this reader does not follow.
fn route_paths(files: &[(&str, &str)], start: &str) -> Result<std::collections::BTreeSet<String>, String> {
    let mut paths = std::collections::BTreeSet::new();
    let mut queue = vec![start];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(name) = queue.pop() {
        if !seen.insert(name) {
            continue;
        }
        let text = files.iter().find(|(n, _)| *n == name).ok_or(format!("no file {name}"))?.1;
        if let Some(call) = [".nest(", ".nest_service(", ".route_service("].iter().find(|c| text.contains(**c)) {
            return Err(format!("{name}: `{call}` is not read"));
        }
        for rest in text.split(".route(").skip(1) {
            let path = rest.trim_start().strip_prefix('"').and_then(|r| r.split('"').next());
            paths.insert(path.ok_or(format!("{name}: a route path that is not a string"))?.to_owned());
        }
        for rest in text.split(".merge(").skip(1) {
            let call = rest.split('(').next().unwrap_or_default().trim();
            let func = format!("fn {}(", call.rsplit("::").next().unwrap_or_default());
            let defined: Vec<&str> = files.iter().filter(|(_, t)| t.contains(&func)).map(|(n, _)| *n).collect();
            if defined.is_empty() {
                return Err(format!("{name}: no file defines the merged router `{call}`"));
            }
            queue.extend(defined);
        }
    }
    Ok(paths)
}

#[test]
fn every_route_of_the_table_is_listed() {
    let listed: std::collections::BTreeSet<String> = ROUTES.iter().map(|(p, _)| p.to_string()).collect();
    let table = table_paths();
    let missing: Vec<_> = table.difference(&listed).collect();
    assert!(missing.is_empty(), "a route with no row in ROUTES (decide what a guest may read): {missing:?}");
    let gone: Vec<_> = listed.difference(&table).collect();
    assert!(gone.is_empty(), "a row of ROUTES with no route: {gone:?}");
}

/// Review 0540 f3: a route in a file that the table merges, and a route that rustfmt splits over
/// two lines, are read too; a router the reader cannot follow fails the test.
#[test]
fn the_route_reader_follows_merges_and_split_lines() {
    let table = "Router::new()\n        .route(\"/api/a\", get(a))\n        .route(\n            \"/api/split\",\n            get(b),\n        )\n        .merge(extra::guest_extra_routes())";
    let extra = "pub fn guest_extra_routes() -> Router<AppState> {\n    Router::new().route(\"/api/extra\", get(c))\n}";
    let other = "fn unrelated() { Router::new().route(\"/api/not-merged\", get(d)) }";
    let got = route_paths(&[("mod.rs", table), ("extra.rs", extra), ("other.rs", other)], "mod.rs");
    let want: std::collections::BTreeSet<String> = ["/api/a", "/api/split", "/api/extra"].map(String::from).into();
    assert_eq!(got, Ok(want));
    let lost = "Router::new().merge(gone::lost_routes())";
    assert!(route_paths(&[("mod.rs", lost)], "mod.rs").is_err(), "a merged router that no file defines");
    let nested = "Router::new().nest(\"/api/n\", inner())";
    assert!(route_paths(&[("mod.rs", nested)], "mod.rs").is_err(), "a nested router");
}

// ---------- the fixture ----------

fn t(s: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap() + chrono::TimeDelta::seconds(s)
}

fn link() -> LinkState {
    LinkState {
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(IPV4.parse().unwrap()),
        prefix_len: Some(24),
        gateway: Some(GATEWAY.parse().unwrap()),
        v6: Link6 { ipv6: Some(V6.parse().unwrap()), ipv6_dad_failed: false, gateway6: None },
        ..Default::default()
    }
}

fn sample(bad: bool) -> Sample {
    let mut s = crate::demo::sample(WLX, IfaceRole::Wifi);
    s.link = Some(link());
    s.dns = Some(ProbeResult::ok(5.0).from_server(TARGET.parse().unwrap()));
    if bad {
        (s.state, s.gw, s.net) =
            (PathState::LanDown, Some(ProbeResult::fail("timeout")), MultiResult { ok: 0, of: 3, rtt_ms: None, host_ms: None });
    }
    s
}

fn network() -> NetworkFingerprint {
    NetworkFingerprint {
        gateway_ip: Some(GATEWAY.parse().unwrap()),
        gateway_mac: Some(MAC.into()),
        subnet: Some("203.0.113.0/24".into()),
        bssids: vec![BSSID.into()],
        isp_hop: Some(TARGET.parse().unwrap()),
    }
}

pub(super) fn meta(id: &str) -> SessionMeta {
    let (start, point) = match id {
        FREE => (t(3600), FREE_POINT),
        CUR => (t(7200), LIVE_POINT),
        _ => (t(0), POINT),
    };
    let mut m = synth::meta(id, start);
    m.point = Some(point.into());
    m.label = Some(LABEL.into());
    m.note = Some(format!("measured at {ADDRESS}"));
    m.config = serde_json::json!({ "targets": { "internet": [TARGET] }, "gateway": GATEWAY, "plan": format!("measure {POINT}") });
    m.network = Some(network());
    let gateway_ip = Some(GATEWAY.parse().unwrap());
    m.targets = vec![PathTarget {
        iface: WLX.into(),
        role: IfaceRole::Wifi,
        gateway_ip,
        gateway_mac: Some(MAC.into()),
        subnet: None,
        ssid: Some(SSID.into()),
    }];
    m
}

/// The lines of one second of a session: each record type that holds a private value.
fn records() -> Vec<Record> {
    let trace = PathTrace {
        iface: WLX.into(),
        trigger: TraceTrigger::Incident,
        onset: None,
        state: None,
        target: TARGET.parse().unwrap(),
        stop: TraceStop::Silent,
        duration_ms: 5,
        hops: Vec::new(),
        error: None,
    };
    let speed = SpeedResult {
        iface: WLX.into(),
        url: format!("http://{IPV4}:8080/10MB.bin"),
        bytes: 1000,
        secs: 1.0,
        err: Some(format!("connect {IPV4}:8080 refused")),
        ..Default::default()
    };
    let retention = serde_json::json!({
        "clock": "ok", "age_backlog_days": 0, "deleted": [{ "session": GONE, "day": "2026-02-01", "rule": "age", "bytes": 10 }]
    });
    vec![
        Record::Event(EventKind::LinkChange { iface: WLX.into(), from: LinkState::default(), to: link() }),
        Record::Event(EventKind::PathTrace(trace)),
        Record::Event(EventKind::TaskRestart { task: "probe".into(), error: format!("connect [{V6_ZONE}]:53 refused") }),
        Record::Event(EventKind::TaskRestart { task: "store".into(), error: format!("open {PAST}/events.jsonl: no space") }),
        Record::Event(EventKind::Retention(serde_json::from_value(retention).unwrap())),
        Record::Event(EventKind::NetworkInfo { fingerprint: network() }),
        Record::Event(EventKind::Security {
            detector: "gateway_mac_change".into(),
            severity: "high".into(),
            iface: Some(WLX.into()),
            detail: format!("gateway {GATEWAY} MAC changed to {MAC}"),
        }),
        Record::Event(EventKind::HostAlert {
            alert: HostAlertKind::DriverReset,
            detail: format!("{WLX}: reset by {MAC}, SSID \"{SSID}\", moved from Qroom name to {LIVE_POINT} ({LABEL})"),
            iface: Some(WLX.into()),
            cause: None,
        }),
        Record::Wifi(WifiStation { iface: WLX.into(), ssid: Some(SSID.into()), bssid: Some(BSSID.into()), ..Default::default() }),
        Record::Scan(scan()),
        Record::Host(HostSample { wifi_power_save: [(WLX.to_string(), true)].into(), ..Default::default() }),
        Record::Speed(speed),
    ]
}

fn scan() -> ScanReport {
    let near = ScanBss { bssid: BSSID.into(), ssid: Some(SSID.into()), freq_mhz: 2412, ..Default::default() };
    ScanReport { iface: WLX.into(), bss: vec![near], fresh: true, reason: None }
}

fn envelope(seq: u64, rec: Record) -> crate::model::Envelope {
    crate::model::Envelope { v: 1, run: "r".into(), seq, ts: t(seq as i64), mono_ns: 0, rec }
}

/// The network of the path for home mode (task 0571).
fn home_path() -> HomePath {
    HomePath {
        iface: WLX.into(),
        role: IfaceRole::Wifi,
        ip: Some(IPV4.parse().unwrap()),
        prefix: Some(24),
        gateway_ip: Some(GATEWAY.parse().unwrap()),
        route_gateway_ip: Some(GATEWAY.parse().unwrap()),
        gateway_mac: Some(MAC.into()),
        gateway_permanent: false,
        ssid: Some(SSID.into()),
        bssid: Some(BSSID.into()),
        password: WifiPassword::NotKnown,
    }
}

/// A live state of the running session [`CUR`] with every record of [`records`].
fn live() -> Live {
    let live = Live::new();
    live.update(|s| {
        s.session = Some(meta(CUR));
        let wifi = WifiStation { iface: WLX.into(), ssid: Some(SSID.into()), bssid: Some(BSSID.into()), ..Default::default() };
        let minutes = std::iter::once(MinuteBucket { t: t(0), ticks: 60, ..Default::default() }).collect();
        let path = IfaceLive { name: WLX.into(), last: Some(sample(false)), wifi: Some(wifi), minutes, ..Default::default() };
        s.ifaces.insert(WLX.into(), path);
        s.last_scan.insert(WLX.into(), scan());
        s.isp_hop = Some(TARGET.parse().unwrap());
        s.home.set_pass(Some(crate::test_keys::BOOT_NS.get()), vec![home_path()], None);
        for (i, rec) in records().into_iter().enumerate() {
            match rec {
                Record::Host(h) => s.host = Some(h),
                Record::Speed(r) => s.speed.push_back((t(0), r)),
                rec => s.events.push_back(envelope(i as u64 + 1, rec)),
            }
        }
    });
    live
}

/// A stopped session `id` of 5 minutes on the path `WLX`: bad from 100 s to 160 s, a mark at
/// 130 s, every record of [`records`] at 10 s.
fn write_session(data: &Path, id: &str) {
    write_meta(data, &meta(id));
}

/// [`write_session`] with this meta.
pub(super) fn write_meta(data: &Path, meta: &SessionMeta) {
    let id = meta.session.as_str();
    let at = |s: i64| meta.started + chrono::TimeDelta::seconds(s);
    let mut s = SynthSession::create(data, meta, at(0)).unwrap();
    let mark = Mark { id: "m-20260301T120210Z-0001".into(), at: at(130), source: MarkSource::Web, note: None, late: false };
    for second in 0..300 {
        let mut recs = vec![Record::Sample(sample((100..160).contains(&second)))];
        if second == 10 {
            recs.extend(records());
        }
        if second == 131 {
            recs.push(Record::Event(EventKind::Mark(mark.clone())));
        }
        s.write(at(second), recs);
    }
    s.finish().unwrap();
    let beat = serde_json::json!({ "ts": at(299), "boot_id": "b", "mono_ns": 1 });
    std::fs::write(data.join(id).join(crate::store::HEARTBEAT_FILE), beat.to_string()).unwrap();
    // The summary of the live loop: the ISP hop, a map keyed by a server address and by the path.
    let summary = serde_json::json!({ "session": id, "point": meta.point, "label": meta.label, "text": format!("the end of {id} in Qroom name"),
        "verdict": "all_ok", "isp_hop": TARGET, "dns_servers": { IPV4: 3 }, "paths": { WLX: { "pct": 99.0 } } });
    std::fs::write(data.join(id).join("summary.json"), summary.to_string()).unwrap();
}

/// The evidence bundle of [`PAST`]: the pinned bundle of a writer before task 0486 (raw path names),
/// with the path `WLX` and its power save map.
fn write_bundle(data: &Path) {
    let ev = data.join(PAST).join("evidence");
    std::fs::create_dir_all(ev.join("read")).unwrap();
    let index = include_str!("../../../../../testdata/compat/evidence/index-v1.json").replace("wlo1", WLX);
    let bundle = include_str!("../../../../../testdata/compat/evidence/bundle-v1.json")
        .replace("wlo1", WLX)
        .replace(r#""cpu_pct": 3.5,"#, &format!(r#""cpu_pct": 3.5, "wifi_power_save": {{"{WLX}": true}},"#));
    std::fs::write(ev.join("index.json"), index).unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(bundle.as_bytes()).unwrap();
    std::fs::write(ev.join(format!("{KEY}.json.gz")), gz.finish().unwrap()).unwrap();
}

fn site() -> Arc<crate::site::Site> {
    let spec = format!(
        r#"
[[unit_type]]
id = "Qtype"
width_m = 10.0
depth_m = 8.0
rooms = [{{ id = "Qroom", name = "Qroom name", rect = [0, 0, 10, 8] }}]
points = [{{ id = "Qrouter", at = [9.0, 7.0], kind = "router", mac = "{MAC}" }}]
fixed = [{{ name = "Qbath", rect = [8, 0, 2, 3] }}]
doors = [{{ from = [0, 3], to = [0, 4], kind = "exit", label = "Qdoor out" }}]

[[building]]
id = "Qhouse"
name = "Qhouse name"
address = "{ADDRESS}"
units = [{{ id = "Qflat", type = "Qtype", floor = 0, label = "Qflat label" }}, {{ id = "Qflat2", type = "Qtype", floor = 1 }}]

[[point]]
id = "{LIVE_POINT}"
at = [2.0, 2.0]
kind = "booster"
bssids = ["{BSSID}"]
notes = "{SITE_NOTE}"

[[plan]]
point = "{POINT}"
hours = 8
note = "Qplan note"
"#
    );
    Arc::new(crate::site::Site::parse(&spec).unwrap())
}

/// A start check that failed at the gateway: its lines name the host and the gateway address.
fn start_check() -> (tokio::sync::watch::Sender<CheckRun>, StartCheckFeed) {
    let detail = format!("{IPV4}, gateway {GATEWAY}: timeout at {POINT}");
    let item = StartCheckItem {
        code: "gateway_silent".into(),
        spoils: "every answer".into(),
        evidence: detail.clone(),
        fix: format!("check the router at {GATEWAY}"),
        blocking: true,
    };
    let line = StartCheckLine { level: LineLevel::Fail, name: "gateway_silent".into(), detail, fix: None };
    let check = StartCheck { level: CheckLevel::NoGo, at: t(0), items: vec![item], lines: vec![line] };
    let tx = tokio::sync::watch::Sender::new(CheckRun { phase: StartCheckPhase::Done, check: Some(check), busy: false });
    let feed = StartCheckFeed::new(tx.subscribe(), Arc::new(|| false));
    (tx, feed)
}

/// The server state over the fixture, and what must live as long as it.
pub(super) struct Fixture {
    _dir: tempfile::TempDir,
    _keep: (tokio::sync::watch::Sender<CheckRun>, tokio::sync::watch::Sender<bool>),
    pub(super) state: AppState,
}

pub(super) async fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().to_path_buf();
    tokio::task::spawn_blocking(move || {
        [PAST, PAST2, FREE].into_iter().for_each(|id| write_session(&data, id));
        write_bundle(&data);
    })
    .await
    .unwrap();
    let (check_tx, feed) = start_check();
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let opts = WebRouterOpts { start_check: Some(feed), home: Some(crate::test_keys::home_store(dir.path())), ..Default::default() };
    let token = Some(crate::test_util::TOK.to_string());
    let state = AppState::new(live(), dir.path().to_path_buf(), Some(site()), token, None, opts, stop_rx);
    Fixture { _dir: dir, _keep: (check_tx, stop_tx), state }
}

// ---------- the calls ----------

fn app(state: &AppState, role: Role) -> axum::Router {
    let ip = TARGET.parse().unwrap();
    let peer = Peer { ip, local: Some(IPV4.parse().unwrap()) };
    crate::api::routes(state).layer(Extension(role)).layer(Extension(Caller::default())).layer(Extension(peer)).with_state(state.clone())
}

/// The status code, and the head with the body: the name of a file is in the head.
pub(super) async fn call(state: &AppState, role: Role, target: &str) -> (u16, String) {
    let req = axum::http::Request::builder().uri(target).body(axum::body::Body::empty()).unwrap();
    let resp = app(state, role).call(req).await.unwrap();
    let (code, head) = (resp.status().as_u16(), format!("{:?}", resp.headers()));
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (code, format!("{head}\n{}", String::from_utf8_lossy(&body)))
}

/// The events of the live feed for `role` after every record of [`records`] goes on it.
async fn feed(state: &AppState, role: Role) -> String {
    let req = axum::http::Request::builder().uri("/api/live").body(axum::body::Body::empty()).unwrap();
    let resp = app(state, role).call(req).await.unwrap();
    assert_eq!(resp.status().as_u16(), 200, "/api/live");
    let mut body = resp.into_body().into_data_stream();
    let all: Vec<_> = records().into_iter().chain([Record::Sample(sample(true))]).collect();
    let last = all.len() as u64;
    for (i, rec) in all.into_iter().enumerate() {
        let _ = state.live.feed.send(Arc::new(envelope(i as u64 + 1, rec)));
    }
    let mut text = String::new();
    while !text.contains(&format!("\"seq\":{last},")) {
        let chunk =
            tokio::time::timeout(Duration::from_secs(5), body.next()).await.expect("the feed sent nothing").expect("the feed ended");
        text.push_str(&String::from_utf8_lossy(&chunk.unwrap()));
    }
    text
}

/// The body of a GET of `target` with no credential, through the root router and its guard.
async fn page(state: &AppState, target: &str) -> String {
    let req = axum::http::Request::builder().uri(target).body(axum::body::Body::empty()).unwrap();
    let resp = crate::router(state.clone()).call(req).await.unwrap();
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    String::from_utf8_lossy(&body).into_owned()
}

/// The values of `PRIVATE` that `body` holds.
fn leaks(body: &str) -> Vec<&'static str> {
    PRIVATE.into_iter().filter(|p| body.contains(p)).collect()
}

#[tokio::test]
async fn no_guest_route_gives_an_address_a_mac_an_ssid_a_mac_form_name_or_the_name_of_a_place() {
    let f = fixture().await;
    let mut failed = Vec::new();
    for (path, how) in ROUTES {
        let mut seen = Vec::new();
        let (owner, owner_sees) = match how {
            Call::Refused => continue,
            Call::Page(target) => {
                seen.push((Role::Anonymous, page(&f.state, target).await));
                (String::new(), &[][..])
            }
            Call::Get(target, code, owner_sees) => {
                let (oc, owner) = call(&f.state, Role::Owner, &target_for(&f.state, target, Role::Owner).await).await;
                for role in [Role::View, Role::Anonymous] {
                    let (gc, body) = call(&f.state, role, &target_for(&f.state, target, role).await).await;
                    let want = if role == Role::Anonymous && SIGN_IN.contains(path) { 401 } else { *code };
                    if (oc, gc) != (*code, want) {
                        failed.push(format!("{target}: owner {oc}, {role:?} {gc}, want {code} and {want}: {owner}\n  guest: {body}"));
                    }
                    seen.push((role, body));
                }
                (owner, *owner_sees)
            }
            Call::Feed(owner_sees) => {
                for role in [Role::View, Role::Anonymous] {
                    seen.push((role, feed(&f.state, role).await));
                }
                (feed(&f.state, Role::Owner).await, *owner_sees)
            }
        };
        for (role, body) in seen {
            let leaked = leaks(&body);
            if !leaked.is_empty() {
                failed.push(format!("{path}: {role:?} got {leaked:?}: {body}"));
            }
        }
        let lost: Vec<_> = owner_sees.iter().filter(|v| !owner.contains(**v)).collect();
        if !lost.is_empty() {
            failed.push(format!("{path}: the owner lost {lost:?}: {owner}"));
        }
    }
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n\n"));
}

/// The JSON body of [`call`].
pub(super) async fn body(state: &AppState, role: Role, target: &str) -> (u16, serde_json::Value) {
    let (code, text) = call(state, role, target).await;
    (code, text.split_once('\n').and_then(|(_, b)| serde_json::from_str(b).ok()).unwrap_or_default())
}

/// Task 0840, I3 and H3: a guest opens each session of its list; two sessions of one stamp at one
/// point are two sessions; the points of the list are places of the plan.
#[tokio::test]
async fn a_guest_opens_each_session_of_its_list() {
    let f = fixture().await;
    let (_, list) = body(&f.state, Role::View, "/api/sessions").await;
    let rows: Vec<(&str, &str)> =
        list["sessions"].as_array().unwrap().iter().map(|s| (s["id"].as_str().unwrap(), s["point"].as_str().unwrap())).collect();
    let room = "building-1/unit-1/room-1";
    let [(free, "place-1"), (second, at2), (first, at1)] = rows[..] else { panic!("{rows:?}") };
    assert_eq!((free, at1, at2), ("20260301T130000Z", room, room));
    // Two sessions of one stamp: none has the bare stamp (review r1 f1).
    assert!(first != second && [first, second].iter().all(|id| id.starts_with("20260301T120000Z.")), "{rows:?}");
    let (_, plan) = body(&f.state, Role::View, "/api/plan").await;
    let planned: Vec<_> = plan["items"].as_array().unwrap().iter().map(|i| i["point"].as_str().unwrap()).collect();
    assert!(rows.iter().all(|(_, p)| planned.contains(p)), "{plan}");
    for (id, _) in rows {
        let (code, rep) = body(&f.state, Role::View, &format!("/api/report?session={id}")).await;
        assert_eq!((code, rep["session"].as_str()), (200, Some(id)));
        for part in ["summary", "events", "evidence"] {
            assert_eq!(body(&f.state, Role::View, &format!("/api/sessions/{id}/{part}")).await.0, 200, "{id} {part}");
        }
    }
    let (_, cmp) = body(&f.state, Role::View, &format!("/api/compare?sessions={first},{second}")).await;
    let labels: Vec<_> = cmp["sessions"].as_array().unwrap().iter().map(|r| r["label"].clone()).collect();
    assert_eq!(labels, [format!("{room} ({first})"), format!("{room} ({second})")]);
    assert_eq!(cmp["sessions"][0]["rf"]["router_point"], "building-1/unit-1/point-1", "the estimate of the site plan stays: {cmp}");
}

/// Task 0840, H2: the answer to an id with a point does not say whether the point is real.
#[tokio::test]
async fn a_stored_session_id_is_as_unknown_to_a_guest_as_a_wrong_one() {
    let f = fixture().await;
    let wrong = "20260301T120000Z_Qhouse_Qflat_Nowhere";
    let targets = [
        "/api/report?session=ID",
        "/api/report/export?session=ID",
        "/api/minutes?session=ID",
        "/api/marks?session=ID",
        "/api/compare?sessions=ID,20260301T130000Z",
        "/api/support-report?sessions=ID",
        "/api/sessions/ID/summary",
        "/api/sessions/ID/events",
        "/api/sessions/ID/evidence",
        "/api/sessions/ID/evidence/outage-20260301T120000Z",
    ];
    for role in [Role::View, Role::Anonymous] {
        for target in targets {
            let (code, real) = call(&f.state, role, &target.replace("ID", PAST)).await;
            let (_, other) = call(&f.state, role, &target.replace("ID", wrong)).await;
            let strip = |t: &str, id: &str| t.lines().last().unwrap_or_default().replace(id, "ID");
            assert_eq!((code, strip(&real, PAST)), (404, strip(&other, wrong)), "{target}");
            // The bare stamp of two sessions, and a suffix that no session has.
            for id in ["20260301T120000Z", "20260301T120000Z.0123456789abcdef", "20260301T120000Z.2"] {
                let (code, text) = call(&f.state, role, &target.replace("ID", id)).await;
                assert_eq!((code, strip(&text, id)), (404, strip(&other, wrong)), "{target} {id}");
            }
        }
    }
}

/// Task 0840: the text of an internal error can hold the path of a session directory.
#[tokio::test]
async fn a_guest_gets_no_cause_of_an_internal_error() {
    let f = fixture().await;
    let dir = f.state.data_dir.join(FREE).join("evidence");
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::write(&dir, "a file, not a directory").unwrap();
    let target = "/api/sessions/{free}/evidence";
    // Before the first request: the cause has one line for all readers (task 0843).
    let (lines, _g) = crate::pairing_routes::log_tests::capture();
    let (code, owner) = body(&f.state, Role::Owner, &target_for(&f.state, target, Role::Owner).await).await;
    assert!(code == 500 && owner["error"].as_str().is_some_and(|e| !e.is_empty()), "{code}: {owner}");
    let (code, seen) = body(&f.state, Role::View, &target_for(&f.state, target, Role::View).await).await;
    assert_eq!((code, seen), (500, serde_json::json!({ "error": "internal error" })));
    // The host has the cause (review r1 f4), and the journal line has no point and no data directory.
    let line = lines.visible().into_iter().find(|t| t.contains("/api/sessions/{id}/evidence")).expect("no line with the cause");
    let os_error = std::fs::read_dir(&dir).unwrap_err().to_string();
    assert!(line.contains(&os_error), "{line}");
    let private = ["Qfree", "nook", &f.state.data_dir.to_string_lossy()];
    assert!(private.iter().all(|p| !line.contains(*p)), "{line}");
}
