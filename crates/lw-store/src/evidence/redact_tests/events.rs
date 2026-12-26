//! The bundle copy of the events.

use super::*;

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
