//! What measured a path: the network adapter, its driver and the kernel (task 0662,
//! docs/design/measurer-quality.md section 5.5). Two sessions are of one measuring device only when
//! this is known for both. Two devices of one model have equal values here: `host_id` tells them apart.
//!
//! It never holds a serial number, a MAC, a USB path or a bus address. `iface` is the name of the
//! path, as in `targets`: a name made from a MAC goes out only as its alias.

use serde::{Deserialize, Serialize};

/// The adapter of one path, as one read found it. It holds from `since` until the next entry of
/// the same `iface`. That one can have equal values: it is the first read of a later run. `None` is "not read", never "there is none" and never an empty text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterId {
    pub iface: String,
    /// The time of the read, by the clock of the host.
    pub since: chrono::DateTime<chrono::Utc>,
    /// The kernel release. It is here and not beside the list: one session goes on after a reboot into another kernel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kernel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver: Option<String>,
    /// The version that the driver module gives. Most drivers of the kernel itself give none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver_version: Option<String>,
    /// The bus as the kernel names it (`pci`, `usb`, `sdio`, `platform`), or [`AdapterId::VIRTUAL`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bus: Option<String>,
    /// The number of the vendor: 4 hex digits in lower case. A platform device has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    /// The number of the device model of that vendor, in the same form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// Wi-Fi only: how many antennas the radio has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub antennas: Option<u32>,
}

impl AdapterId {
    /// The `bus` of an interface without a device (a bridge, a tunnel, loopback).
    pub const VIRTUAL: &'static str = "virtual";

    /// Whether two reads of one path gave the same values. The time of the read does not count.
    pub fn same_values(&self, other: &Self) -> bool {
        Self { since: other.since, ..self.clone() } == *other
    }
}

#[cfg(test)]
mod tests {
    use crate::{AdapterId, SessionMeta};

    /// A `meta.json` of a version before task 0662.
    const OLD_META: &str =
        r#"{"v":1,"session":"s","started":"2026-12-01T00:00:00Z","host":"h","version":"0.13.0","point":null,"label":null,"config":{}}"#;

    fn meta(adapters: serde_json::Value) -> SessionMeta {
        let mut m: serde_json::Value = serde_json::from_str(OLD_META).unwrap();
        m["adapters"] = adapters;
        serde_json::from_value(m).unwrap()
    }

    /// Each row: the stored list, the path and the time that a reader asks for, and the driver: the
    /// outer `None` is "adapter not known", `Some(None)` is a known read without a driver.
    #[test]
    fn an_adapter_is_known_only_from_its_first_read_on() {
        let first = serde_json::json!({"iface": "eth0", "since": "2026-12-01T01:00:00Z", "driver": "one"});
        let later = serde_json::json!({"iface": "eth0", "since": "2026-12-01T03:00:00Z", "driver": "two", "from_a_newer_version": 1});
        let bare = serde_json::json!({"iface": "tun0", "since": "2026-12-01T01:00:00Z"});
        let list = serde_json::json!([first, bare, later]);
        let rows = [
            ("a session before the field", serde_json::json!([]), "eth0", "02:00", None),
            ("before the first read", list.clone(), "eth0", "00:30", None),
            ("after the first read", list.clone(), "eth0", "02:00", Some(Some("one"))),
            ("after the change", list.clone(), "eth0", "04:00", Some(Some("two"))),
            ("another path", list.clone(), "eth1", "04:00", None),
            ("a read that gave no driver", list, "tun0", "04:00", Some(None)),
        ];
        for (case, stored, iface, at, want) in rows {
            let m = meta(stored);
            let at = format!("2026-12-01T{at}:00Z").parse().unwrap();
            assert_eq!(m.adapter_at(iface, at).map(|a| a.driver.as_deref()), want, "{case}");
        }
    }

    /// An old session has no adapter at any time, and it is written back without the field.
    #[test]
    fn an_old_meta_says_not_known_and_stays_the_same_bytes() {
        let m: SessionMeta = serde_json::from_str(OLD_META).unwrap();
        assert_eq!(m.adapter_at("eth0", chrono::DateTime::<chrono::Utc>::MAX_UTC), None);
        assert!(!serde_json::to_string(&m).unwrap().contains("adapters"));
    }

    /// A value that was not read has no key: it is not an empty name.
    #[test]
    fn a_value_that_was_not_read_is_not_written() {
        let a: AdapterId = serde_json::from_str(r#"{"iface":"eth0","since":"2026-12-01T00:00:00Z"}"#).unwrap();
        assert_eq!(serde_json::to_string(&a).unwrap(), r#"{"iface":"eth0","since":"2026-12-01T00:00:00Z"}"#);
        let later = AdapterId { since: chrono::DateTime::<chrono::Utc>::MAX_UTC, ..a.clone() };
        assert!(a.same_values(&later));
        assert!(!a.same_values(&AdapterId { driver: Some("x".into()), ..later }));
    }
}
