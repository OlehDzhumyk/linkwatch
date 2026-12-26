//! The guest rules of the meta of a session, and of the network that a session names.

use super::scrub_value;
use crate::api::guest_names::GuestNames;
use crate::model::{AdapterId, NetworkFingerprint, PathTarget, SessionMeta};

/// The meta of a session (task 0491): the owner note (free text: it may name a place or a person),
/// the addresses of the network and of each path, the SSID of a path. The config gets the form
/// rule. The label goes; the point and the session id become those of `names` (task 0840). The signal
/// set stays: it holds codes only (task 0626). Of an adapter the driver, the bus, the numbers and the antennas
/// stay; the kernel release and the driver version do not: they tell which holes this host has (task 0662).
pub(in crate::api) fn strip_meta(m: &mut SessionMeta, names: &GuestNames) {
    let SessionMeta {
        v: _,
        session,
        started: _,
        host: _,
        version: _,
        point,
        label,
        note,
        config,
        host_id: _,
        tz_offset_s: _,
        clock_synced: _,
        network,
        targets,
        signals: _,
        adapters,
    } = m;
    (*label, *note) = (None, None);
    *session = names.session_id(session);
    point.iter_mut().for_each(|p| *p = names.place(p).into());
    names.hide_value(config);
    scrub_value(config);
    network.iter_mut().for_each(drop_network_addresses);
    for t in targets {
        let PathTarget { iface: _, role: _, gateway_ip, gateway_mac, subnet: _, ssid } = t;
        (*gateway_ip, *gateway_mac, *ssid) = (None, None, None);
    }
    for a in adapters {
        let AdapterId { iface: _, since: _, kernel, driver: _, driver_version, bus: _, vendor: _, device: _, antennas: _ } = a;
        (*kernel, *driver_version) = (None, None);
    }
}

/// The gateway address and MAC, the BSSIDs and the ISP hop. The subnet stays: a LAN prefix that
/// many homes share.
pub(super) fn drop_network_addresses(f: &mut NetworkFingerprint) {
    let NetworkFingerprint { gateway_ip, gateway_mac, subnet: _, bssids, isp_hop } = f;
    (*gateway_ip, *gateway_mac, *isp_hop) = (None, None, None);
    bssids.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::guest_view::{alias_names, events::strip_event};
    use crate::model::{EventKind, Platform, Signal, SignalMissing, SignalSet};

    /// Task 0626: a guest sees which signals a session lacks, in the meta and in the event.
    #[test]
    fn a_guest_sees_the_signal_set() {
        let set = SignalSet {
            platform: Platform::Macos,
            given: [Signal::Link].into(),
            missing: [(Signal::WifiId, SignalMissing::Permission)].into(),
        };
        let mut ev = EventKind::Signals(set.clone());
        strip_event(&mut ev, &GuestNames::default());
        assert_eq!(ev, EventKind::Signals(set.clone()));
        let mut meta = SessionMeta { signals: Some(set.clone()), ..crate::test_util::meta_at("s", None, chrono::DateTime::UNIX_EPOCH) };
        strip_meta(&mut meta, &GuestNames::default());
        assert_eq!(meta.signals, Some(set));
    }

    /// Task 0662: of an adapter a guest gets the driver, the bus, the numbers, the antennas and the
    /// path by its alias; no kernel release and no driver version.
    #[test]
    fn a_guest_sees_the_model_of_an_adapter_only() {
        let stored = serde_json::json!({
            "iface": "wlx020000000001", "since": "2026-12-01T00:00:00Z", "kernel": "6.8.0-1-test", "driver": "mt7921u",
            "driver_version": "1.2", "bus": "usb", "vendor": "0e8d", "device": "7961", "antennas": 2
        });
        let mut meta = SessionMeta {
            adapters: vec![serde_json::from_value(stored).unwrap()],
            ..crate::test_util::meta_at("s", None, chrono::DateTime::UNIX_EPOCH)
        };
        strip_meta(&mut meta, &GuestNames::default());
        let mut seen = serde_json::to_value(&meta).unwrap();
        alias_names(&mut seen);
        let want = serde_json::json!({
            "iface": "wifi-usb", "since": "2026-12-01T00:00:00Z", "driver": "mt7921u", "bus": "usb", "vendor": "0e8d",
            "device": "7961", "antennas": 2
        });
        assert_eq!(seen["adapters"], serde_json::json!([want]));
    }
}
