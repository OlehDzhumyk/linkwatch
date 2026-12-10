//! DHCP lease facts of the event `dhcp_lease` (task 0425): roles and times only. A stored lease
//! has no host name, domain, client id, MAC or LAN address (docs/design/EVIDENCE-AND-CANARY.md 2.3).

use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

/// The DHCP client whose file gave the lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeaseSource {
    Networkd,
    /// The internal client of NetworkManager. A current version stores the own address only, so
    /// the server, the DNS list and the times are unknown.
    NetworkManager,
    Dhclient,
    Dhcpcd,
    /// A client this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// What an address of a lease is, seen from the measuring host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HostRole {
    /// The measuring host itself.
    #[serde(rename = "self")]
    Own,
    /// The router that the lease or the default route names.
    Gateway,
    /// An address of a home or carrier network (`Ipv4Scope::is_lan`): private, link-local, shared
    /// (CGNAT). No address is stored.
    Lan,
    /// An address that is neither global nor of a LAN (task 0486 r2): "this network",
    /// documentation, benchmarking, multicast, broadcast, reserved. A DHCP server that gives one is
    /// broken or hostile. No address is stored.
    Reserved,
    /// A global address (`Ipv4Scope::is_global`).
    Public,
    /// A role this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

impl HostRole {
    /// The role of an address that is neither the host nor the gateway: the one rule of the
    /// lease roles and of the DNS server role in a bundle (task 0486 r1 f5, r3).
    pub fn of_scope(scope: crate::Ipv4Scope) -> Self {
        if scope.is_global() {
            Self::Public
        } else if scope.is_lan() {
            Self::Lan
        } else {
            Self::Reserved
        }
    }
}

/// One server of a lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LeaseHost {
    pub role: HostRole,
    /// Stored for the role `public` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addr: Option<Ipv4Addr>,
}

/// The lease of one interface. An absent field is unknown (the file does not state it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LeaseInfo {
    pub source: LeaseSource,
    /// The DHCP server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<LeaseHost>,
    /// The DNS servers of the lease, in the order of the file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<LeaseHost>>", optional))]
    pub dns: Vec<LeaseHost>,
    /// The start of the lease: the time that the file states, else the time of its last write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<chrono::DateTime<chrono::Utc>>,
    /// Lease time, renewal time (T1) and rebinding time (T2), in seconds from `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renew_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebind_s: Option<u64>,
}

impl LeaseInfo {
    /// Sets `start` from a file or system time, so a reader needs no time library.
    pub fn started(mut self, at: Option<std::time::SystemTime>) -> Self {
        self.start = at.map(Into::into);
        self
    }
}

/// What differs from the last lease that was seen on the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeaseField {
    Server,
    /// The own address that the server gave (the address is not stored).
    Address,
    Dns,
    /// A field this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// Why no lease was seen. Unknown, never "no lease".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeaseNotSeen {
    NoFile,
    NoPermission,
    /// A file is there and cannot be read as a lease.
    Unreadable,
    /// The newest lease file states the start of its lease, and the lease time has passed.
    Expired,
    /// A reason this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// The event `dhcp_lease`: the DHCP lease of one interface (task 0425), from the file of its
/// client. Written for the first read of a run, then only on a change (server, own address, DNS
/// list) and when the lease is no longer seen or seen again. A renewal is no change. Never periodic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct DhcpLeaseEvent {
    pub iface: String,
    /// None: not seen (`not_seen` says why).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<LeaseInfo>,
    /// Against the last lease that was seen. Empty: the first read, or seen again as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<LeaseField>>", optional))]
    pub changed: Vec<LeaseField>,
    /// The server before, when `changed` has `server`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_server: Option<LeaseHost>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_seen: Option<LeaseNotSeen>,
}

#[cfg(test)]
mod tests {
    use crate::{DhcpLeaseEvent, EventKind, HostRole, LeaseField, LeaseHost, LeaseInfo, LeaseNotSeen, LeaseSource, Record};

    /// The stored lines of `dhcp_lease`, byte for byte: with every field, and with none that may be absent.
    #[test]
    fn the_stored_lines() {
        let host = LeaseHost { role: HostRole::Public, addr: Some([9, 9, 9, 9].into()) };
        let lease = LeaseInfo {
            source: LeaseSource::Networkd,
            server: Some(host),
            dns: vec![host],
            start: chrono::DateTime::from_timestamp(1_800_000_000, 0),
            lease_s: Some(3),
            renew_s: Some(1),
            rebind_s: Some(2),
        };
        let full = EventKind::DhcpLease(DhcpLeaseEvent {
            iface: "wlan0".into(),
            lease: Some(lease),
            changed: vec![LeaseField::Server],
            prev_server: Some(LeaseHost { role: HostRole::Own, addr: None }),
            not_seen: Some(LeaseNotSeen::NoFile),
        });
        let bare =
            EventKind::DhcpLease(DhcpLeaseEvent { iface: "wlan0".into(), lease: None, changed: vec![], prev_server: None, not_seen: None });
        const FULL: &str = concat!(
            r#"{"type":"event","kind":"dhcp_lease","iface":"wlan0","lease":{"source":"networkd","server":{"role":"public","addr":"9.9.9.9"},"#,
            r#""dns":[{"role":"public","addr":"9.9.9.9"}],"start":"2027-01-15T08:00:00Z","lease_s":3,"renew_s":1,"rebind_s":2},"#,
            r#""changed":["server"],"prev_server":{"role":"self"},"not_seen":"no_file"}"#
        );
        for (event, line) in [(full, FULL), (bare, r#"{"type":"event","kind":"dhcp_lease","iface":"wlan0"}"#)] {
            let record = Record::Event(event);
            assert_eq!(serde_json::to_string(&record).unwrap(), line);
            assert_eq!(serde_json::from_str::<Record>(line).unwrap(), record);
        }
    }
}
