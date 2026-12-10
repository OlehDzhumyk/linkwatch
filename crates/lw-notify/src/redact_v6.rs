//! IPv6 in a push (task 0459, review 0456 f2). A link-local address holds the MAC (EUI-64), a ULA
//! and the /64 prefix of the host name the home. They read as a role word. A public address
//! stays, as a public IPv4 address does. The scan is part of `redact` (the one place of the rule).

use crate::local_prefixes::Prefix;
use std::net::Ipv6Addr;

/// An IPv6 address (with its zone) that is not public, at `start` of `text`: its length and what a
/// push shows. The caller checks that `start` begins a word.
pub(crate) fn address_at(text: &str, start: usize, owned: &[Prefix]) -> Option<(usize, &'static str)> {
    let (ip, len) = parsed_at(text, start)?;
    if !is_local(ip, owned) {
        return None;
    }
    let end = start + len;
    Some((end + zone_len(&text[end..]) - start, crate::redact::PRIVATE_ADDRESS))
}

/// The length of the IPv6 address at `start`, local or public, without its zone.
pub(crate) fn run_len(text: &str, start: usize) -> Option<usize> {
    parsed_at(text, start).map(|(_, len)| len)
}

fn parsed_at(text: &str, start: usize) -> Option<(Ipv6Addr, usize)> {
    let b = text.as_bytes();
    let run = b[start..].iter().take_while(|c| c.is_ascii_hexdigit() || matches!(c, b':' | b'.')).count();
    let mut candidate = &text[start..start + run];
    loop {
        if let Some(ip) = parse(candidate) {
            return Some((ip, candidate.len()));
        }
        // A sentence mark or a colon after the address is text ("fe80::1: down", "fe80::1.").
        candidate = candidate.strip_suffix([':', '.'])?;
    }
}

/// An address has a colon and a hex digit: `::` alone is punctuation, `1.2.3.4` is IPv4.
fn parse(candidate: &str) -> Option<Ipv6Addr> {
    if !candidate.contains(':') || !candidate.bytes().any(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    candidate.parse().ok()
}

/// `%wlan0` after an address (RFC 4007): the zone names an interface, but it is part of the
/// address text. A dot ends the zone, unless a letter or digit follows ("eth0.10").
fn zone_len(rest: &str) -> usize {
    let Some(zone) = rest.strip_prefix('%') else { return 0 };
    let b = zone.as_bytes();
    let n = (0..b.len())
        .take_while(|&i| {
            b[i].is_ascii_alphanumeric()
                || matches!(b[i], b'_' | b'-')
                || (b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_alphanumeric))
        })
        .count();
    if n == 0 { 0 } else { 1 + n }
}

/// Everything that is not a global unicast address (2000::/3) is local: loopback, unspecified,
/// link-local, ULA, site-local, multicast. The documentation prefix 2001:db8::/32 is local as
/// 192.0.2.0/24 is. A global address in a prefix of this host is local. An IPv4-mapped address
/// follows the IPv4 rule.
fn is_local(ip: Ipv6Addr, owned: &[Prefix]) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return !lw_model::Ipv4Scope::of(v4).is_global();
    }
    let s = ip.segments();
    let global = s[0] & 0xe000 == 0x2000;
    let documentation = s[0] == 0x2001 && s[1] == 0x0db8;
    let in_owned = ip.octets().get(..8).is_some_and(|p| owned.iter().any(|o| o == p));
    !global || documentation || in_owned
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, owned: &[Prefix]) -> Option<usize> {
        address_at(text, 0, owned).map(|(len, _)| len)
    }

    #[test]
    fn a_host_prefix_makes_a_global_address_local() {
        let owned: [Prefix; 1] = [[0x20, 0x01, 0x48, 0x60, 0x12, 0x34, 0x56, 0x78]];
        let host = "2001:4860:1234:5678::42";
        assert_eq!(found(host, &owned), Some(host.len()));
        assert_eq!(found(host, &[]), None, "without the prefix the address is public");
        // The same /64 only: a neighbour prefix stays.
        assert_eq!(found("2001:4860:1234:5679::42", &owned), None);
        assert_eq!(found("2001:4860:4860::8888", &owned), None);
    }

    #[test]
    fn the_length_covers_the_address_and_its_zone_only() {
        for (text, len) in [
            ("fe80::1%wlan0 up", 13),
            ("fe80::1%wlan0. next", 13),
            ("fe80::1%eth0.10 next", 15),
            ("fe80::1: down", 7),
            ("fe80::1. Next", 7),
            ("fe80::1% x", 7),
            ("::ffff:192.168.1.1 gone", 18),
            ("fd12:3456::1]:53", 12),
            ("fd12:3456::", 11),
        ] {
            assert_eq!(found(text, &[]), Some(len), "{text}");
        }
        for text in ["12:30:45", "1.2.3.4", "::", "::ffff:8.8.8.8", "2001:4860:4860::8888", "ab:cd", "fe80"] {
            assert_eq!(found(text, &[]), None, "{text}");
        }
    }
}
