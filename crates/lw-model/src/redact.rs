//! The one masker of free text (task 0492): IPv4 and IPv6 addresses, MAC addresses, SSIDs and
//! interface names made from a MAC. Three readers get the text: a support pack, a push and a web
//! reader that is not the owner. Each [`Audience`] has its own replacement text
//! (`redact_shown`); what counts as an address, a MAC or an SSID is the same for all: the union of
//! the three maskers before (lw-support-report, lw-notify, lw-web guest view).

use crate::redact_ip::{V4, V6, v4_at, v6_at};
use crate::redact_mac::{MacForm, mac_at};
use crate::redact_shown::shown;
use crate::redact_ssid::{Ssid, ssid_at};
use std::borrow::Cow;

/// Who reads the text, and so what each found value becomes.
#[derive(Debug, Clone, Copy)]
pub enum Audience<'a> {
    /// A support pack at level `standard`: the device half of each MAC goes; the rest stays.
    PackStandard,
    /// A support pack at level `strict`: also addresses (by documentation addresses) and SSIDs.
    PackStrict,
    /// A push: a MAC, every non-global address and an SSID become a role word. `owned` are the IPv6
    /// /64 prefixes of this host: a global address in one of them names the home.
    Push { owned: &'a [[u8; 8]] },
    /// A web reader that is not the owner: every address, MAC and SSID becomes `[hidden]`.
    Guest,
}

impl Audience<'_> {
    /// Whether this reader may see addresses and SSIDs as they are (only MACs are its business).
    fn macs_only(self) -> bool {
        matches!(self, Self::PackStandard)
    }
}

/// A value found in the text, from its start to `end`.
pub(crate) struct Hit {
    pub(crate) end: usize,
    pub(crate) found: Found,
}

impl Hit {
    /// Where the reading goes on after a value that the reader keeps: the end of the value, but
    /// the end of the address for an IPv6 address with a zone (`%wlx…`).
    fn kept_end(&self) -> usize {
        match &self.found {
            Found::V6(v6) => v6.addr_end,
            Found::Iface(_) | Found::Mac(_) | Found::V4(_) | Found::Ssid(_) => self.end,
        }
    }
}

pub(crate) enum Found {
    /// An interface name made from a MAC, and its alias (`crate::iface_alias`).
    Iface(&'static str),
    Mac(MacForm),
    V4(V4),
    V6(V6),
    Ssid(Ssid),
}

/// `text` as `to` may read it. A text with nothing to change comes back borrowed.
pub fn mask_text<'t>(text: &'t str, to: Audience<'_>) -> Cow<'t, str> {
    let mut out = String::new();
    let (mut kept, mut i, mut changed) = (0, 0, false);
    while i < text.len() {
        // Every value starts with an ASCII byte, so `i` is a char boundary whenever a finder reads.
        let Some(hit) = hit_at(text, i, to) else {
            i += 1;
            continue;
        };
        match shown(text, i, &hit, to) {
            Some((replacement, end)) => {
                out.push_str(&text[kept..i]);
                out.push_str(&replacement);
                (kept, i, changed) = (end, end, true);
            }
            // A value that this reader may see is read as a whole: no address starts inside it.
            // The zone of a kept address is read on: it can be a MAC-form name (task 0540 f8).
            None => i = hit.kept_end(),
        }
    }
    if !changed {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[kept..]);
    Cow::Owned(out)
}

/// The value that starts at `i`, if one does. An interface name before a MAC (`enx…` holds one),
/// an SSID before its value, a MAC before an IPv6 address (an EUI-64 parses as one).
fn hit_at(text: &str, i: usize, to: Audience<'_>) -> Option<Hit> {
    if !text.as_bytes()[i].is_ascii() {
        return None;
    }
    if let Some((end, alias)) = iface_at(text, i) {
        return Some(Hit { end, found: Found::Iface(alias) });
    }
    if !to.macs_only()
        && let Some(s) = ssid_at(text, i)
    {
        return Some(Hit { end: s.end.max(s.value.1), found: Found::Ssid(s) });
    }
    if let Some((end, form)) = mac_at(text, i) {
        return Some(Hit { end, found: Found::Mac(form) });
    }
    if to.macs_only() {
        return None;
    }
    if let Some(v6) = v6_at(text, i) {
        return Some(Hit { end: v6.end, found: Found::V6(v6) });
    }
    v4_at(text, i).map(|v4| Hit { end: v4.end, found: Found::V4(v4) })
}

/// The interface name made from a MAC that starts at `i` (`wlx00c0ca123456`): a word of ASCII
/// letters and digits.
fn iface_at(text: &str, i: usize) -> Option<(usize, &'static str)> {
    let b = text.as_bytes();
    if !b[i].is_ascii_alphabetic() || i.checked_sub(1).is_some_and(|p| b[p].is_ascii_alphanumeric()) {
        return None;
    }
    let end = i + b[i..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
    crate::iface_alias::alias_of(&text[i..end]).map(|alias| (end, alias))
}
