//! The detail of our own echo probes (task 0668): who refused one. It changes no result: `ok`, `err` and `rtt_ms` of
//! [`super::ProbeResult`] stay what they are without it. No type here has an address.
//! Spec: docs/design/lan-and-web-collection.md, rows A1 to A3.

use serde::{Deserialize, Serialize};

/// The role of the sender of a refusal, from its address, which is not stored. The first role that fits is the one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RefusedBy {
    /// The measuring host itself: usually nobody answered its question for the hardware address (ARP, NDP).
    Own,
    /// The gateway of the path.
    Gateway,
    /// The known ISP hop of the run.
    IspHop,
    /// Another sender with an address that the internet does not route: a second router at home, or a device of the
    /// provider (the shared range of carrier-grade NAT is here too).
    Private,
    /// Another sender with a public address. For IPv6 it can be the gateway: a router often sends with its global
    /// address, and the path knows only the link-local one.
    Public,
    /// The system gave no usable address, or this is a role of a newer version.
    #[serde(other)]
    Other,
}

/// An ICMP or ICMPv6 error for our echo: a device said that it cannot deliver it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProbeRefusal {
    pub by: RefusedBy,
    /// The type of the ICMP message, as a number. Its meaning differs in the two families: the field of the probe
    /// (`gw` or `isp`, `gw6`) says which one it is.
    pub icmp_type: u8,
    /// The code of the ICMP message for this type, as a number.
    pub code: u8,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProbeResult;

    #[test]
    fn a_refusal_is_a_field_only_when_one_came_and_a_new_role_reads_as_other() {
        let refused = Some(ProbeRefusal { by: RefusedBy::IspHop, icmp_type: 3, code: 1 });
        let r = ProbeResult { refused, ..ProbeResult::fail("timeout") };
        let line = r#"{"ok":false,"err":"timeout","refused":{"by":"isp_hop","icmp_type":3,"code":1}}"#;
        assert_eq!(serde_json::to_string(&r).unwrap(), line);
        assert_eq!(serde_json::from_str::<ProbeResult>(line).unwrap(), r);
        assert_eq!(serde_json::from_str::<ProbeResult>(r#"{"ok":false,"err":"timeout"}"#).unwrap().refused, None);
        let newer: ProbeRefusal = serde_json::from_str(r#"{"by":"modem","icmp_type":3,"code":0}"#).unwrap();
        assert_eq!(newer.by, RefusedBy::Other);
    }
}
