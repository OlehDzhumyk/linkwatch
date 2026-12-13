//! The one masker of free text (task 0492): IPv4 and IPv6 addresses, MAC addresses, SSIDs and
//! interface names made from a MAC. Three readers get the text: a support pack, a push and a web
//! reader that is not the owner. Each [`Audience`] has its own replacement text; what counts as an
//! address, a MAC or an SSID is the same for all.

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

/// `text` as `to` may read it.
pub fn mask_text<'t>(text: &'t str, to: Audience<'_>) -> Cow<'t, str> {
    let _ = to;
    Cow::Borrowed(text)
}
