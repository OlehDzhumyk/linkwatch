//! The one rule for the scope of an IPv4 address (task 0486). Each place that asks "may this
//! address leave the host as it is" or "is this address of the home network" reads it here; no
//! other range list is kept. Ranges: the IANA IPv4 special-purpose address registry (RFC 6890).

use std::net::Ipv4Addr;

/// The range an IPv4 address is in. The first range that applies wins, in the order of [`Self::of`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ipv4Scope {
    /// 0.0.0.0/8, "this network" (RFC 791), with the unspecified address.
    ThisNetwork,
    /// 127.0.0.0/8.
    Loopback,
    /// 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 (RFC 1918).
    Private,
    /// 100.64.0.0/10, the shared range of carrier-grade NAT (RFC 6598).
    Shared,
    /// 169.254.0.0/16 (RFC 3927).
    LinkLocal,
    /// 192.0.0.0/24, IETF protocol assignments (RFC 6890).
    IetfProtocol,
    /// 192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24 (RFC 5737).
    Documentation,
    /// 198.18.0.0/15, benchmarking (RFC 2544).
    Benchmarking,
    /// 224.0.0.0/4.
    Multicast,
    /// 255.255.255.255, the limited broadcast address.
    Broadcast,
    /// 240.0.0.0/4 without the broadcast address (RFC 1112).
    Reserved,
    /// Every other address: routable on the internet.
    Global,
}

impl Ipv4Scope {
    pub fn of(a: Ipv4Addr) -> Self {
        let o = a.octets();
        if o[0] == 0 {
            Self::ThisNetwork
        } else if a.is_loopback() {
            Self::Loopback
        } else if a.is_private() {
            Self::Private
        } else if o[0] == 100 && (o[1] & 0xc0) == 64 {
            Self::Shared
        } else if a.is_link_local() {
            Self::LinkLocal
        } else if o[..3] == [192, 0, 0] {
            Self::IetfProtocol
        } else if a.is_documentation() {
            Self::Documentation
        } else if o[0] == 198 && (o[1] & 0xfe) == 18 {
            Self::Benchmarking
        } else if a.is_multicast() {
            Self::Multicast
        } else if a.is_broadcast() {
            Self::Broadcast
        } else if o[0] >= 240 {
            Self::Reserved
        } else {
            Self::Global
        }
    }

    /// Routable on the internet. Every other address is redacted or shown as a role.
    pub fn is_global(self) -> bool {
        self == Self::Global
    }

    /// An address of a home or carrier network: private, shared (CGNAT), link-local or loopback.
    /// The support pack keeps these apart from all others when it replaces them.
    pub fn is_lan(self) -> bool {
        matches!(self, Self::Private | Self::Shared | Self::LinkLocal | Self::Loopback)
    }
}

#[cfg(test)]
mod tests {
    use super::Ipv4Scope::{self, *};

    /// One row per range, with its edges: the scope, global, LAN.
    #[test]
    fn each_range_has_one_scope() {
        let rows: &[(&str, Ipv4Scope, bool, bool)] = &[
            ("8.8.8.8", Global, true, false),
            ("1.1.1.1", Global, true, false),
            ("0.0.0.0", ThisNetwork, false, false),
            ("0.1.2.3", ThisNetwork, false, false),
            ("127.0.0.1", Loopback, false, true),
            ("10.0.0.1", Private, false, true),
            ("172.16.0.1", Private, false, true),
            ("172.32.0.1", Global, true, false),
            ("192.168.1.1", Private, false, true),
            ("100.64.0.1", Shared, false, true),
            ("100.127.255.254", Shared, false, true),
            ("100.128.0.1", Global, true, false),
            ("169.254.1.1", LinkLocal, false, true),
            ("192.0.0.8", IetfProtocol, false, false),
            ("192.0.2.1", Documentation, false, false),
            ("198.51.100.1", Documentation, false, false),
            ("203.0.113.1", Documentation, false, false),
            ("198.18.0.1", Benchmarking, false, false),
            ("198.19.255.255", Benchmarking, false, false),
            ("198.20.0.1", Global, true, false),
            ("224.0.0.1", Multicast, false, false),
            ("239.255.255.250", Multicast, false, false),
            ("240.0.0.1", Reserved, false, false),
            ("255.255.255.254", Reserved, false, false),
            ("255.255.255.255", Broadcast, false, false),
        ];
        let wrong: Vec<String> = rows
            .iter()
            .filter_map(|&(text, scope, global, lan)| {
                let got = Ipv4Scope::of(text.parse().unwrap());
                ((got, got.is_global(), got.is_lan()) != (scope, global, lan))
                    .then(|| format!("{text}: global {} lan {}, want {scope:?}", got.is_global(), got.is_lan()))
            })
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
