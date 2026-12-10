//! What a push may show (task 0456, 0459). A push can go to a public ntfy server, so its text has no
//! MAC address, no non-public IPv4 or IPv6 address (`redact_v6`), no SSID and no interface name
//! made from a MAC (`lw_model::iface_alias`, task 0486). The detector code, the
//! severity, the interface name and the role words ("gateway", "DHCP server", "BSSID", "our network")
//! stay, so the reader knows what broke. The full detail stays in the local record
//! (`Record::Event`) and the web UI. A public address stays: it names no one's network. This is the
//! one place of the rule; every alert passes it in `build_http_request`.

use crate::local_prefixes::Prefix;
use crate::redact_v6;
use lw_model::{Ipv4Scope, iface_alias, mac_form_prefix};
use std::borrow::Cow;
use std::net::Ipv4Addr;

const MAC: &str = "<mac>";
pub(crate) const PRIVATE_ADDRESS: &str = "<private address>";
/// The detector `evil_twin` (`lw-security`) writes `advertising our SSID "<ssid>"`, the SSID in
/// Rust `Debug` quotes. The push says the role instead; a test in `lw-security` pins the text.
const SSID_MARK: &str = "our SSID \"";
const OUR_NETWORK: &str = "our network";
/// A MAC (EUI-48) has 6 pairs; an EUI-64 has 8. A run of 6 or more pairs is one address.
const MIN_MAC_PAIRS: usize = 6;
/// An IPv6 group has at most 4 hex digits; a longer word before a colon is a label.
const MAX_GROUP_DIGITS: usize = 4;

/// Replaces every SSID, MAC address, non-public address and MAC-form interface name in `text`. `owned` are the IPv6 /64
/// prefixes of this host (`local_prefixes`).
pub(crate) fn redact(text: &str, owned: &[Prefix]) -> String {
    let text = &strip_ssid(text);
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if let Some((len, alias)) = alias_at(text, i) {
            out.push_str(&alias);
            i += len;
            continue;
        }
        if let Some((len, shown)) = address_at(text, i, owned) {
            out.push_str(shown);
            i += len;
            continue;
        }
        let ch = text[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8().max(1);
    }
    out
}

/// The alias of the interface name that starts at `i`, if a word of letters and digits starts there
/// and is made from a MAC (`wlx00c0ca123456` -> `wifi-usb`). Every other name stays.
fn alias_at(text: &str, i: usize) -> Option<(usize, Cow<'_, str>)> {
    let bytes = text.as_bytes();
    if !bytes[i].is_ascii_alphabetic() || i.checked_sub(1).is_some_and(|p| bytes[p].is_ascii_alphanumeric()) {
        return None;
    }
    let len = bytes[i..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
    let word = &text[i..i + len];
    mac_form_prefix(word).map(|_| (len, iface_alias(word)))
}

/// The address that starts at `i`, if one does. A MAC or an IPv4 address may follow any byte that
/// is not a letter or digit (`bssid:02:...`, `upstream:192.168.1.1`). The IPv6 scan may also start
/// at a `:` (`::1`), and after a `:` unless that colon is inside an address (`gateway:fe80::1`
/// starts one, `2001:4860:4860::8888` has the local-looking tail `4860:4860::8888`) (task 0464).
fn address_at(text: &str, i: usize, owned: &[Prefix]) -> Option<(usize, &'static str)> {
    let bytes = text.as_bytes();
    let prev = i.checked_sub(1).map(|p| bytes[p]);
    if prev.is_some_and(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let v6 = || (prev != Some(b':') || !colon_in_address(text, i - 1)).then(|| redact_v6::address_at(text, i, owned)).flatten();
    if bytes[i].is_ascii_hexdigit() {
        mac_at(bytes, i).or_else(v6).or_else(|| private_address_at(text, i))
    } else if bytes[i] == b':' {
        v6()
    } else {
        None
    }
}

/// The `:` at `colon` is inside an address: the word before it is a group (1 to 4 hex digits) and
/// the scan from that word finds an address, public or not, that reaches past the colon. An
/// empty word, a non-ASCII word, a longer word or an invalid run is a label (`added:fe80::1`).
fn colon_in_address(text: &str, colon: usize) -> bool {
    let bytes = text.as_bytes();
    let start = bytes[..colon].iter().rposition(|c| !c.is_ascii_alphanumeric()).map_or(0, |p| p + 1);
    let group = &bytes[start..colon];
    (1..=MAX_GROUP_DIGITS).contains(&group.len())
        && group.iter().all(u8::is_ascii_hexdigit)
        && redact_v6::run_len(text, start).is_some_and(|len| start + len > colon)
}

/// `our SSID "<ssid>"` becomes `our network`. The quote ends at the first `"` that no `\` escapes;
/// a quote that never ends hides the rest of the text.
fn strip_ssid(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(SSID_MARK) {
        out.push_str(&rest[..at]);
        out.push_str(OUR_NETWORK);
        let quoted = &rest[at + SSID_MARK.len()..];
        let (mut escaped, mut end) = (false, quoted.len());
        for (i, c) in quoted.char_indices() {
            if !escaped && c == '"' {
                end = i + 1;
                break;
            }
            escaped = !escaped && c == '\\';
        }
        rest = &quoted[end..];
    }
    out.push_str(rest);
    out
}

/// A run of hex pairs with one separator (`:` or `-`), at least `MIN_MAC_PAIRS` long.
fn mac_at(b: &[u8], start: usize) -> Option<(usize, &'static str)> {
    let pair = |at: usize| b.get(at).is_some_and(u8::is_ascii_hexdigit) && b.get(at + 1).is_some_and(u8::is_ascii_hexdigit);
    let sep = *b.get(start + 2).filter(|c| matches!(c, b':' | b'-'))?;
    let (mut end, mut pairs) = (start, 0);
    while pair(end) && (pairs == 0 || b[end - 1] == sep) {
        pairs += 1;
        end += 2;
        if b.get(end) == Some(&sep) {
            end += 1;
        } else {
            break;
        }
    }
    // The last separator belongs to the text, not to the address ("aa:...:ff: down").
    if end > start && b[end - 1] == sep {
        end -= 1;
    }
    let single_group_end = b.get(end).is_some_and(u8::is_ascii_alphanumeric);
    (pairs >= MIN_MAC_PAIRS && !single_group_end).then_some((end - start, MAC))
}

/// An IPv4 address that is not global (`lw_model::Ipv4Scope`, the one rule of task 0486).
fn private_address_at(text: &str, start: usize) -> Option<(usize, &'static str)> {
    let b = text.as_bytes();
    if !b[start].is_ascii_digit() || (start > 0 && b[start - 1] == b'.') {
        return None;
    }
    let run = b[start..].iter().take_while(|c| c.is_ascii_digit() || **c == b'.').count();
    let candidate = text[start..start + run].trim_end_matches('.');
    let ip: Ipv4Addr = candidate.parse().ok()?;
    (!Ipv4Scope::of(ip).is_global()).then_some((candidate.len(), PRIVATE_ADDRESS))
}
