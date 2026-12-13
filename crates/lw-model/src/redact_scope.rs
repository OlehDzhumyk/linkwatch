//! The scope of an IPv6 address (review 0493 r1 f5): the one IPv6 rule beside [`Ipv4Scope`]. The
//! masker of free text (`redact`) and the redirect check of lw-speed read it.

use crate::Ipv4Scope;
use std::net::{Ipv4Addr, Ipv6Addr};

/// Where an IPv6 address can be reached from. An address with an IPv4 address inside (mapped,
/// 6to4) has the scope of that IPv4 address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ipv6Scope {
    /// `::`.
    Unspecified,
    /// `::1`.
    Loopback,
    /// `::ffff:a.b.c.d` (RFC 4291 2.5.5.2).
    Mapped(Ipv4Scope),
    /// fe80::/10.
    LinkLocal,
    /// fc00::/7 (RFC 4193).
    UniqueLocal,
    /// 2001:db8::/32 (RFC 3849): in no network, as 192.0.2.0/24.
    Documentation,
    /// 2002::/16 (RFC 3056): the IPv4 address of the relay is in bits 16 to 47.
    SixToFour(Ipv4Scope),
    /// The rest of 2000::/3, the global unicast block (RFC 4291).
    Global,
    /// Outside 2000::/3: multicast, NAT64 (64:ff9b::/96), reserved.
    Other,
}

impl Ipv6Scope {
    pub fn of(a: Ipv6Addr) -> Self {
        let s = a.segments();
        if a.is_unspecified() {
            Self::Unspecified
        } else if a.is_loopback() {
            Self::Loopback
        } else if let Some(v4) = a.to_ipv4_mapped() {
            Self::Mapped(Ipv4Scope::of(v4))
        } else if s[0] & 0xffc0 == 0xfe80 {
            Self::LinkLocal
        } else if s[0] & 0xfe00 == 0xfc00 {
            Self::UniqueLocal
        } else if s[0] == 0x2001 && s[1] == 0x0db8 {
            Self::Documentation
        } else if s[0] == 0x2002 {
            Self::SixToFour(Ipv4Scope::of(Ipv4Addr::from((u32::from(s[1]) << 16) | u32::from(s[2]))))
        } else if s[0] & 0xe000 == 0x2000 {
            Self::Global
        } else {
            Self::Other
        }
    }

    /// Routable on the internet, as [`Ipv4Scope::is_global`].
    pub fn is_global(self) -> bool {
        match self {
            Self::Global => true,
            Self::Mapped(v4) | Self::SixToFour(v4) => v4.is_global(),
            Self::Unspecified | Self::Loopback | Self::LinkLocal | Self::UniqueLocal | Self::Documentation | Self::Other => false,
        }
    }

    /// An address of a home network, as [`Ipv4Scope::is_lan`]: link-local, unique local, or a mapped
    /// LAN address. The support pack keeps these apart from all others when it replaces them.
    pub fn is_lan(self) -> bool {
        match self {
            Self::LinkLocal | Self::UniqueLocal => true,
            Self::Mapped(v4) => v4.is_lan(),
            Self::Unspecified | Self::Loopback | Self::Documentation | Self::SixToFour(_) | Self::Global | Self::Other => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Ipv6Scope::{self, *};
    use crate::Ipv4Scope;

    /// One row per range: the scope, global, LAN. The redirect rows of lw-speed (`public_target`)
    /// and the push rows of lw-notify (2001:db8::/32 is not global) are here.
    #[test]
    fn each_range_has_one_scope() {
        let rows: &[(&str, Ipv6Scope, bool, bool)] = &[
            ("::", Unspecified, false, false),
            ("::1", Loopback, false, false),
            ("::ffff:192.168.1.1", Mapped(Ipv4Scope::Private), false, true),
            ("::ffff:8.8.8.8", Mapped(Ipv4Scope::Global), true, false),
            ("fe80::1", LinkLocal, false, true),
            ("febf::1", LinkLocal, false, true),
            ("fec0::1", Other, false, false),
            ("fc00::5", UniqueLocal, false, true),
            ("fdff:ffff::9", UniqueLocal, false, true),
            ("2001:db8::1", Documentation, false, false),
            ("2001:db9::1", Global, true, false),
            ("2002:c0a8:101::1", SixToFour(Ipv4Scope::Private), false, false),
            ("2002:808:808::1", SixToFour(Ipv4Scope::Global), true, false),
            ("2001:4860:4860::8888", Global, true, false),
            ("2606:4700::1111", Global, true, false),
            ("3fff:ffff::1", Global, true, false),
            ("4000::1", Other, false, false),
            ("64:ff9b::a00:1", Other, false, false),
            ("ff02::1", Other, false, false),
        ];
        for &(text, scope, global, lan) in rows {
            let got = Ipv6Scope::of(text.parse().unwrap());
            assert_eq!((got, got.is_global(), got.is_lan()), (scope, global, lan), "{text}");
        }
    }
}
