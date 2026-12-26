//! ADR 0018 D5 rule 1: no planted private item reaches a bundle or the index; roles and `apN`
//! names stand in their place.

use super::*;
use crate::model::test_util::base_sample;
use crate::model::{
    DhcpLeaseEvent, EventKind, HopAnswer, HopClass, HostAlertKind, HostRole, HostSample, IfaceRole, LeaseHost, LeaseInfo, LeaseSource,
    LinkState, MultiResult, PathState, PathTrace, PmtuEvent, PmtuRole, PmtuTrigger, ProbeResult, Record, RouterSample, Sample, ScanBss,
    ScanReport, TraceHop, TraceStop, TraceTrigger, WifiStation,
};
use crate::synth::{SynthSession, meta};
use chrono::{TimeDelta, TimeZone};
use std::io::Read;
use std::path::PathBuf;

mod counters;
mod events;
mod sample;
mod wifi;

pub(super) fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap()
}

/// The planted private items. Each must be absent from every byte the store writes for a bundle.
const SSID: &str = "PlantedHomeNet";
const OWN_BSSID: &str = "aa:bb:cc:11:22:33";
const NEIGHBOUR_SSID: &str = "PlantedNeighbour";
const NEIGHBOUR_BSSID: &str = "de:ad:be:ef:00:01";
const LAN_ADDR: [u8; 4] = [192, 168, 77, 23];
const GATEWAY: [u8; 4] = [192, 168, 77, 1];
const ISP_HOP_NOTE: &str = "isp hop 198.51.100.77 of PlantedProvider";
const POINT: &str = "PlantedPoint-R9";
const ALERT_DETAIL: &str = "PlantedAlertDetail";
const LEASE_SERVER: [u8; 4] = [203, 0, 113, 99];
/// Task 0226: the addresses of two traces. The session keeps only the public hops and the ISP hop;
/// the private and CGNAT rows carry an address here to prove that the copy rule drops it anyway.
const TRACE_TARGET: [u8; 4] = [198, 51, 100, 200];
const TRACE_ISP_HOP: [u8; 4] = [203, 0, 113, 50];
const TRACE_PUBLIC: [[u8; 4]; 2] = [[62, 40, 112, 7], [62, 40, 112, 9]];
const TRACE_PRIVATE: [u8; 4] = [10, 77, 0, 5];
const TRACE_CGNAT: [u8; 4] = [100, 77, 0, 5];
/// Task 0428: the note of a mark is person text.
const MARK_NOTE: &str = "PlantedMarkNote";
/// Task 0751: values of a host, a router, a start, a retention pass and a probe that a bundle never has.
const POWER_PROFILE: &str = "PlantedPowerProfile";
const ROUTER_MODEL: &str = "PlantedRouterModel";
const ROUTER_ERROR: &str = "PlantedRouterError";
const BOOT_ID: &str = "PlantedBootId";
const PREV_BOOT_ID: &str = "PlantedBootBefore";
const DELETED_SESSION: &str = "PlantedDeletedSession";
const PROBE_HOST_MS: f64 = 0.040_717;
/// Tasks 0667, 0824: the raw totals of the router (invented).
const ROUTER_RX_BYTES: u64 = 987_650_000_123;
const ROUTER_TX_BYTES: u64 = 876_540_000_321;
const ROUTER_RX_PKTS: u64 = 765_430_000_213;
const ROUTER_TX_PKTS: u64 = 654_320_000_132;

const PLANTED: [&str; 30] = [
    "987650000123", // ROUTER_RX_BYTES
    "876540000321", // ROUTER_TX_BYTES
    "765430000213", // ROUTER_RX_PKTS
    "654320000132", // ROUTER_TX_PKTS
    POWER_PROFILE,
    ROUTER_MODEL,
    ROUTER_ERROR,
    BOOT_ID,
    PREV_BOOT_ID,
    DELETED_SESSION,
    "0.040717", // PROBE_HOST_MS
    MARK_NOTE,
    SSID,
    OWN_BSSID,
    NEIGHBOUR_SSID,
    NEIGHBOUR_BSSID,
    "192.168.77.23",
    "192.168.77.1",
    "198.51.100.77",
    "PlantedProvider",
    POINT,
    ALERT_DETAIL,
    "203.0.113.99",
    "point-slug-r9",
    "198.51.100.200",
    "203.0.113.50",
    "62.40.112.7",
    "62.40.112.9",
    "10.77.0.5",
    "100.77.0.5",
];

pub(super) fn sample(iface: &str, state: PathState, ts: DateTime<Utc>) -> Sample {
    Sample {
        iface: iface.into(),
        role: IfaceRole::Wifi,
        link: Some(LinkState {
            v6: Default::default(),
            present: true,
            up: true,
            carrier: true,
            ipv4: Some(LAN_ADDR.into()),
            prefix_len: Some(24),
            gateway: Some(GATEWAY.into()),
            rx_bytes: 1,
            tx_bytes: 2,
        }),
        gw: Some(if state == PathState::Ok { ProbeResult::ok(2.0) } else { ProbeResult::fail("timeout") }),
        net: MultiResult { ok: 1, of: 1, rtt_ms: Some(20.0), host_ms: None },
        dns: Some(ProbeResult::ok(9.0).from_server(GATEWAY.into())),
        state,
        t: Some(ts),
        freq_mhz: Some(5180),
        ..base_sample()
    }
}

fn planted_records(at: DateTime<Utc>, i: i64) -> Vec<Record> {
    let state = if (0..10).contains(&i) { PathState::LanDown } else { PathState::Ok };
    let mut s = sample("wlo1", state, at);
    s.gw = s.gw.map(|p| ProbeResult { host_ms: Some(PROBE_HOST_MS), ..p });
    let mut v = vec![Record::Sample(s)];
    if i % 5 == 0 {
        v.push(Record::Wifi(WifiStation {
            iface: "wlo1".into(),
            connected: true,
            bssid: Some(OWN_BSSID.into()),
            ssid: Some(SSID.into()),
            signal_dbm: Some(-60),
            ..WifiStation::default()
        }));
        v.push(Record::Scan(ScanReport {
            iface: "wlo1".into(),
            bss: vec![
                ScanBss { bssid: NEIGHBOUR_BSSID.into(), ssid: Some(NEIGHBOUR_SSID.into()), freq_mhz: 2412, ..ScanBss::default() },
                ScanBss { bssid: OWN_BSSID.to_uppercase(), ssid: Some(SSID.into()), freq_mhz: 5180, ..ScanBss::default() },
            ],
            fresh: true,
            reason: None,
        }));
    }
    match i {
        1 => v.extend(planted_host_facts()),
        5 => v.push(Record::Event(EventKind::Mark(crate::model::Mark {
            id: "m-20260301T120005Z-0001".into(),
            at,
            source: crate::model::MarkSource::Web,
            note: Some(MARK_NOTE.into()),
            late: false,
        }))),
        -100 => v.push(Record::Event(EventKind::Note { text: ISP_HOP_NOTE.into() })),
        -50 => v.push(Record::Event(EventKind::DhcpLease(DhcpLeaseEvent {
            iface: "wlo1".into(),
            lease: Some(LeaseInfo {
                source: LeaseSource::Networkd,
                server: Some(LeaseHost { role: HostRole::Public, addr: Some(LEASE_SERVER.into()) }),
                dns: vec![LeaseHost { role: HostRole::Public, addr: Some(LEASE_SERVER.into()) }],
                start: None,
                lease_s: None,
                renew_s: None,
                rebind_s: None,
            }),
            changed: vec![],
            prev_server: Some(LeaseHost { role: HostRole::Public, addr: Some(LEASE_SERVER.into()) }),
            not_seen: None,
        }))),
        2 => v.push(Record::Event(EventKind::HostAlert {
            alert: HostAlertKind::DriverReset,
            detail: ALERT_DETAIL.into(),
            iface: Some("wlo1".into()),
            cause: None,
        })),
        4 => v.push(Record::Event(EventKind::PathTrace(path_trace(&[TRACE_PRIVATE, TRACE_CGNAT, TRACE_ISP_HOP, TRACE_PUBLIC[0]])))),
        6 => v.push(Record::Event(EventKind::PathTrace(path_trace(&[TRACE_PUBLIC[1], TRACE_PUBLIC[0]])))),
        3 => v.push(Record::Event(EventKind::Roam {
            iface: "wlo1".into(),
            from_bssid: Some(OWN_BSSID.into()),
            to_bssid: Some(OWN_BSSID.into()),
            not_before: None,
        })),
        _ => {}
    }
    v
}

/// Task 0751: a host, a router, a start and a retention line, each with a value that a bundle never has.
fn planted_host_facts() -> Vec<Record> {
    let event = |kind: serde_json::Value| Record::Event(serde_json::from_value(kind).unwrap());
    vec![
        Record::Host(HostSample { cpu_pct: Some(7.0), power_profile: Some(POWER_PROFILE.into()), ..Default::default() }),
        Record::Router(RouterSample {
            uptime_s: Some(7),
            model: Some(ROUTER_MODEL.into()),
            last_error: Some(ROUTER_ERROR.into()),
            wan_rx_bytes: Some(ROUTER_RX_BYTES),
            wan_tx_bytes: Some(ROUTER_TX_BYTES),
            wan_rx_pkts: Some(ROUTER_RX_PKTS),
            wan_tx_pkts: Some(ROUTER_TX_PKTS),
            ..Default::default()
        }),
        event(serde_json::json!({"kind": "start", "version": "1.0.0", "boot_id": BOOT_ID, "prev_boot_id": PREV_BOOT_ID})),
        event(serde_json::json!({"kind": "retention", "clock": "ok", "age_backlog_days": 0,
            "deleted": [{"session": DELETED_SESSION, "day": "2026-02-01", "rule": "age", "bytes": 1}]})),
    ]
}

/// A `path_trace` with one row per address of `addrs`, classed as the record time would.
fn path_trace(addrs: &[[u8; 4]]) -> PathTrace {
    let class = |a: [u8; 4]| match a {
        TRACE_PRIVATE => HopClass::Private,
        TRACE_CGNAT => HopClass::Cgnat,
        TRACE_ISP_HOP => HopClass::IspHop,
        _ => HopClass::Public,
    };
    let hops = (1u8..)
        .zip(addrs)
        .map(|(ttl, a)| TraceHop {
            ttl,
            class: class(*a),
            addr: Some((*a).into()),
            sent: 3,
            answered: 2,
            kind: Some(HopAnswer::TimeExceeded),
            rtt_ms: Some(4.5),
            other: false,
        })
        .collect();
    PathTrace {
        iface: "wlo1".into(),
        trigger: TraceTrigger::Incident,
        onset: Some(t0()),
        state: Some(PathState::WanDown),
        target: TRACE_TARGET.into(),
        stop: TraceStop::Silent,
        duration_ms: 4200,
        hops,
        error: None,
    }
}

/// A session in `<data_dir>/<name>` with a 10 s outage at [`t0`], lines from 130 s before to 70 s after.
pub(super) fn planted_session(data_dir: &Path, name: &str) -> PathBuf {
    let mut m = meta(name, t0() - TimeDelta::seconds(200));
    m.point = Some(POINT.into());
    m.label = Some(POINT.into());
    m.note = Some(ISP_HOP_NOTE.into());
    let mut s = SynthSession::create(data_dir, &m, t0() - TimeDelta::seconds(200)).unwrap();
    for i in -130..=80 {
        let at = t0() + TimeDelta::seconds(i);
        s.write(at, planted_records(at, i));
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    dir
}

pub(super) fn outage(onset: DateTime<Utc>, secs: i64) -> Trigger {
    Trigger {
        kind: EvidenceKind::Outage,
        onset,
        end: onset + TimeDelta::seconds(secs),
        paths: vec!["wlo1".into()],
        network_caused: None,
        live: None,
    }
}

pub(super) fn gunzip(path: &Path) -> String {
    let mut s = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap()).read_to_string(&mut s).unwrap();
    s
}

#[test]
fn no_planted_private_item_reaches_the_bundle_or_the_index() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = planted_session(tmp.path(), "point-slug-r9");
    process(&dir, &outage(t0(), 10), t0() + TimeDelta::seconds(70), false).unwrap();

    let index_text = std::fs::read_to_string(dir.join("evidence/index.json")).unwrap();
    let index: crate::model::EvidenceIndex = serde_json::from_str(&index_text).unwrap();
    let [entry] = &index.entries[..] else { panic!("one entry: {index_text}") };
    assert_eq!(entry.status, crate::model::EvidenceStatus::Written, "{index_text}");
    let bundle = gunzip(&dir.join("evidence").join(format!("{}.json.gz", entry.key)));
    for text in [&index_text, &bundle] {
        for p in PLANTED {
            assert!(!text.contains(p), "{p:?} is in the written text");
        }
    }
    for role in [
        "\"ap1\"",
        "\"nb1\"",
        "\"self\"",
        "\"gateway\"",
        "\"dns_router\"",
        "\"public\"",
        "\"note\"",
        "\"wlo1\"",
        "\"m-20260301T120005Z-0001\"",
        "\"host\"",
        "\"router\"",
        "\"start\"",
        "\"retention\"",
    ] {
        assert!(bundle.contains(role), "{role} stands in place of the private item");
    }
    // Task 0226 (spec path-trace §6.1): the trace keeps its classes; public hops are `pubN` in order
    // of first appearance, the same address has the same name in both traces.
    let doc: serde_json::Value = serde_json::from_str(&bundle).unwrap();
    let traces: Vec<&serde_json::Value> = doc["events"].as_array().unwrap().iter().filter(|v| v["type"] == "path_trace").collect();
    let rows = |v: &&serde_json::Value| -> Vec<(String, String)> {
        v["hops"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| (h["class"].as_str().unwrap().into(), h["addr"].as_str().unwrap_or("-").into()))
            .collect()
    };
    let [a, b] = &traces[..] else { panic!("two traces in the bundle: {bundle}") };
    let s = |x: &str, y: &str| (x.to_owned(), y.to_owned());
    assert_eq!(rows(a), vec![s("private", "-"), s("cgnat", "-"), s("isp_hop", "-"), s("public", "pub1")]);
    assert_eq!(rows(b), vec![s("public", "pub2"), s("public", "pub1")]);
    assert_eq!((a["target"].as_str(), a["answered"].as_u64()), (Some("internet"), None));
    assert!(!bundle.contains("\"ap2\""), "one own AP, also when the scan writes its BSSID in capitals");
}

/// ADR 0018 D5: an event kind or a record type with no rule (`Unknown`, a later variant) is copied
/// as `{ts, type}` only: the allow-list fails closed.
#[test]
fn a_kind_with_no_rule_is_copied_as_ts_and_type_only() {
    let env = |rec| crate::model::Envelope { v: 1, run: "r".into(), seq: 1, ts: t0(), mono_ns: 0, rec };
    let mut r = redact::Redactor::new(std::iter::empty());
    let newer: crate::model::EventKind = serde_json::from_str(r#"{"kind":"from_a_newer_version","text":"PlantedText"}"#).unwrap();
    for rec in [Record::Event(newer), Record::Event(EventKind::Unknown), Record::Unknown] {
        let (_, v) = r.line(&env(rec)).unwrap();
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["ts", "type"], "{v}");
        assert_eq!(v["type"], "unknown");
    }
}

/// Task 0486 (ADR 0018 D5, MAC row): an interface name made from a MAC (`wlx` or `enx` and 12 hex
/// digits) gets its alias in every `iface` field and every key of a bundle line (task 0540 f5:
/// the power save map); `wlan0` and a name that only looks like hex stay.
#[test]
fn an_interface_name_made_from_a_mac_gets_an_alias() {
    let env = |rec| crate::model::Envelope { v: 1, run: "r".into(), seq: 1, ts: t0(), mono_ns: 0, rec };
    let lines = |iface: &str| {
        let counters = crate::model::RunCounters {
            links: vec![crate::model::LinkCounters { iface: iface.into(), ..Default::default() }],
            ..Default::default()
        };
        vec![
            Record::Sample(sample(iface, PathState::Ok, t0())),
            Record::Wifi(WifiStation { iface: iface.into(), ..WifiStation::default() }),
            Record::Event(EventKind::StateChange {
                iface: iface.into(),
                from: PathState::Ok,
                to: PathState::LanDown,
                prev_duration_s: 1.0,
            }),
            Record::Event(EventKind::DhcpLease(DhcpLeaseEvent {
                iface: iface.into(),
                lease: None,
                changed: vec![],
                prev_server: None,
                not_seen: None,
            })),
            Record::Event(EventKind::PathTrace(PathTrace { iface: iface.into(), ..path_trace(&[]) })),
            Record::Counters(counters),
            // Task 0540 f5: the path name is a key of the power save map.
            Record::Host(crate::model::HostSample { wifi_power_save: [(iface.to_string(), true)].into(), ..Default::default() }),
        ]
    };
    for (iface, shown) in [
        ("wlx00c0ca123456", "wifi-usb"),
        ("enx00e04c680001", "eth-usb"),
        ("wlan0", "wlan0"),
        ("wlan0abc", "wlan0abc"),
        ("wlx00c0ca12345", "wlx00c0ca12345"),
    ] {
        let recs = lines(iface);
        let envs: Vec<_> = recs.into_iter().map(env).collect();
        let mut r = redact::Redactor::new(&envs);
        for e in &envs {
            let (_, v) = r.line(e).unwrap();
            let text = v.to_string();
            let named = [format!("\"iface\":\"{shown}\""), format!("\"{shown}\":true")];
            assert!(named.iter().any(|n| text.contains(n)), "{iface}: {text}");
            if shown != iface {
                assert!(!text.contains(&iface[3..]), "{iface}: the MAC is in the bundle line: {text}");
            }
        }
    }
}

/// The bundle copy of a stored event line, as a reader loads the line. A `type` key makes it a line of
/// another record type.
pub(super) fn bundled(event: serde_json::Value) -> serde_json::Value {
    let mut line = serde_json::json!({"v": 1, "run": "r", "seq": 1, "ts": t0(), "mono_ns": 0, "type": "event"});
    line.as_object_mut().unwrap().extend(event.as_object().unwrap().clone());
    let e: crate::model::Envelope = serde_json::from_value(line).unwrap();
    redact::Redactor::new([&e]).line(&e).unwrap().1
}
