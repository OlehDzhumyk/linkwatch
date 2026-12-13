//! What a push may show (task 0456, 0459). A push can go to a public ntfy server, so its text has no
//! MAC address, no non-public IPv4 or IPv6 address, no SSID and no interface name made from a MAC.
//! The detector code, the severity, the interface name and the role words ("gateway", "DHCP
//! server", "BSSID", "our network") stay, so the reader knows what broke. The full detail stays in
//! the local record (`Record::Event`) and the web UI. A public address stays: it names no one's
//! network. Every alert passes here in `build_http_request`; the masker is the one of free text,
//! `lw_model::mask_text` (task 0492).

use crate::local_prefixes::Prefix;
use lw_model::{Audience, mask_text};

/// `text` with every SSID, MAC address, non-public address and MAC-form interface name replaced.
/// `owned` are the IPv6 /64 prefixes of this host (`local_prefixes`).
pub(crate) fn redact(text: &str, owned: &[Prefix]) -> String {
    mask_text(text, Audience::Push { owned }).into_owned()
}
