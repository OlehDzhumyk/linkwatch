//! The 1.0 promise for stored sessions (docs/RELEASE-1.0.md C4): the fields of the files change only
//! by adding. `testdata/compat/session-fields.txt` lists every field path of every record kind of the
//! JSON lines, of `meta.json` and of `heartbeat`; a path that leaves that list is data that an old
//! session has and this version no longer reads.
//!
//! The list comes from the writer's own serializer, on samples with every field set, one file per group
//! in `compat_tests/`. A struct literal there names every field, so a new field does not compile until it is set here, and
//! `the_samples_set_every_field` refuses an unset value (`skip_serializing_if` would hide it). A new
//! record or event kind does not compile until `every_variant!` names it.

use crate::model::*;
use crate::recover::Heartbeat;
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::BTreeSet;
use std::net::{Ipv4Addr, Ipv6Addr};

mod counters;
mod events;
mod host;
mod old_lines;
mod sample;
mod wifi;

use events::{path_events, run_events};

const SNAPSHOT: &str = include_str!("../../../testdata/compat/session-fields.txt");
const IP: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);
const IP6: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);

fn at() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default()
}

fn text() -> String {
    "x".into()
}

fn fingerprint() -> NetworkFingerprint {
    NetworkFingerprint { gateway_ip: Some(IP), gateway_mac: Some(text()), subnet: Some(text()), bssids: vec![text()], isp_hop: Some(IP) }
}

fn records() -> Vec<Record> {
    let mut v = vec![
        Record::Sample(sample::sample()),
        Record::Wifi(wifi::station()),
        Record::Survey { iface: text(), entries: vec![wifi::survey()] },
        Record::ChannelLoad(wifi::channel_load()),
        Record::Scan(wifi::scan()),
        Record::Speed(host::speed()),
        Record::Heartbeat { uptime_s: 1.0 },
        Record::Host(host::host()),
        Record::Router(host::router()),
        Record::Lan(host::lan()),
        Record::Counters(counters::counters()),
        Record::Unknown,
    ];
    v.extend(path_events().into_iter().chain(run_events()).map(Record::Event));
    v
}

fn meta() -> SessionMeta {
    SessionMeta {
        v: SCHEMA_VERSION,
        session: text(),
        started: at(),
        host: text(),
        version: text(),
        point: Some(text()),
        label: Some(text()),
        note: Some(text()),
        // Free JSON (the config of the run): its keys are the promise of the config test.
        config: Value::Bool(true),
        host_id: Some(text()),
        tz_offset_s: Some(1),
        clock_synced: Some(true),
        network: Some(fingerprint()),
        targets: vec![PathTarget {
            iface: text(),
            role: IfaceRole::Wifi,
            gateway_ip: Some(IP.into()),
            gateway_mac: Some(text()),
            subnet: Some(text()),
            ssid: Some(text()),
        }],
        signals: Some(signals()),
        adapters: vec![AdapterId {
            iface: text(),
            since: at(),
            kernel: Some(text()),
            driver: Some(text()),
            driver_version: Some(text()),
            bus: Some(text()),
            vendor: Some(text()),
            device: Some(text()),
            antennas: Some(1),
        }],
    }
}

fn signals() -> SignalSet {
    SignalSet { platform: Platform::Macos, given: [Signal::Link].into(), missing: [(Signal::DriverReset, SignalMissing::Platform)].into() }
}

fn envelope(rec: Record) -> Envelope {
    Envelope { v: SCHEMA_VERSION, run: text(), seq: 1, ts: at(), mono_ns: 1, rec }
}

/// Every field path below `v`: `a.b`, `a[].b` for a list, `a{}` for a map with data keys.
fn paths(v: &Value, prefix: &str, out: &mut BTreeSet<String>) {
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                // The maps of the records: their keys are interface names or signal names, not fields.
                if k == "wifi_power_save" || k == "missing" {
                    out.insert(format!("{prefix}.{k}{{}}"));
                    continue;
                }
                let path = format!("{prefix}.{k}");
                out.insert(path.clone());
                paths(x, &path, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| paths(x, &format!("{prefix}[]"), out)),
        _ => {}
    }
}

fn json<T: serde::Serialize>(v: &T) -> serde_json::Map<String, Value> {
    match serde_json::to_value(v) {
        Ok(Value::Object(o)) => o,
        other => panic!("not a JSON object: {other:?}"),
    }
}

/// The paths of one stored line: `line.*` for the envelope, `<type>.*` for the record, and for an
/// event `event.<kind>.*`.
fn line_paths(rec: Record, out: &mut BTreeSet<String>) {
    let mut fields = json(&rec);
    let mut line = json(&envelope(rec));
    line.retain(|k, _| !fields.contains_key(k));
    paths(&Value::Object(line), "line", out);
    let tag = |fields: &mut serde_json::Map<String, Value>, key: &str| fields.remove(key).and_then(|v| v.as_str().map(String::from));
    let mut name = tag(&mut fields, "type").unwrap_or_default();
    out.insert("line.type".into());
    if let Some(kind) = tag(&mut fields, "kind") {
        out.insert(format!("{name}.kind"));
        name = format!("{name}.{kind}");
    }
    out.insert(name.clone());
    paths(&Value::Object(fields), &name, out);
}

fn current() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    records().into_iter().for_each(|r| line_paths(r, &mut out));
    paths(&Value::Object(json(&meta())), "meta", &mut out);
    paths(&Value::Object(json(&Heartbeat { ts: at(), boot_id: text(), mono_ns: 1, boot_ns: Some(1) })), "heartbeat_file", &mut out);
    out
}

#[test]
fn session_fields_change_only_by_adding() {
    let then: BTreeSet<String> =
        SNAPSHOT.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect();
    let now = current();
    let gone: Vec<_> = then.difference(&now).collect();
    let new: Vec<_> = now.difference(&then).collect();
    assert!(
        gone.is_empty() && new.is_empty(),
        "the fields of stored sessions differ from testdata/compat/session-fields.txt.\n\
         Gone (old sessions have them: keep them; a rename or removal breaks the 1.0 promise and needs an owner decision): {gone:#?}\n\
         New (a new field is optional; add one line for each to testdata/compat/session-fields.txt): {new:#?}"
    );
}

/// An unset value would hide its field from the list (`skip_serializing_if`).
#[test]
fn the_samples_set_every_field() {
    for sample in records().iter().map(|r| format!("{r:?}")).chain([format!("{:?}", meta())]) {
        for unset in ["None", "false", "[]", "{}"] {
            assert!(!sample.contains(unset), "set every field in crates/lw-store/src/compat_tests/ ({unset}): {sample}");
        }
    }
}

/// Names every variant of an enum: a new one does not compile until it is here, and then fails
/// until a sample has it.
macro_rules! every_variant {
    ($samples:expr, $($variant:pat => $name:literal),+ $(,)?) => {{
        let seen: BTreeSet<&str> = $samples.iter().map(|s| match s { $($variant => $name),+ }).collect();
        let missing: Vec<&str> = [$($name),+].into_iter().filter(|n| !seen.contains(n)).collect();
        assert!(missing.is_empty(), "add a sample to crates/lw-store/src/compat_tests/ for: {missing:?}");
    }};
}

#[test]
fn the_samples_have_every_record_and_event_kind() {
    use Record as R;
    every_variant!(records(),
        R::Sample(_) => "sample", R::Event(_) => "event", R::Wifi(_) => "wifi", R::Survey { .. } => "survey",
        R::ChannelLoad(_) => "channel_load", R::Scan(_) => "scan", R::Speed(_) => "speed",
        R::Heartbeat { .. } => "heartbeat", R::Host(_) => "host", R::Router(_) => "router", R::Lan(_) => "lan",
        R::Unknown => "unknown",
        R::Counters(_) => "counters",
    );
    use EventKind as E;
    let events: Vec<EventKind> = path_events().into_iter().chain(run_events()).collect();
    every_variant!(events,
        E::Start { .. } => "start", E::Stop { .. } => "stop", E::StateChange { .. } => "state_change",
        E::VerdictChange { .. } => "verdict_change", E::LinkChange { .. } => "link_change", E::Roam { .. } => "roam",
        E::ChannelChange { .. } => "channel_change", E::ClockJump { .. } => "clock_jump",
        E::SuspendGap { .. } => "suspend_gap", E::DroppedRecords { .. } => "dropped_records",
        E::TaskRestart { .. } => "task_restart", E::DiskPressure { .. } => "disk_pressure", E::Note { .. } => "note",
        E::Reconnect { .. } => "reconnect", E::WifiDisconnect { .. } => "wifi_disconnect",
        E::HostAlert { .. } => "host_alert", E::Security { .. } => "security", E::NetworkInfo { .. } => "network_info",
        E::Rtnl(_) => "rtnl",
        E::DhcpLease { .. } => "dhcp_lease",
        E::Uevent(_) => "uevent",
        E::NetworkChange(_) => "network_change",
        E::Unknown => "unknown",
        E::Retention(_) => "retention",
        E::LogFact(_) => "log_fact",
        E::Readiness { .. } => "readiness",
        E::EvidenceLevel(_) => "evidence_level",
        E::PathTrace(_) => "path_trace",
        E::Pmtu(_) => "pmtu",
        E::Mark(_) => "mark",
        E::Manager(_) => "manager",
        E::PublicAddr(_) => "public_addr",
        E::Signals(_) => "signals",
        E::ReaderState(_) => "reader_state",
        E::RadioNotice(_) => "radio_notice",
        E::LateReply(_) => "late_reply",
        E::ReplyTtl(_) => "reply_ttl",
        E::RouterFacts(_) => "router_facts",
    );
}
