//! The IPv6 /64 prefixes that this host owns (task 0459). A global address in such a prefix names
//! the home, so a push does not show it. Linux lists the addresses in `/proc/net/if_inet6`; any
//! error (no file, no IPv6) gives no prefix.

/// The first 64 bits of an address.
pub(crate) type Prefix = [u8; 8];

/// The global prefixes of this host.
pub(crate) fn read() -> Vec<Prefix> {
    std::fs::read_to_string("/proc/net/if_inet6").map(|text| parse(&text)).unwrap_or_default()
}

/// A line of `if_inet6` is 32 hex digits (the address), then the interface fields. Only a global
/// unicast address (2000::/3) counts: link-local and ULA are redacted by their own rule.
fn parse(text: &str) -> Vec<Prefix> {
    let mut out: Vec<Prefix> = Vec::new();
    for field in text.lines().filter_map(|l| l.split_whitespace().next()).filter(|f| f.len() == 32) {
        let mut prefix = [0u8; 8];
        let ok = prefix
            .iter_mut()
            .enumerate()
            .all(|(i, byte)| u8::from_str_radix(field.get(2 * i..2 * i + 2).unwrap_or("zz"), 16).map(|b| *byte = b).is_ok());
        if ok && prefix[0] & 0xe0 == 0x20 && !out.contains(&prefix) {
            out.push(prefix);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_global_prefixes_of_the_host_are_listed_once() {
        let text = "\
20014860123456780000000000000042 02 40 00 00 wlan0
20014860123456780211223344556677 02 40 00 00 wlan0
fe80000000000000021122fffe334455 02 40 20 80 wlan0
fd123456000000000000000000000001 02 40 00 00 eth0
00000000000000000000000000000001 01 80 10 80 lo
not an address line
";
        assert_eq!(parse(text), vec![[0x20, 0x01, 0x48, 0x60, 0x12, 0x34, 0x56, 0x78]]);
        assert!(parse("").is_empty());
    }
}
