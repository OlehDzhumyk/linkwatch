//! The event `router_facts` (task 0687): what the router says about itself over UPnP, next to its counters.
//!
//! These are answers of the router, not measurements: a router can say that its firewall is on when it is not.
//! No address, port, device or rule name is stored. Spec: docs/design/collection-inventory.md, V51 to V54.

use serde::{Deserialize, Serialize};

/// The kind of the internet connection, as `GetConnectionTypeInfo` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RouterConnection {
    /// `Unconfigured`: the router has no valid connection type.
    Unconfigured,
    /// `IP_Routed`: the router routes between the home and the internet. A router with PPPoE says this too.
    Routed,
    /// `IP_Bridged`: the box passes the frames on, so another device can be the router.
    Bridged,
    /// `DHCP_Spoofed`: the box has the PPP session, and gives its outside address to one device at home.
    DhcpSpoofed,
    /// `PPPoE_Bridged`: a device at home makes the PPPoE session.
    PppoeBridged,
    /// `PPTP_Relay`, `L2TP_Relay` or `PPPoE_Relay`: the box passes a PPP session on.
    Relay,
    /// A name that this version does not know. The text is not stored.
    #[serde(other)]
    Other,
}

/// Why one value of [`RouterFactsEvent`] is absent. The first three are "the router does not have it", the next
/// two are "not read". None of them means 0, "off" or "no rules".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NoFactCause {
    /// The description of the router does not have the service, or its search answer does not have the header.
    NotOffered,
    /// The router refused the request: the action does not exist there, or it is not permitted. linkwatch asks
    /// again only at the next start of a run, or when another router answers.
    Refused,
    /// An answer came, and it has no usable value: an empty text, another error, or a list of rules that repeats
    /// a rule, stops with an error or does not accept its first index.
    NoValue,
    /// No answer came in the time limit. The router, the link or this host can be the cause.
    NoAnswer,
    /// linkwatch did not ask: `router.upnp_url` is set, so there is no search; or linkwatch found another router, or
    /// this one again, less than one hour after the last request for a rule.
    NotAsked,
    /// A cause of a newer version.
    #[serde(other)]
    Other,
}

/// The cause of each absent value of one [`RouterFactsEvent`]. A value is in the event or has a cause here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct NoFacts {
    /// Why the last request for the outside address, before the end of this read, gave none. Absent: it gave one,
    /// and the event `public_addr` with the source `upnp` has its class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_addr: Option<NoFactCause>,
    /// Why `nat` is absent. Absent: the value is in the event, or an older version wrote the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nat: Option<NoFactCause>,
    /// Why `connection` is absent. Absent: as `nat`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<NoFactCause>,
    /// Why `idle_disconnect_s` is absent. Absent: as `nat`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_disconnect_s: Option<NoFactCause>,
    /// Why `port_rules` is absent. Absent: as `nat`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port_rules: Option<NoFactCause>,
    /// Why `ipv6_firewall` is absent. Absent: as `nat`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ipv6_firewall: Option<NoFactCause>,
    /// Why `ipv6_pinholes` is absent. Absent: as `nat`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ipv6_pinholes: Option<NoFactCause>,
    /// Why `restart_number` is absent. Absent: as `nat`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart_number: Option<NoFactCause>,
}

/// What the router says over UPnP: the full set, at the first whole read of each router and then only when a value
/// or a cause changes. All of it is from one router. One read each hour. A session without this event: not read.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct RouterFactsEvent {
    /// The path whose gateway is the router that answered; a wired path goes before Wi-Fi. Absent: no path of the run
    /// has it as its gateway now (`router.upnp_url` or `targets.gateway` can name another box, or the gateway changed
    /// and the old router still answers), or `router.upnp_url` has a host name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iface: Option<String>,
    /// The router says that address translation (NAT) is on. Absent: see `no_value`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nat: Option<bool>,
    /// The kind of the internet connection. Absent: see `no_value`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<RouterConnection>,
    /// Seconds without traffic after which the router ends the connection; 0: never. Absent: see `no_value`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_disconnect_s: Option<u32>,
    /// Count of the port rules that the router shows over UPnP; 0: the list is empty. A router can leave out the
    /// rules that a person made. Absent: see `no_value`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port_rules: Option<u32>,
    /// `port_rules` is the limit of one read (64), and there can be more rules: "at least 64". Absent is false.
    #[serde(default, skip_serializing_if = "super::is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub port_rules_at_least: bool,
    /// The router says that its IPv6 firewall is on. Absent: see `no_value`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ipv6_firewall: Option<bool>,
    /// The router says that a program at home may open the IPv6 firewall. Absent: see `no_value`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ipv6_pinholes: Option<bool>,
    /// `BOOTID.UPNP.ORG` of the last search answer: a number that the router should raise at each restart. It is
    /// not a proof: some routers never change it or start again at a low number, and linkwatch searches again only
    /// after three failed polls, so a short restart does not show. With
    /// a new number the other values can be from before the restart: they are up to one hour old. Absent: see `no_value`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart_number: Option<u32>,
    /// The cause of each absent value.
    #[serde(default, skip_serializing_if = "NoFacts::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<NoFacts>", optional))]
    pub no_value: NoFacts,
}

impl NoFacts {
    /// Each value is in the event: the line leaves the field out.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EventKind;
    use serde_json::json;

    /// A 0, "off" and an empty list are values in the line; an absent value has a cause and no key of its own.
    #[test]
    fn a_zero_is_a_value_and_an_absent_value_has_a_cause() {
        let line = json!({"kind": "router_facts", "nat": false, "idle_disconnect_s": 0, "port_rules": 0,
            "no_value": {"ipv6_firewall": "refused", "restart_number": "not_offered"}});
        let ev: EventKind = serde_json::from_value(line.clone()).unwrap();
        let EventKind::RouterFacts(f) = &ev else { panic!("{ev:?}") };
        assert_eq!((f.nat, f.idle_disconnect_s, f.port_rules, f.port_rules_at_least), (Some(false), Some(0), Some(0), false));
        assert_eq!((f.ipv6_firewall, f.no_value.ipv6_firewall), (None, Some(NoFactCause::Refused)));
        assert_eq!(serde_json::to_value(&ev).unwrap(), line);
    }

    #[test]
    fn a_name_of_a_newer_version_reads_as_other() {
        let line = json!({"kind": "router_facts", "connection": "tunnel", "a_new_key": 1, "no_value": {"nat": "tired", "x": "y"}});
        let EventKind::RouterFacts(f) = serde_json::from_value(line).unwrap() else { panic!("another kind") };
        assert_eq!((f.connection, f.no_value.nat), (Some(RouterConnection::Other), Some(NoFactCause::Other)));
    }
}
