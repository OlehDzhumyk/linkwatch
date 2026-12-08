//! The `KEY=value` lease file of systemd-networkd, and of the internal client of NetworkManager (a
//! current version writes `ADDRESS` only; an old one wrote the whole systemd format).

use super::{Facts, Parsed, addr};
use crate::model::LeaseSource;
use std::net::Ipv4Addr;

/// The value of the first line `key=value`.
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim())
}

/// Extracts `SERVER_ADDRESS=` from a systemd-networkd lease file.
pub fn parse_systemd_lease_server(text: &str) -> Option<Ipv4Addr> {
    value(text, "SERVER_ADDRESS")?.parse().ok()
}

/// A time in seconds: a plain number (old versions) or a systemd time span such as `1d 2h 30min`
/// (the lifetime lines of systemd-networkd). `None` for `infinity` and for an unknown unit.
fn seconds(text: &str) -> Option<u64> {
    if let Ok(n) = text.parse() {
        return Some(n);
    }
    let mut total = 0u64;
    for part in text.split_whitespace() {
        let unit_at = part.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let (number, unit) = part.split_at(unit_at);
        // A fraction is under one unit of the smallest step that a lease uses: cut it.
        let n: u64 = number.split('.').next()?.parse().ok()?;
        let each = match unit {
            "y" => 31_557_600,
            "month" => 2_629_800,
            "w" => 604_800,
            "d" => 86_400,
            "h" => 3_600,
            "min" => 60,
            "s" => 1,
            "ms" | "us" => 0,
            _ => return None,
        };
        total = total.checked_add(n.checked_mul(each)?)?;
    }
    (!text.is_empty()).then_some(total)
}

/// A file without a final newline or without `ADDRESS` is cut off.
pub(super) fn parse(text: &str, source: LeaseSource) -> Parsed {
    let Some(address) = value(text, "ADDRESS").and_then(addr).filter(|_| text.ends_with('\n')) else {
        return Parsed::Incomplete;
    };
    let list = |key| value(text, key).unwrap_or_default().split_whitespace().filter_map(addr);
    let span = |key| value(text, key).and_then(seconds);
    Parsed::Lease(Box::new(Facts {
        address: Some(address),
        server: parse_systemd_lease_server(text).filter(|a| !a.is_unspecified()),
        router: list("ROUTER").next(),
        dns: list("DNS").collect(),
        lease_s: span("LIFETIME"),
        renew_s: span("T1"),
        rebind_s: span("T2"),
        ..Facts::empty(source)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_line_and_time_spans() {
        let lease = "# comment\nADDRESS=10.0.0.50\nSERVER_ADDRESS=10.0.0.1\n";
        assert_eq!(parse_systemd_lease_server(lease), Some(Ipv4Addr::new(10, 0, 0, 1)));
        assert_eq!(parse_systemd_lease_server("ADDRESS=10.0.0.50\n"), None);
        for (text, want) in [
            ("86400", Some(86_400)),
            ("1d", Some(86_400)),
            ("21h", Some(75_600)),
            ("1h 30min 5s", Some(5_405)),
            ("1w 1d", Some(691_200)),
            ("2.500s", Some(2)),
            ("infinity", None),
            ("3 parsecs", None),
            ("", None),
        ] {
            assert_eq!(seconds(text), want, "{text}");
        }
    }
}
