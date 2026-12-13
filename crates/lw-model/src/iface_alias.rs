//! The alias of an interface name made from a MAC (task 0486, ADR 0018 D5 MAC row: "a MAC becomes
//! a role"). systemd names a device by its MAC when it has no bus path (`NamePolicy=mac`, most USB
//! adapters): `wlx00c0ca123456`. Such a name leaves the host as its kind only, in a bundle line, a
//! support pack row and a push. Every other name stays: the pack rules treat it as not private.

use std::borrow::Cow;

/// The prefixes of the MAC form and their aliases: Wi-Fi, Ethernet, WWAN.
const MAC_FORMS: [(&str, &str); 3] = [("wlx", "wifi-usb"), ("enx", "eth-usb"), ("wwx", "wwan-usb")];

/// The number of hex digits of a MAC in a name.
const MAC_HEX_DIGITS: usize = 12;

/// The prefix of `name` when it is a prefix and 12 hex digits; `None` for every other name.
pub fn mac_form_prefix(name: &str) -> Option<&'static str> {
    MAC_FORMS
        .iter()
        .map(|(p, _)| *p)
        .find(|p| name.strip_prefix(p).is_some_and(|rest| rest.len() == MAC_HEX_DIGITS && rest.bytes().all(|b| b.is_ascii_hexdigit())))
}

/// `name` as it may leave the host: the alias of its kind for the MAC form, else as it is. Two
/// MAC-form names of one kind get the same alias (no MAC part stays to keep them apart).
pub fn iface_alias(name: &str) -> Cow<'_, str> {
    Cow::Borrowed(alias_of(name).unwrap_or(name))
}

/// The alias of `name` when it is made from a MAC.
pub(crate) fn alias_of(name: &str) -> Option<&'static str> {
    mac_form_prefix(name).and_then(|p| MAC_FORMS.iter().find(|(q, _)| *q == p)).map(|(_, alias)| *alias)
}

/// `text` with each MAC-form name in it replaced by its alias ([`iface_alias`]). A name is a
/// maximal run of ASCII letters and digits; every other byte stays. A support pack passes its free
/// text (headline, findings, incident details) through it (task 0490, ADR 0018 D5 rule 2).
pub fn alias_mac_names(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let (mut kept, mut i) = (0, 0);
    while i < bytes.len() {
        if !bytes[i].is_ascii_alphanumeric() {
            i += 1;
            continue;
        }
        // A run starts and ends next to an ASCII byte: both are char boundaries.
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
            i += 1;
        }
        let run = &text[start..i];
        let alias = iface_alias(run);
        if alias != run {
            out.push_str(&text[kept..start]);
            out.push_str(&alias);
            kept = i;
        }
    }
    if kept == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[kept..]);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::{alias_mac_names, iface_alias, mac_form_prefix};

    #[test]
    fn a_text_names_each_mac_form_name_by_its_alias() {
        let rows = [
            ("other Wi-Fi wlan0 (5 GHz) was OK", "other Wi-Fi wlan0 (5 GHz) was OK"),
            ("other Wi-Fi wlx00c0ca123456 (5 GHz) was OK", "other Wi-Fi wifi-usb (5 GHz) was OK"),
            ("wlx00c0ca123456: never had link", "wifi-usb: never had link"),
            ("wlx00c0ca123456 and enx00e04c680001, not wlx00c0ca1234567", "wifi-usb and eth-usb, not wlx00c0ca1234567"),
            ("шлях wlx00c0ca123456 був", "шлях wifi-usb був"),
            ("", ""),
        ];
        for (text, shown) in rows {
            assert_eq!(alias_mac_names(text), shown, "{text}");
        }
    }

    #[test]
    fn only_a_name_made_from_a_mac_gets_an_alias() {
        let rows = [
            ("wlx00c0ca123456", Some("wlx"), "wifi-usb"),
            ("enx00e04c680001", Some("enx"), "eth-usb"),
            ("wwx0a1b2c3d4e5f", Some("wwx"), "wwan-usb"),
            ("wlxA0B1C2D3E4F5", Some("wlx"), "wifi-usb"),
            ("wlan0", None, "wlan0"),
            ("wlan0abc", None, "wlan0abc"),
            ("eth0", None, "eth0"),
            ("wlo1", None, "wlo1"),
            ("enp0s31f6", None, "enp0s31f6"),
            ("wlx00c0ca12345", None, "wlx00c0ca12345"),
            ("wlx00c0ca1234567", None, "wlx00c0ca1234567"),
            ("wlx00c0ca12345g", None, "wlx00c0ca12345g"),
            ("enx", None, "enx"),
            ("wifi-usb", None, "wifi-usb"),
        ];
        for (name, prefix, shown) in rows {
            assert_eq!((mac_form_prefix(name), iface_alias(name).as_ref()), (prefix, shown), "{name}");
        }
    }
}
