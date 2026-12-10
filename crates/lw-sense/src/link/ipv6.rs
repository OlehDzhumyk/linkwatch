//! The IPv6 part of a link state (task 0462, ADR 0012): the global address, a DAD failure and the
//! IPv6 gateway, from `/proc/net/if_inet6` and `/proc/net/ipv6_route`. A missing or unreadable
//! file gives no IPv6 (a kernel without IPv6, or IPv6 turned off).

use crate::model::Link6;
use std::net::Ipv6Addr;

/// `/proc/net/if_inet6` scope of a global address.
const SCOPE_GLOBAL: u32 = 0x00;
/// `IFA_F_*` flags of `/proc/net/if_inet6` (`<linux/if_addr.h>`).
const IFA_F_TEMPORARY: u32 = 0x01;
const IFA_F_DADFAILED: u32 = 0x08;
const IFA_F_DEPRECATED: u32 = 0x20;
const IFA_F_TENTATIVE: u32 = 0x40;
/// `RTF_*` flags of `/proc/net/ipv6_route` (`<linux/route.h>`, `<linux/ipv6_route.h>`).
const RTF_UP: u32 = 0x0001;
const RTF_GATEWAY: u32 = 0x0002;
const RTF_REJECT: u32 = 0x0200;

/// The IPv6 part of the link state of `iface`.
pub(super) fn read(iface: &str) -> Link6 {
    let addrs = std::fs::read_to_string("/proc/net/if_inet6").map(|t| parse_if_inet6(&t, iface)).unwrap_or_default();
    let gateway6 = std::fs::read_to_string("/proc/net/ipv6_route").ok().and_then(|t| parse_route_gateway6(&t, iface));
    Link6 { gateway6, ..addrs }
}

/// The address part of [`Link6`] of `iface` from the text of `/proc/net/if_inet6`. The address is a
/// usable global one (not tentative, not `dadfailed`, not deprecated, not a unique local address
/// `fc00::/7`, which does not reach the internet), a stable one before a temporary one.
/// `ipv6_dad_failed`: a global address failed DAD and no global address is usable (ADR 0012
/// rule 7: an observer fault, never "no IPv6 here").
fn parse_if_inet6(text: &str, iface: &str) -> Link6 {
    let (mut stable, mut temporary, mut dad_failed) = (None, None, false);
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let [hex, _index, _plen, scope, flags, name] = f[..] else { continue };
        if name != iface {
            continue;
        }
        let (Some(addr), Some(scope), Some(flags)) = (parse_hex_addr(hex), hex_u32(scope), hex_u32(flags)) else { continue };
        if scope != SCOPE_GLOBAL || is_unique_local(addr) {
            continue;
        }
        if flags & IFA_F_DADFAILED != 0 {
            dad_failed = true;
        } else if flags & (IFA_F_TENTATIVE | IFA_F_DEPRECATED) != 0 {
            continue;
        } else if flags & IFA_F_TEMPORARY != 0 {
            temporary = temporary.or(Some(addr));
        } else {
            stable = stable.or(Some(addr));
        }
    }
    let ipv6 = stable.or(temporary);
    Link6 { ipv6, ipv6_dad_failed: dad_failed && ipv6.is_none(), gateway6: None }
}

/// The next hop of the IPv6 default route of `iface` (lowest metric) from the text of
/// `/proc/net/ipv6_route`. A default route without a next hop (a point-to-point link) gives
/// `None`; so does a reject route (`unreachable`, `prohibit`, `blackhole`).
fn parse_route_gateway6(text: &str, iface: &str) -> Option<Ipv6Addr> {
    let mut best: Option<(u32, Ipv6Addr)> = None;
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let [dst, dst_plen, _src, _src_plen, hop, metric, _refcnt, _use, flags, name] = f[..] else { continue };
        if name != iface || dst_plen != "00" || parse_hex_addr(dst) != Some(Ipv6Addr::UNSPECIFIED) {
            continue;
        }
        let (Some(hop), Some(metric), Some(flags)) = (parse_hex_addr(hop), hex_u32(metric), hex_u32(flags)) else { continue };
        let usable = flags & RTF_UP != 0 && flags & RTF_GATEWAY != 0 && flags & RTF_REJECT == 0 && !hop.is_unspecified();
        if usable && best.is_none_or(|(m, _)| metric < m) {
            best = Some((metric, hop));
        }
    }
    best.map(|(_, a)| a)
}

/// An address as 32 hex digits (the form of both files).
fn parse_hex_addr(hex: &str) -> Option<Ipv6Addr> {
    (hex.len() == 32).then(|| u128::from_str_radix(hex, 16).ok().map(Ipv6Addr::from)).flatten()
}

fn hex_u32(s: &str) -> Option<u32> {
    u32::from_str_radix(s, 16).ok()
}

fn is_unique_local(a: Ipv6Addr) -> bool {
    a.segments()[0] & 0xfe00 == 0xfc00
}

#[cfg(test)]
mod tests {
    use super::*;

    const IF_INET6: &str = "\
fe800000000000000000000000000010 02 40 20 80     eth0
20010db8000000000000000000000011 02 40 00 01     eth0
20010db8000000000000000000000010 02 40 00 80     eth0
fd000000000000000000000000000010 02 40 00 80     eth0
20010db8000000000000000000000020 03 40 00 40     wlo1
20010db8000000000000000000000021 03 40 00 20     wlo1
20010db8000000000000000000000030 04 40 00 88     usb0
20010db8000000000000000000000040 05 40 00 08     eth1
20010db8000000000000000000000041 05 40 00 01     eth1
00000000000000000000000000000001 01 80 10 80       lo
bad line
";

    const IPV6_ROUTE: &str = "\
20010db8000000000000000000000000 40 00000000000000000000000000000000 00 00000000000000000000000000000000 00000100 00000001 00000000 00000001     eth0
00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000001 00000400 00000001 00000000 00000003     eth0
00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000002 00000064 00000001 00000000 00000003     eth0
00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000003 00000064 00000001 00000000 00000003     wlo1
00000000000000000000000000000000 00 00000000000000000000000000000000 00 00000000000000000000000000000000 00000400 00000001 00000000 00000001     ppp0
00000000000000000000000000000000 00 00000000000000000000000000000000 00 00000000000000000000000000000000 ffffffff 00000001 00000000 00200200       lo
";

    fn a(s: &str) -> Ipv6Addr {
        s.parse().unwrap()
    }

    /// The state table of task 0462, link side: each row is one hard case.
    #[test]
    fn ipv6_link_state_per_hard_case() {
        let link = |iface: &str| Link6 { gateway6: parse_route_gateway6(IPV6_ROUTE, iface), ..parse_if_inet6(IF_INET6, iface) };
        let rows: &[(&str, &str, Link6)] = &[
            (
                "eth0: a stable global address before a temporary one; ULA and link-local are not global; lowest metric",
                "eth0",
                Link6 { ipv6: Some(a("2001:db8::10")), ipv6_dad_failed: false, gateway6: Some(a("fe80::2")) },
            ),
            (
                "wlo1: only a tentative and a deprecated address: no usable address, no DAD failure",
                "wlo1",
                Link6 { ipv6: None, ipv6_dad_failed: false, gateway6: Some(a("fe80::3")) },
            ),
            ("usb0: DAD failed and nothing usable: observer fault", "usb0", Link6 { ipv6: None, ipv6_dad_failed: true, gateway6: None }),
            (
                "eth1: DAD failed on one address, a temporary one is usable: no fault",
                "eth1",
                Link6 { ipv6: Some(a("2001:db8::41")), ipv6_dad_failed: false, gateway6: None },
            ),
            ("ppp0: a default route without a next hop", "ppp0", Link6::default()),
            ("lo: host scope and a reject route only", "lo", Link6::default()),
            ("no such interface", "eth9", Link6::default()),
        ];
        let wrong: Vec<String> =
            rows.iter().filter(|(_, i, want)| link(i) != *want).map(|(case, i, _)| format!("{case}: {:?}", link(i))).collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert_eq!(parse_if_inet6("", "eth0"), Link6::default(), "no IPv6 in the kernel");
    }
}
