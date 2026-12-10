//! The check of the IPv6 internet targets (task 0462, ADR 0012 hard case 3).
//!
//! An IPv6 target must be a native global address. A target in a NAT64 prefix (`64:ff9b::/96`,
//! RFC 6052, or the local-use `64:ff9b:1::/48`, RFC 8215) tests the NAT64 gateway and its IPv4
//! path, not IPv6; an IPv4-mapped, link-local, unique-local, loopback, multicast or unspecified
//! address is not on the internet. The message names the key and the position, never the address
//! (no IPv6 address in a log line).

use super::Config;
use std::net::Ipv6Addr;

impl Config {
    pub(super) fn validate_v6_targets(&self) -> anyhow::Result<()> {
        let t = &self.targets;
        let tcp6: Vec<Ipv6Addr> = t.tcp6.iter().map(|a| *a.ip()).collect();
        for (key, list) in [("internet6", &t.internet6), ("tcp6", &tcp6)] {
            for (i, ip) in list.iter().enumerate() {
                if let Some(why) = refusal(*ip) {
                    anyhow::bail!("targets.{key}[{i}] {why}; give a native global IPv6 address (ADR 0012)");
                }
            }
        }
        Ok(())
    }
}

/// Why `ip` is not an IPv6 internet target, `None` when it is one.
fn refusal(ip: Ipv6Addr) -> Option<&'static str> {
    let s = ip.segments();
    let why = if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        "is in the NAT64 prefix 64:ff9b::/96: it would test NAT64 and IPv4, not IPv6"
    } else if s[..3] == [0x64, 0xff9b, 1] {
        "is in the local-use NAT64 prefix 64:ff9b:1::/48: it would test NAT64 and IPv4, not IPv6"
    } else if ip.to_ipv4_mapped().is_some() {
        "is an IPv4-mapped address"
    } else if ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() {
        "is not a unicast address of another host"
    } else if s[0] & 0xffc0 == 0xfe80 {
        "is a link-local address"
    } else if s[0] & 0xfe00 == 0xfc00 {
        "is a unique local address (fc00::/7), not on the internet"
    } else {
        return None;
    };
    Some(why)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddrV6;

    fn err(f: impl FnOnce(&mut Config)) -> Option<String> {
        let mut c = Config::default();
        f(&mut c);
        c.validate().err().map(|e| e.to_string())
    }

    /// Task 0462 reject 6 (ADR 0012 hard case 3): a NAT64 target makes the config invalid, in
    /// `internet6` and in `tcp6`; a native global address (here the documentation prefix) passes.
    #[test]
    fn a_nat64_or_non_global_target_is_refused_without_the_address_in_the_message() {
        let rows: &[(&str, Option<&str>)] = &[
            ("64:ff9b::c000:201", Some("NAT64 prefix 64:ff9b::/96")),
            ("64:ff9b:1::1", Some("local-use NAT64 prefix")),
            ("::ffff:192.0.2.1", Some("IPv4-mapped")),
            ("fe80::1", Some("link-local")),
            ("fd00::1", Some("unique local")),
            ("::1", Some("not a unicast address")),
            ("ff02::1", Some("not a unicast address")),
            ("2001:db8::1", None),
            ("64:ff9c::1", None),
        ];
        let mut wrong = Vec::new();
        for &(addr, want) in rows {
            let ip: Ipv6Addr = addr.parse().unwrap();
            for (key, got) in [
                ("internet6", err(|c| c.targets.internet6 = vec!["2001:db8::2".parse().unwrap(), ip])),
                ("tcp6", err(|c| c.targets.tcp6 = vec![SocketAddrV6::new(ip, 443, 0, 0)])),
            ] {
                let pos = if key == "internet6" { 1 } else { 0 };
                let ok = match (want, &got) {
                    (None, None) => true,
                    (Some(w), Some(g)) => g.contains(w) && g.starts_with(&format!("targets.{key}[{pos}]")) && !g.contains(addr),
                    _ => false,
                };
                if !ok {
                    wrong.push(format!("{key} {addr}: {got:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert_eq!(err(|_| {}), None, "the default targets are valid");
    }
}
