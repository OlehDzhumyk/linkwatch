//! What each [`Audience`] reads in place of a value that the masker found (task 0492).
//!
//! - Support pack: a documentation address of the same kind (RFC 5737, RFC 3849): LAN addresses
//!   one, all others another; the vendor half of a MAC; `[hidden-ssid]` for a name.
//! - Push: `<private address>` for an address that is not global, `<mac>`, `our network` for the
//!   SSID of the evil-twin detector (`our SSID "x"`) and `<ssid>` for another name. A global
//!   address stays: it names no one's network; its dotted IPv4 tail that is not global goes.
//! - Guest: `[hidden]` for each value; the zone of an IPv6 address stays. A MAC-form interface name
//!   becomes its alias for every reader, a guest too (task 0518); other names stay.

use crate::redact::{Audience, Found, Hit, MaskedValue};
use crate::redact_ip::{V4, V6};
use crate::redact_mac::vendor_half;
use crate::redact_ssid::Ssid;
use crate::{Ipv4Scope, Ipv6Scope};
use std::net::Ipv4Addr;

pub(crate) const GUEST: &str = "[hidden]";
pub(crate) const PUSH_ADDRESS: &str = "<private address>";
const PUSH_MAC: &str = "<mac>";
const PUSH_SSID: &str = "<ssid>";
const PACK_SSID: &str = "[hidden-ssid]";
/// The evil-twin detector (`lw-security`) writes `advertising our SSID "<ssid>"`, the SSID in Rust
/// `Debug` quotes. The push says the role instead; a test in `lw-security` pins the text.
const OUR_SSID: &str = "our SSID";

/// The value `hit` at `i` and the text that replaces it; `None` when `to` may read the value as it
/// is. The place of an SSID starts after the word `SSID`, which stays.
pub(crate) fn shown(text: &str, i: usize, hit: &Hit, to: Audience<'_>) -> Option<MaskedValue> {
    let until = |(shown, end): (String, usize)| MaskedValue { place: i..end, shown };
    let whole = |s: &str| Some(until((s.to_string(), hit.end)));
    match (&hit.found, to) {
        (Found::Iface(alias), _) => whole(alias),
        (Found::Mac(form), Audience::PackStandard | Audience::PackStrict) => whole(&vendor_half(&text[i..hit.end], *form)),
        (Found::Mac(_), Audience::Push { .. }) => whole(PUSH_MAC),
        (Found::Mac(_), Audience::Guest) => whole(GUEST),
        (Found::V4(v4), _) => v4_shown(v4, to).and_then(whole),
        (Found::V6(v6), _) => v6_shown(&text[i..v6.addr_end], v6, to).map(until),
        (Found::Ssid(s), _) => ssid_shown(text, i, s, to),
    }
}

fn v4_shown(v4: &V4, to: Audience<'_>) -> Option<&'static str> {
    let scope = Ipv4Scope::of(v4.ip);
    match to {
        Audience::PackStandard => None,
        Audience::PackStrict => Some(match (scope.is_lan(), v4.prefix) {
            (true, true) => "192.0.2.0",
            (true, false) if matches!(v4.ip.octets()[3], 1 | 254) => "192.0.2.1",
            (true, false) => "192.0.2.10",
            (false, true) => "198.51.100.0",
            (false, false) => "198.51.100.1",
        }),
        Audience::Push { .. } => (!scope.is_global()).then_some(PUSH_ADDRESS),
        Audience::Guest => Some(GUEST),
    }
}

fn v6_shown(addr: &str, v6: &V6, to: Audience<'_>) -> Option<(String, usize)> {
    let scope = Ipv6Scope::of(v6.ip);
    match to {
        Audience::PackStandard => None,
        Audience::PackStrict => {
            if matches!(scope, Ipv6Scope::Unspecified | Ipv6Scope::Loopback) {
                return None; // `::` and `::1` name no network
            }
            let base = if scope.is_lan() { "2001:db8::" } else { "2001:db8:1::" };
            Some((format!("{base}{}", if v6.prefix { "" } else { "10" }), v6.end))
        }
        Audience::Push { owned } => {
            let in_owned = v6.ip.octets().get(..8).is_some_and(|p| owned.iter().any(|o| o == p));
            if !scope.is_global() || in_owned {
                return Some((PUSH_ADDRESS.to_string(), v6.end));
            }
            private_v4_tail(addr).map(|head| (format!("{head}{PUSH_ADDRESS}"), v6.addr_end))
        }
        Audience::Guest => Some((GUEST.to_string(), v6.addr_end)),
    }
}

/// The part of the IPv6 address `addr` before its dotted IPv4 tail, when that tail is not global
/// (`2001:4860::10.0.0.1`): a push hides the tail as it hides the IPv4 address (review 0492 r1 f2).
fn private_v4_tail(addr: &str) -> Option<&str> {
    let (head, tail) = addr.rsplit_once(':')?;
    let ip: Ipv4Addr = tail.parse().ok()?;
    (!Ipv4Scope::of(ip).is_global()).then_some(&addr[..=head.len()])
}

fn ssid_shown(text: &str, i: usize, s: &Ssid, to: Audience<'_>) -> Option<MaskedValue> {
    let (start, end) = s.value;
    let mask = match to {
        Audience::PackStandard => return None,
        // An empty name hides nothing (a hidden network): the pack keeps `""`.
        Audience::PackStrict if start == end => return None,
        Audience::PackStrict => PACK_SSID,
        Audience::Push { .. } if s.quote == Some("\"") && text[..i + 4].ends_with(OUR_SSID) && text[i + 4..].starts_with(" \"") => {
            return Some(MaskedValue { place: i..s.end, shown: "network".to_string() });
        }
        Audience::Push { .. } => PUSH_SSID,
        Audience::Guest => GUEST,
    };
    Some(MaskedValue { place: start..end, shown: mask.to_string() })
}
