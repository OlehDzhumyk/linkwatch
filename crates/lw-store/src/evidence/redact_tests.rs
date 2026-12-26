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

/// Task 0486 r3 (r2 f3): the role of the DNS server of a sample uses the one rule of the lease
/// roles: a global address is `dns_public`, an address of a LAN `lan`, every other `reserved`.
#[test]
fn the_dns_server_of_a_sample_has_the_role_of_its_scope() {
    let env = |rec| crate::model::Envelope { v: 1, run: "r".into(), seq: 1, ts: t0(), mono_ns: 0, rec };
    for (server, role) in [
        (GATEWAY, "dns_router"),
        ([192, 168, 77, 53], "lan"),
        ([100, 64, 0, 53], "lan"),
        ([169, 254, 1, 1], "lan"),
        ([9, 9, 9, 9], "dns_public"),
        ([240, 0, 0, 1], "reserved"),
        ([0, 1, 2, 3], "reserved"),
        ([192, 0, 2, 53], "reserved"),
        ([198, 18, 0, 1], "reserved"),
        ([224, 0, 0, 1], "reserved"),
    ] {
        let mut s = sample("wlo1", PathState::Ok, t0());
        s.dns = Some(ProbeResult::ok(9.0).from_server(server.into()));
        let e = env(Record::Sample(s));
        let (_, v) = redact::Redactor::new([&e]).line(&e).unwrap();
        assert_eq!(v["dns"]["server"], role, "{server:?}: {v}");
    }
}

/// Task 0628: a link and byte counts that nobody read stay `null` in the bundle copy. A missing key is
/// not a `v` 1 line, and a 0 is a measured value.
#[test]
fn an_unread_link_and_unread_bytes_stay_null_in_the_bundle_copy() {
    let s = Sample { link: None, rx_delta: None, tx_delta: None, ..sample("wlo1", PathState::Unknown, t0()) };
    let e = crate::model::Envelope { v: 1, run: "r".into(), seq: 1, ts: t0(), mono_ns: 0, rec: Record::Sample(s) };
    let (_, v) = redact::Redactor::new([&e]).line(&e).unwrap();
    for key in ["link", "rx_delta", "tx_delta"] {
        assert_eq!(v.get(key), Some(&serde_json::Value::Null), "{key}: {v}");
    }
}

/// Review 0483 r1 f1 and f5b: the code of a socket error (`permission`, `send_failed`) is a fixed
/// word, not private data. The bundle copy of a `pmtu` and of a `path_trace` event keeps it, so a
/// list with no rows says why; a line with no error gets no `error` key.
#[test]
fn the_error_code_of_a_probe_stays_in_the_bundle_copy() {
    let env = |rec| crate::model::Envelope { v: 1, run: "r".into(), seq: 1, ts: t0(), mono_ns: 0, rec };
    let pmtu = |error: Option<&str>| {
        let ev = PmtuEvent {
            iface: "wlo1".into(),
            trigger: PmtuTrigger::DeepStart,
            target_role: PmtuRole::Gateway,
            sizes: vec![],
            error: error.map(String::from),
        };
        Record::Event(EventKind::Pmtu(ev))
    };
    // Built from its line, as a reader loads it.
    let trace = |error: Option<&str>| {
        let mut line = serde_json::to_value(path_trace(&[])).unwrap();
        if let Some(e) = error {
            line["error"] = e.into();
        }
        Record::Event(EventKind::PathTrace(serde_json::from_value(line).unwrap()))
    };
    for (kind, with, without) in [("pmtu", pmtu(Some("permission")), pmtu(None)), ("path_trace", trace(Some("send_failed")), trace(None))] {
        let (with, without) = (env(with), env(without));
        let (_, got) = redact::Redactor::new([&with]).line(&with).unwrap();
        assert_eq!(got["type"], kind, "{got}");
        assert!(
            got["error"].as_str().is_some_and(|e| e == "permission" || e == "send_failed"),
            "{kind}: the code is not in the copy: {got}"
        );
        let (_, none) = redact::Redactor::new([&without]).line(&without).unwrap();
        assert!(none.get("error").is_none(), "{kind}: a key with no error: {none}");
    }
}

/// Task 0561: the bundle copy of a scan keeps the client count and the channel utilisation that an
/// access point announces, 0 also. An access point that sends none has no key. No other field of
/// the network is new in the copy.
#[test]
fn a_scan_keeps_the_announced_load_of_an_access_point() {
    const BASE: [&str; 5] = ["associated", "bssid", "freq_mhz", "seen_ms_ago", "wps"];
    for (stations, util) in [(None, None), (Some(0), Some(0)), (Some(7), Some(1)), (Some(12), Some(255)), (Some(3), None)] {
        let bss = ScanBss {
            bssid: NEIGHBOUR_BSSID.into(),
            ssid: Some(NEIGHBOUR_SSID.into()),
            freq_mhz: 2412,
            seen_ms_ago: Some(5),
            bss_load_stations: stations,
            bss_load_util_255: util,
            ..ScanBss::default()
        };
        let rec = Record::Scan(ScanReport {
            iface: "wlo1".into(),
            bss: vec![bss],
            fresh: true,
            reason: stations.map(|_| ScanReport::BUSY_CHANNEL.into()),
        });
        let e = crate::model::Envelope { v: 1, run: "r".into(), seq: 1, ts: t0(), mono_ns: 0, rec };
        let (_, v) = redact::Redactor::new([&e]).line(&e).unwrap();
        // Task 0558: no key without a reason (not `null`); a wrong type is no string either.
        match stations {
            Some(_) => assert_eq!(v.get("reason"), Some(&serde_json::json!("busy_channel")), "{v}"),
            None => assert!(v.as_object().unwrap().get("reason").is_none(), "no `reason` key, and not null: {v}"),
        }
        let got = v["bss"][0].as_object().unwrap();
        assert_eq!(got.get("bss_load_stations").map(|n| n.as_u64()), stations.map(|n: u16| Some(u64::from(n))), "{v}");
        assert_eq!(got.get("bss_load_util_255").map(|n| n.as_u64()), util.map(|n: u8| Some(u64::from(n))), "{v}");
        let mut keys: Vec<&str> = got.keys().map(String::as_str).filter(|k| !k.starts_with("bss_load_")).collect();
        keys.sort_unstable();
        assert_eq!(keys, BASE, "{v}");
        assert_eq!(got["bssid"], "nb1", "{v}");
        assert!(!v.to_string().contains(NEIGHBOUR_SSID), "{v}");
    }
}

/// Task 0685: of the new station fields the bundle has the two signal values. A raw total is never in it.
#[test]
fn a_station_has_the_two_signals_and_no_new_total() {
    let class = serde_json::json!({"be": 1, "bk": 0, "vi": 0, "vo": 0, "other": 0});
    let kept = serde_json::json!({"type": "wifi", "iface": "wlo1", "connected": true, "tx_retries": 7, "ack_signal_avg_dbm": -51,
        "beacon_signal_avg_dbm": -52});
    let left_out = serde_json::json!({"tx_packets": 1, "rx_packets": 1, "tx_bytes": 1, "rx_bytes": 1, "rx_mcs": 9, "rx_nss": 2,
        "rx_rate_width_mhz": 80, "rx_guard_ns": 800, "chain_signal_avg_dbm": [-50], "wmm": true, "mfp": true, "short_slot": true,
        "dtim_period": 2, "tx_class_frames": class, "tx_class_retries": class, "tx_class_failed": class, "tx_airtime_us": 1,
        "rx_airtime_us": 1});
    assert_eq!(kept_by_the_bundle(&kept, &left_out), kept);
}

/// Task 0685: the bundle has the two new shares, 0 also, and none of the new survey totals.
#[test]
fn a_channel_load_has_the_new_shares_and_a_survey_no_new_total() {
    let load = serde_json::json!({"type": "channel_load", "iface": "wlo1", "freq_mhz": 5180, "busy_pct": 9.0, "interval_ms": 10_000,
        "ext_busy_pct": 3.0, "bss_rx_pct": 0.0});
    let mut seen = bundled(load.clone())["value"].clone();
    seen.as_object_mut().unwrap().insert("type".into(), "channel_load".into());
    assert_eq!(seen, load);
    let entry = serde_json::json!({"freq_mhz": 5180, "in_use": true, "busy_ms": 8});
    let mut stored = entry.clone();
    let totals = serde_json::json!({"ext_busy_ms": 5, "bss_rx_ms": 0, "scan_ms": 3});
    stored.as_object_mut().unwrap().extend(totals.as_object().unwrap().clone());
    let read: crate::model::SurveyEntry = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(serde_json::to_value(read).unwrap(), stored, "each name is a field");
    assert_eq!(bundled(serde_json::json!({"type": "survey", "iface": "wlo1", "entries": [stored]}))["entries"][0], entry);
}

/// The bundle copy, without its time, of the station line with the keys `kept` and `left_out`. Each key is a field.
fn kept_by_the_bundle(kept: &serde_json::Value, left_out: &serde_json::Value) -> serde_json::Value {
    let mut line = kept.clone();
    line.as_object_mut().unwrap().extend(left_out.as_object().unwrap().clone());
    let rec: Record = serde_json::from_value(line.clone()).unwrap();
    assert_eq!(serde_json::to_value(rec).unwrap(), line, "each name is a field");
    let mut seen = bundled(line);
    seen.as_object_mut().unwrap().remove("ts");
    seen
}

/// The bundle copy of a stored event line, as a reader loads the line. A `type` key makes it a line of
/// another record type.
pub(super) fn bundled(event: serde_json::Value) -> serde_json::Value {
    let mut line = serde_json::json!({"v": 1, "run": "r", "seq": 1, "ts": t0(), "mono_ns": 0, "type": "event"});
    line.as_object_mut().unwrap().extend(event.as_object().unwrap().clone());
    let e: crate::model::Envelope = serde_json::from_value(line).unwrap();
    redact::Redactor::new([&e]).line(&e).unwrap().1
}

/// Task 0677: the bundle has the new counters of the host, 0 also, and the names of the sources that were not read.
#[test]
fn a_counters_line_keeps_the_small_values_of_the_host() {
    let host = serde_json::json!({"softnet_time_squeeze": 4, "cpu_full_stall_us": 0, "io_full_stall_us": 12, "memory_full_stall_us": 13,
        "icmp6_in_errors": 0, "udp6_in_errors": 22, "udp6_rcvbuf_errors": 23, "ip6_in_discards": 24, "ip6_out_discards": 25,
        "ip6_out_no_routes": 26});
    let sources: Vec<&String> = host.as_object().unwrap().keys().collect();
    let line = |host: &serde_json::Value, not_seen: serde_json::Value| {
        bundled(serde_json::json!({"type": "counters", "host": host, "not_seen": not_seen}))
    };
    assert_eq!(line(&host, serde_json::json!([]))["host"], host);
    let none = line(&serde_json::json!({}), serde_json::json!(sources));
    assert_eq!((&none["host"], &none["not_seen"]), (&serde_json::json!({}), &serde_json::json!(sources)), "absent stays absent");
}

/// Task 0683: the bundle has each packet counter, level and setting of the host, 0 also, and the name of each one that
/// was not read. An empty group stays: it says that the counters were read and did not change.
#[test]
fn a_counters_line_keeps_the_packets_the_sockets_and_the_settings() {
    let mut line: serde_json::Value = serde_json::from_str(
        r#"{
        "type": "counters", "secs": 10.0, "host": {},
        "links": [{"iface": "eth0", "packets": {"tx_packets": 0, "rx_multicast": 2}, "igmp": {"groups": 3, "querier": "v2"}}],
        "packets": {
            "ip_in_discards": 0, "ip_out_discards": 11, "ip_out_no_routes": 12, "ip_in_hdr_errors": 13, "ip_in_no_routes": 14,
            "ip_in_csum_errors": 15, "ip_in_ce_pkts": 16, "ip_in_mcast_pkts": 17, "ip_in_bcast_pkts": 18,
            "icmp_in_dest_unreachs": 19, "icmp_in_time_excds": 20, "icmp_in_param_probs": 21, "icmp_in_src_quenchs": 22,
            "icmp_in_redirects": 23, "icmp_out_dest_unreachs": 24, "icmp_out_time_excds": 25, "icmp_out_param_probs": 26,
            "icmp_out_src_quenchs": 27, "icmp_out_redirects": 28, "udp_in_errors": 29, "udp_no_ports": 30, "udp_sndbuf_errors": 31,
            "udp_in_csum_errors": 32, "tcp_out_segs": 33, "tcp_in_segs": 34, "tcp_attempt_fails": 35, "tcp_estab_resets": 36,
            "tcp_out_rsts": 37, "tcp_curr_estab": 38, "tcp_timeouts": 39, "tcp_syn_retrans": 40, "tcp_lost_retransmit": 41,
            "tcp_listen_drops": 42, "tcp_backlog_drop": 43, "tcp_rcvq_drop": 44, "tcp_abort_on_timeout": 45,
            "tcp_abort_on_memory": 46, "tcp_out_of_order": 47
        },
        "sockets": {
            "sockets_used": 0, "tcp_inuse": 61, "tcp_orphan": 62, "tcp_tw": 63, "tcp_alloc": 64, "tcp_mem_pages": 65,
            "udp_inuse": 66, "udp_mem_pages": 67, "tcp6_inuse": 68, "udp6_inuse": 69, "conntrack_count": 70, "conntrack_max": 71
        },
        "tcp_settings": {"tcp_congestion": "cubic", "tcp_ecn": 2, "tcp_rmem": [1, 2, 3], "tcp_wmem": [4, 5, 6], "tcp_mem": [7, 8, 9]}
    }"#,
    )
    .unwrap();
    // Each name of a new field is a source of `not_seen` too.
    let group = |v: &serde_json::Value| -> Vec<String> { v.as_object().unwrap().keys().cloned().collect() };
    let link = ["eth0:tx_packets", "eth0:rx_multicast", "eth0:igmp"].map(String::from).to_vec();
    line["not_seen"] = serde_json::json!([group(&line["packets"]), group(&line["sockets"]), group(&line["tcp_settings"]), link].concat());
    let mut want = line.clone();
    want["ts"] = bundled(line.clone())["ts"].clone();
    assert_eq!(bundled(line), want);
    let quiet = bundled(serde_json::json!({"type": "counters", "host": {}, "links": [{"iface": "eth0", "packets": {}}], "packets": {}}));
    assert_eq!((&quiet["packets"], &quiet["links"][0]["packets"]), (&serde_json::json!({}), &serde_json::json!({})));
    assert_eq!((quiet.get("sockets"), quiet.get("tcp_settings"), quiet["links"][0].get("igmp")), (None, None, None));
}

/// Task 0684: the bundle has each value of what the host did, 0 also, and the name of each one that is not known.
#[test]
fn a_counters_line_keeps_what_the_host_did() {
    let mut line: serde_json::Value = serde_json::from_str(
        r#"{
        "type": "counters", "secs": 10.0, "host": {},
        "links": [{"iface": "eth0", "interrupts": {"count": 0, "busiest_cpu": 11, "busiest_pct": 12.5}}],
        "cpu": {
            "cpu_busiest_pct": 0.0, "cpu_irq_pct": 1.5, "cpu_softirq_pct": 2.5, "cpu_iowait_pct": 3.5, "cpu_steal_pct": 4.5,
            "procs_running": 0, "procs_blocked": 6, "net_softirqs": 7, "net_softirqs_busiest_pct": 8.5, "irq_stall_us": 9
        },
        "own": {"own_cpu_ms": 0, "own_cpu_wait_us": 21, "own_forced_switches": 22, "own_rss_kb": 23},
        "system": {
            "secs": 60.0, "cpu_governor": "schedutil", "cpu_idle_exit_us": 31, "swap_total_kb": 32, "swap_used_kb": 0,
            "disk_reads": 33, "disk_read_ms": 34, "disk_writes": 35, "disk_write_ms": 36, "fs_errors": 37
        },
        "virtual_machine": false
    }"#,
    )
    .unwrap();
    // Each value but two is a source of `not_seen` too.
    let groups = ["cpu", "own", "system"];
    let mut names: Vec<String> = groups.iter().flat_map(|g| line[*g].as_object().unwrap().keys().cloned()).collect();
    names.retain(|n| n != "net_softirqs_busiest_pct" && n != "secs");
    names.extend(["eth0:interrupts", "virtual_machine"].map(String::from));
    line["not_seen"] = serde_json::json!(names);
    let mut want = line.clone();
    // A raw total stays in the session.
    want["system"].as_object_mut().unwrap().remove("fs_errors");
    want["ts"] = bundled(line.clone())["ts"].clone();
    assert_eq!(bundled(line), want);
}

/// Task 0598 (0534 f4): the copy of a `manager` event keeps its codes. A code word that this
/// version does not know, and a key that it does not know, bring no text into the bundle.
#[test]
fn a_manager_event_keeps_its_codes_and_no_text() {
    let state = serde_json::json!({"kind": "manager", "source": "network_manager", "change": "device_state", "iface": "wlo1",
        "role": "wifi", "new_state": 120, "old_state": 100, "reason": 7});
    let not_seen = serde_json::json!({"kind": "manager", "source": "iwd", "change": "not_seen", "why": "permission"});
    let gap = serde_json::json!({"kind": "manager", "source": "networkd", "change": "gap", "lost": 3});
    let left = serde_json::json!({"kind": "manager", "source": "wpa_supplicant", "change": "disconnect", "iface": "wlx020000000001",
        "disconnect_reason": -3});
    // Task 0677: 65535 is the highest status code.
    let refused = serde_json::json!({"kind": "manager", "source": "wpa_supplicant", "change": "connect_status", "iface": "wlo1",
        "auth_status": 1, "assoc_status": 65535, "roam_ms": 84});
    for (event, iface) in [(state, Some("wlo1")), (not_seen, None), (gap, None), (left, Some("wifi-usb")), (refused, Some("wlo1"))] {
        let mut want = event.clone();
        let o = want.as_object_mut().unwrap();
        o.remove("kind");
        o.insert("type".into(), "manager".into());
        o.insert("ts".into(), "2026-03-01T12:00:00.000Z".into());
        if let Some(i) = iface {
            o.insert("iface".into(), i.into());
        }
        assert_eq!(bundled(event), want);
    }

    let planted = serde_json::json!({"kind": "manager", "source": "Planted 1", "change": "Planted 2", "state": "Planted 3",
        "why": "/org/planted/4", "new_state": 9999, "connection": "Planted 5", "path": "/org/planted/6", "address": "192.0.2.7"});
    let want = serde_json::json!({"type": "manager", "ts": "2026-03-01T12:00:00.000Z", "source": "other", "change": "other",
        "state": "other", "why": "other", "new_state": 9999});
    assert_eq!(bundled(planted), want);
}

/// Task 0598 (0535 f6): `error` of a trace and of a Path MTU probe is a word of the fixed list; any
/// other text, also one that only starts with a code, becomes `other`.
#[test]
fn the_error_of_a_trace_and_of_a_pmtu_probe_is_a_known_code_or_other() {
    let rows = [
        ("permission", "permission"),
        ("send_failed", "send_failed"),
        ("emsgsize", "emsgsize"),
        ("fd_limit", "fd_limit"), // a fault of the measuring host, not of the network
        ("no route to 192.0.2.7 via PlantedHost", "other"),
        ("permission: /srv/planted", "other"),
        ("Permission", "other"),
        ("", "other"),
    ];
    for (stored, want) in rows {
        let pmtu = serde_json::json!({"kind": "pmtu", "iface": "wlo1", "trigger": "deep_start", "target_role": "gateway", "error": stored});
        let trace = serde_json::json!({"kind": "path_trace", "iface": "wlo1", "trigger": "incident", "target": "192.0.2.1",
            "stop": "error", "duration_ms": 1, "error": stored});
        for event in [pmtu, trace] {
            let got = bundled(event);
            assert_eq!(got["error"], want, "{stored:?}: {got}");
        }
    }
}

/// Task 0598: the text of a security event names the DHCP servers of the LAN. The bundle copy has
/// the detector, the severity and the interface only.
#[test]
fn a_security_event_brings_no_address_into_the_bundle() {
    let event = serde_json::json!({"kind": "security", "detector": "rogue_gateway", "severity": "high", "iface": "wlo1",
        "detail": "DHCP server changed from 192.0.2.1 to 198.51.100.99"});
    let want = serde_json::json!({"type": "security", "ts": "2026-03-01T12:00:00.000Z", "detector": "rogue_gateway",
        "severity": "high", "iface": "wlo1"});
    assert_eq!(bundled(event), want);
}

/// Task 0626: the copy of a `signals` event keeps the set. A platform, a signal name, a reason or a key
/// that this version does not know brings no text into the bundle.
#[test]
fn a_signals_event_keeps_the_set_and_no_text() {
    let known =
        serde_json::json!({"platform": "macos", "given": ["link"], "missing": {"driver_reset": "platform", "wifi_id": "permission"}});
    let mut event = known.clone();
    event["kind"] = "signals".into();
    let mut want = known;
    want["type"] = "signals".into();
    want["ts"] = "2026-03-01T12:00:00.000Z".into();
    assert_eq!(bundled(event), want);

    let planted = serde_json::json!({"kind": "signals", "platform": "Planted 1", "given": ["cpu", "Planted 2"],
        "missing": {"wifi_id": "Planted 3", "Planted 4": "permission"}, "ssid": "Planted 5"});
    let want = serde_json::json!({"type": "signals", "ts": "2026-03-01T12:00:00.000Z", "platform": "other", "given": ["cpu"],
        "missing": {"wifi_id": "other"}});
    assert_eq!(bundled(planted), want);
}
