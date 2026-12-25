//! A state or reason code that a network manager sends on the D-Bus system bus (task 0426): the
//! payload of `EventKind::Manager`.
//!
//! The event time is the envelope `ts` (milliseconds): the time the reader got the signal.
//! Redaction at write time: an event holds codes only. No D-Bus object path, connection name or
//! id, SSID, BSSID, MAC or address is stored. An interface name is stored only for a monitored
//! interface; a signal about another interface gives no event.

use crate::IfaceRole;
use serde::{Deserialize, Serialize};

/// The program that sent the signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ManagerSource {
    NetworkManager,
    WpaSupplicant,
    Iwd,
    /// systemd-networkd.
    Networkd,
    #[serde(other)]
    Other,
}

/// What the event says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ManagerChange {
    /// NetworkManager `Device.StateChanged`: `new_state`, `old_state` and `reason` (NM codes).
    DeviceState,
    /// wpa_supplicant `DisconnectReason`: `disconnect_reason`.
    Disconnect,
    /// wpa_supplicant, one signal about a connection: a refused one (`auth_status`, `assoc_status`) or a roam that
    /// ended well (`roam_ms`). A version before task 0677 reads it as `other`.
    ConnectStatus,
    /// iwd `Station.State`: `state`.
    StationState,
    /// systemd-networkd `Link.OperationalState`: `state`.
    LinkState,
    /// The program got its bus name (it started or started again).
    ServiceUp,
    /// The program lost its bus name (it stopped or crashed).
    ServiceDown,
    /// The source could not be read: its events are unknown, not absent. `why` gives the reason.
    NotSeen,
    /// Events are missing here: the bus connection ended, or signals were not stored (see `lost`).
    Gap,
    /// A change this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// Why a source was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ManagerNotSeen {
    /// No system bus, or the connection failed.
    NoBus,
    /// The bus policy does not let this user talk to the program (`AccessDenied`).
    Permission,
    /// The program does not run (its bus name has no owner).
    NotRunning,
    /// This system is not Linux.
    NotLinux,
    #[serde(other)]
    Other,
}

/// A state name of iwd (`Station.State`) or systemd-networkd (`Link.OperationalState`), as a
/// fixed code. A name that is not in this list is `other`: no free text is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ManagerState {
    Connected,
    Disconnected,
    Connecting,
    Disconnecting,
    Roaming,
    Missing,
    Off,
    NoCarrier,
    Dormant,
    DegradedCarrier,
    Carrier,
    Degraded,
    Enslaved,
    Routable,
    #[serde(other)]
    Other,
}

impl ManagerState {
    /// The code of a state name of iwd or networkd (`no-carrier` is `NoCarrier`).
    pub fn from_name(name: &str) -> Self {
        match name {
            "connected" => Self::Connected,
            "disconnected" => Self::Disconnected,
            "connecting" => Self::Connecting,
            "disconnecting" => Self::Disconnecting,
            "roaming" => Self::Roaming,
            "missing" => Self::Missing,
            "off" => Self::Off,
            "no-carrier" => Self::NoCarrier,
            "dormant" => Self::Dormant,
            "degraded-carrier" => Self::DegradedCarrier,
            "carrier" => Self::Carrier,
            "degraded" => Self::Degraded,
            "enslaved" => Self::Enslaved,
            "routable" => Self::Routable,
            _ => Self::Other,
        }
    }
}

/// One signal of a network manager, or a state of the reader (`not_seen`, `gap`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct ManagerEvent {
    pub source: ManagerSource,
    pub change: ManagerChange,
    /// The monitored interface. None: the event is about the program or the reader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<IfaceRole>,
    /// `device_state`: the NetworkManager device state (`NMDeviceState`), new and old.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_state: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_state: Option<u32>,
    /// `device_state`: the NetworkManager reason (`NMDeviceStateReason`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<u32>,
    /// `disconnect`: the IEEE 802.11 reason code; negative when this host ended the link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disconnect_reason: Option<i32>,
    /// `connect_status`: the IEEE 802.11 status code of the last authentication answer (`AuthStatusCode`). Not each
    /// one is a refusal: with WPA3, 126 and 127 are a normal first step and 76 asks for a token. Absent: this signal
    /// had no such code, or it had 0 (success); with a `not_seen` event of the source it is not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_status: Option<u16>,
    /// `connect_status`: the IEEE 802.11 status code of an association that the access point or the driver refused
    /// (`AssocStatusCode`). Absent: as for `auth_status`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assoc_status: Option<u16>,
    /// `connect_status`: milliseconds from the start of the change to another access point of the same network until
    /// the connection was complete (`RoamTime`). Absent: this signal had no roam that ended well, never "a roam of 0 ms".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roam_ms: Option<u32>,
    /// `station_state`, `link_state`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ManagerState>,
    /// `not_seen` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<ManagerNotSeen>,
    /// `gap`: the signals that were not stored: over the rate bound, or the name of the device or the
    /// owner of the sender was not known. None: the count is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<u64>,
}

impl ManagerEvent {
    /// An event with no other field.
    pub fn new(source: ManagerSource, change: ManagerChange) -> Self {
        Self {
            source,
            change,
            iface: None,
            role: None,
            new_state: None,
            old_state: None,
            reason: None,
            disconnect_reason: None,
            auth_status: None,
            assoc_status: None,
            roam_ms: None,
            state: None,
            why: None,
            lost: None,
        }
    }

    /// The `gap` entry of `lost` events of a source that were not stored.
    pub fn gap(source: ManagerSource, lost: u64) -> Self {
        Self { lost: Some(lost), ..Self::new(source, ManagerChange::Gap) }
    }

    /// The `not_seen` entry of a source that could not be read.
    pub fn not_seen(source: ManagerSource, why: ManagerNotSeen) -> Self {
        Self { why: Some(why), ..Self::new(source, ManagerChange::NotSeen) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 0677: the words of the stored line, and no key for a code that did not come.
    #[test]
    fn a_connect_status_has_its_codes_and_leaves_out_the_absent_ones() {
        let line = r#"{"source":"wpa_supplicant","change":"connect_status","assoc_status":17}"#;
        let ev: ManagerEvent = serde_json::from_str(line).unwrap();
        assert_eq!(ev.change, ManagerChange::ConnectStatus);
        assert_eq!((ev.auth_status, ev.assoc_status, ev.roam_ms), (None, Some(17), None));
        assert_eq!(serde_json::to_string(&ev).unwrap(), line);
    }

    #[test]
    fn a_state_name_is_a_code_and_an_unknown_name_is_other() {
        assert_eq!(ManagerState::from_name("no-carrier"), ManagerState::NoCarrier);
        assert_eq!(ManagerState::from_name("routable"), ManagerState::Routable);
        assert_eq!(ManagerState::from_name("my home network"), ManagerState::Other);
        let json = serde_json::to_value(ManagerState::DegradedCarrier).unwrap();
        assert_eq!(json, "degraded_carrier");
    }

    #[test]
    fn a_newer_value_reads_as_other() {
        let ev: ManagerEvent = serde_json::from_str(r#"{"source":"connman","change":"rescan","state":"sleeping","why":"quota"}"#).unwrap();
        assert_eq!(ev.source, ManagerSource::Other);
        assert_eq!(ev.change, ManagerChange::Other);
        assert_eq!(ev.state, Some(ManagerState::Other));
        assert_eq!(ev.why, Some(ManagerNotSeen::Other));
    }
}
