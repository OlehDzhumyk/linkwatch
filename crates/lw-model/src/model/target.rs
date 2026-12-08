//! What network a session measures: the host fingerprint of the session, and the target of each path
//! (task 0442, docs/design/target-network.md). The rule "same network" is `lw_core::target_network`.

use super::IfaceRole;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr};

/// Identifying network fingerprint used to match sessions recorded on the same network.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct NetworkFingerprint {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway_ip: Option<Ipv4Addr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway_mac: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subnet: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub bssids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isp_hop: Option<Ipv4Addr>,
}

/// The network one path measures: read at session start, stored in `meta.json` (`targets`). Every
/// field is optional: a path down or an empty ARP entry gives no value, and no value never splits.
/// BSSID is not here: it changes on roaming inside one network. No ts binding: no API type holds
/// it yet (task 0442 round 3 adds one with the API field).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathTarget {
    pub iface: String,
    pub role: IfaceRole,
    /// The default gateway of the path; IPv6 for an IPv6-only path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway_ip: Option<IpAddr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway_mac: Option<String>,
    /// The subnet of the path in CIDR form, e.g. "192.0.2.0/24".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subnet: Option<String>,
    /// Wi-Fi only. The key is `ssid`, so the Strict support pack masks it (`[hidden-ssid]`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssid: Option<String>,
}

/// The step of the rule that decided (design §3): SSID, then gateway MAC, then gateway IP + subnet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TargetStep {
    Ssid,
    GatewayMac,
    GatewayIpSubnet,
}

/// Whether two targets of one path are one network. `Unknown` never splits a session and never
/// blocks a continue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TargetMatch {
    Same(TargetStep),
    Different(TargetStep),
    Unknown,
}

/// The payload of `EventKind::NetworkChange`: one path joined another network during a run. It
/// stores no address, MAC or SSID, only the path and the rule step that decided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NetworkChange {
    pub iface: String,
    pub step: TargetStep,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EventKind, Record};

    #[test]
    fn a_network_change_round_trips_and_an_old_reader_keeps_the_line() {
        let ev = Record::Event(EventKind::NetworkChange(NetworkChange { iface: "wlo1".into(), step: TargetStep::GatewayMac }));
        let line = serde_json::to_string(&ev).unwrap_or_default();
        assert_eq!(line, r#"{"type":"event","kind":"network_change","iface":"wlo1","step":"gateway_mac"}"#);
        assert_eq!(serde_json::from_str::<Record>(&line).ok(), Some(ev));
        // A reader before task 0442 does not know the kind: it reads `Unknown`, as a newer kind does.
        let newer = r#"{"type":"event","kind":"from_a_newer_version","iface":"wlo1"}"#;
        assert_eq!(serde_json::from_str::<Record>(newer).ok(), Some(Record::Event(EventKind::Unknown)));
    }

    #[test]
    fn an_empty_target_writes_only_the_path() {
        let t =
            PathTarget { iface: "eth0".into(), role: IfaceRole::Ethernet, gateway_ip: None, gateway_mac: None, subnet: None, ssid: None };
        assert_eq!(serde_json::to_string(&t).unwrap_or_default(), r#"{"iface":"eth0","role":"ethernet"}"#);
    }
}
