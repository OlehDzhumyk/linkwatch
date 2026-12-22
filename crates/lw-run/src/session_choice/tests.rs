//! The start rule with the network (design §4): a table in a temp dir. Placeholders only.

use super::*;
use serde_json::json;

const MAC_A: &str = "02:00:00:00:00:01";
const STORED: &str = "20261208T010203Z";

fn wifi(ssid: Option<&str>, known: bool) -> PathTarget {
    PathTarget {
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        gateway_ip: known.then(|| "192.0.2.1".parse().ok()).flatten(),
        gateway_mac: known.then(|| MAC_A.into()),
        subnet: known.then(|| "192.0.2.0/24".into()),
        ssid: ssid.map(Into::into),
    }
}

/// A data dir with one unfinished session (no summary.json): all keys but the network match.
fn data_dir_with(targets: Vec<PathTarget>) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let meta = SessionMeta {
        v: SCHEMA_VERSION,
        session: STORED.into(),
        started: chrono::Utc::now() - chrono::Duration::hours(1),
        host: "h".into(),
        version: "0.0.0".into(),
        point: None,
        label: None,
        note: None,
        config: json!({}),
        host_id: None,
        tz_offset_s: None,
        clock_synced: None,
        network: None,
        targets,
        signals: None,
        adapters: Vec::new(),
    };
    std::fs::create_dir(d.path().join(STORED)).unwrap();
    std::fs::write(d.path().join(STORED).join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();
    d
}

#[test]
fn the_start_rule_with_the_network() {
    let home = wifi(Some("TestNet"), true);
    #[rustfmt::skip]
    let rows: Vec<(&str, Vec<PathTarget>, Vec<PathTarget>, bool)> = vec![
        ("(a) stored SSID TestNet, now OtherNet, all other keys equal: new session", vec![home.clone()], vec![wifi(Some("OtherNet"), true)], false),
        ("(b) stored meta without targets (before 0442): continues", Vec::new(), vec![wifi(Some("OtherNet"), true)], true),
        ("the same target continues", vec![home.clone()], vec![home.clone()], true),
        ("path down now (no fields): continues", vec![home.clone()], vec![wifi(None, false)], true),
        ("MAC not yet known at start, SSID equal: continues", vec![wifi(Some("TestNet"), false)], vec![home.clone()], true),
    ];
    for (case, stored, now, continues) in rows {
        let d = data_dir_with(stored);
        let c = choose_session(d.path(), &SessionRequest::default(), false, &json!({}), &now);
        assert_eq!(c.id == STORED, continues, "{case}: {c:?}");
        // One note names the old session, only when the network alone opened the new one.
        let note = c.network_note.as_deref().unwrap_or_default();
        assert_eq!(note.contains(STORED), !continues, "{case}: {c:?}");
        if !continues {
            assert!(note.contains("wlo1") && note.contains("SSID"), "{case}: {note}");
        }
    }
}

#[test]
fn a_continued_session_keeps_its_target_and_fills_empty_fields() {
    let d = data_dir_with(vec![wifi(Some("TestNet"), false)]);
    let c = choose_session(d.path(), &SessionRequest::default(), false, &json!({}), &[wifi(Some("TestNet"), true)]);
    assert_eq!(c.id, STORED);
    assert_eq!(c.targets, [wifi(Some("TestNet"), true)]);
}

/// Task 0648: an old `meta.json` with the placeholder of macOS as the router MAC. The session goes on,
/// the first real MAC fills the target, and a later placeholder changes nothing.
#[test]
fn a_stored_placeholder_mac_is_filled_and_never_opens_a_new_session() {
    let with = |mac: &str| PathTarget { gateway_mac: Some(mac.into()), ..wifi(Some("TestNet"), true) };
    let hidden = with("02:00:00:00:00:00");
    for (case, stored, now) in [("stored", hidden.clone(), with(MAC_A)), ("now", with(MAC_A), hidden)] {
        let d = data_dir_with(vec![stored]);
        let c = choose_session(d.path(), &SessionRequest::default(), false, &json!({}), &[now]);
        assert_eq!((c.id.as_str(), c.targets), (STORED, vec![with(MAC_A)]), "the placeholder is {case}");
    }
}

#[test]
fn another_point_opens_a_new_session_with_no_network_note() {
    let d = data_dir_with(vec![wifi(Some("TestNet"), true)]);
    let req = SessionRequest { point: Some("Desk".into()), ..Default::default() };
    let c = choose_session(d.path(), &req, false, &json!({}), &[wifi(Some("OtherNet"), true)]);
    assert_ne!(c.id, STORED);
    assert_eq!(c.network_note, None);
}

/// Each row of the list names a key of this package inside a measurement section, the version that
/// added it, and a value this package reads for it; a stored config without the key gets that value.
#[test]
fn each_key_that_may_be_absent_is_a_measurement_key_with_a_readable_value() {
    let full = crate::config_json(&Config::default());
    for key in &MAY_BE_ABSENT {
        assert!(MEASUREMENT_KEYS.iter().any(|m| key.pointer.starts_with(&format!("{m}/"))), "{}", key.pointer);
        assert!(!key.since.is_empty(), "{}", key.pointer);
        let (section, name) = key.pointer.rsplit_once('/').unwrap();
        let mut old = full.clone();
        old.pointer_mut(section).and_then(serde_json::Value::as_object_mut).unwrap().remove(name).expect("a key this package writes");
        let filled = with_absent_keys(&old);
        let equals: serde_json::Value = serde_json::from_str(key.equals).unwrap();
        assert_eq!(filled.pointer(key.pointer), Some(&equals), "{}", key.pointer);
        let read: Config = serde_json::from_value(filled).unwrap_or_else(|e| panic!("{}: {e}", key.pointer));
        assert_eq!(crate::config_json(&read).pointer(key.pointer), Some(&equals), "{}", key.pointer);
    }
}

/// The measurement sections of the default config as the 1.0.0 package stored them (`meta.json`).
fn stored_by_1_0_0() -> serde_json::Value {
    json!({
        "interfaces": [],
        "targets": {
            "gateway": null, "isp_hop": null, "isp_hop_auto": true,
            "internet": ["1.1.1.1", "8.8.8.8", "9.9.9.9"], "tcp": ["1.1.1.1:443", "8.8.8.8:443"],
            "dns_servers": [], "dns_name": "example.com", "ipv6": "auto",
            "internet6": ["2606:4700:4700::1111", "2001:4860:4860::8888", "2620:fe::fe"],
            "tcp6": ["[2606:4700:4700::1111]:443", "[2001:4860:4860::8888]:443"],
        },
        "intervals": {"probe_ms": 1000, "probe_timeout_ms": 900, "dns_s": 10, "tcp_s": 5},
        "classify": {
            "debounce_s": null, "window_s": null, "debounce": null, "window": null,
            "degraded_loss_pct": 2.0, "degraded_gw_rtt_ms": 50.0, "degraded_net_rtt_ms": 150.0,
        },
    })
}

/// Task 0598: 1.1.0 added `targets.stun`. An upgrade with the default config keeps the session; a
/// STUN server or another target set at the upgrade opens a new one.
#[test]
fn an_upgrade_from_1_0_0_keeps_the_session_only_with_the_same_measurement() {
    let now = |set: fn(&mut Config)| {
        let mut c = Config::default();
        set(&mut c);
        crate::config_json(&c)
    };
    let old = stored_by_1_0_0();
    assert!(same_measurement(&old, &now(|_| {})), "the default config of both packages");
    assert!(!same_measurement(&old, &now(|c| c.targets.stun = vec![([192, 0, 2, 7], 3478).into()])), "a STUN server is new");
    assert!(!same_measurement(&old, &now(|c| c.targets.internet.truncate(2))), "another target list");
}
