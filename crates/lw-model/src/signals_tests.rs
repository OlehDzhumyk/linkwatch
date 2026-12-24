use super::*;
use crate::{Envelope, EventKind, Record, SCHEMA_VERSION, SessionMeta};
use serde_json::json;

/// The stored names (docs/design/platform-signals.md §2, `ipv6` of §5.2, `probe_host_delay` of task
/// 0641 and `tcp_info` of task 0642): a rename loses the signal of each old session.
const NAMES: [&str; 27] = [
    "suspend",
    "driver_reset",
    "throttling",
    "low_memory",
    "power_save",
    "scan_external",
    "clock_jump",
    "clock_sync",
    "traffic",
    "cpu",
    "temperature",
    "link",
    "link_events",
    "wifi_signal",
    "wifi_channel",
    "wifi_id",
    "wifi_busy",
    "wifi_retries",
    "wifi_beacon_loss",
    "wifi_disconnect",
    "gateway_mac",
    "lease",
    "resolvers",
    "isp_hop",
    "ipv6",
    "probe_host_delay",
    "tcp_info",
];

/// `meta.json` of a session before the field, as the writer wrote it.
const OLD_META: &str =
    r#"{"v":1,"session":"s","started":"2026-03-01T12:00:00Z","host":"h","version":"1.1.1","config":{},"clock_synced":true}"#;

fn meta(signals: serde_json::Value) -> SessionMeta {
    let mut m: serde_json::Value = serde_json::from_str(OLD_META).unwrap();
    m["signals"] = signals;
    serde_json::from_value(m).unwrap()
}

#[test]
fn every_signal_has_its_stored_name_and_is_in_the_list() {
    let written: Vec<String> = Signal::ALL.iter().map(|s| serde_json::to_value(s).unwrap().as_str().unwrap().into()).collect();
    assert_eq!(written, NAMES);
    // The derived reader names every variant in its error: a signal that is not in `ALL` shows here.
    let err = serde_json::from_value::<Signal>(json!("from_a_newer_version")).unwrap_err().to_string();
    let known: Vec<&str> = err.split('`').skip(3).step_by(2).collect();
    assert_eq!(known, NAMES, "{err}");
}

/// A Linux session writes no field: the same bytes as before, and the full set.
#[test]
fn a_meta_without_the_field_gives_every_signal_and_is_written_back_unchanged() {
    let m: SessionMeta = serde_json::from_str(OLD_META).unwrap();
    for s in Signal::ALL {
        assert_eq!(m.missing_signal(s), None, "{s:?}");
    }
    assert_eq!(serde_json::to_string(&m).unwrap(), OLD_META);
}

/// Each row: the stored set, and what a reader gets for `driver_reset`. `None`: the signal is given.
#[test]
fn a_signal_is_given_only_when_the_set_says_so() {
    use SignalMissing::*;
    let rows = [
        ("given", json!({"platform": "macos", "given": ["driver_reset"], "missing": {}}), None),
        ("missing with a reason", json!({"platform": "macos", "given": [], "missing": {"driver_reset": "not_built"}}), Some(NotBuilt)),
        ("in neither list", json!({"platform": "macos", "given": ["link"], "missing": {"power_save": "platform"}}), Some(Other)),
        (
            "in both lists",
            json!({"platform": "macos", "given": ["driver_reset"], "missing": {"driver_reset": "permission"}}),
            Some(Permission),
        ),
        ("a reason of a newer version", json!({"platform": "macos", "given": [], "missing": {"driver_reset": "Planted"}}), Some(Other)),
        ("empty lists", json!({"platform": "macos", "given": [], "missing": {}}), Some(Other)),
        ("an empty set", json!({}), Some(Other)),
    ];
    for (case, set, want) in rows {
        assert_eq!(meta(set).missing_signal(Signal::DriverReset), want, "{case}");
    }
}

/// A name of a later version is ignored; the session and the rest of its set are read.
#[test]
fn an_unknown_name_is_ignored_and_the_session_is_read() {
    let m =
        meta(json!({"platform": "plan9", "given": ["link", "vpn_route"], "missing": {"power_source": "platform", "wifi_id": "no_device"}}));
    let want =
        SignalSet { platform: Platform::Other, given: [Signal::Link].into(), missing: [(Signal::WifiId, SignalMissing::NoDevice)].into() };
    assert_eq!(m.signals, Some(want));
}

/// The set is written as the design document shows it, in `meta.json` and as an event line.
#[test]
fn the_set_is_stored_in_the_documented_form() {
    let stored = json!({
        "platform": "macos",
        "given": ["clock_jump", "traffic", "link"],
        "missing": {"suspend": "not_built", "driver_reset": "platform", "wifi_busy": "no_device", "wifi_id": "permission", "cpu": "other"}
    });
    let m = meta(stored.clone());
    assert_eq!(serde_json::to_value(&m).unwrap()["signals"], stored);

    let env = Envelope {
        v: SCHEMA_VERSION,
        run: "r".into(),
        seq: 1,
        ts: m.started,
        mono_ns: 0,
        rec: Record::Event(EventKind::Signals(m.signals.unwrap())),
    };
    let line = serde_json::to_string(&env).unwrap();
    assert_eq!(Envelope::from_line(line.as_bytes()), Ok(env));
    let mut line: serde_json::Value = serde_json::from_str(&line).unwrap();
    let fields = line.as_object_mut().unwrap();
    fields.retain(|k, _| ["platform", "given", "missing", "type", "kind"].contains(&k.as_str()));
    assert_eq!((fields.remove("type"), fields.remove("kind")), (Some(json!("event")), Some(json!("signals"))));
    assert_eq!(line, stored);
}
