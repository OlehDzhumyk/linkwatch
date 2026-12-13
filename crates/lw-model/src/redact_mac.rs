//! MAC addresses in free text (task 0492). Three forms: `aa:bb:cc:dd:ee:ff` (also with `-`, and
//! longer runs such as an EUI-64), `aabb.ccdd.eeff` and `aabbccddeeff`.

/// The number of hex pairs of a MAC (EUI-48). A longer run of pairs (EUI-64) is one address too.
const MAC_PAIRS: usize = 6;

/// The form of a MAC that was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MacForm {
    /// Pairs with one separator: the separator and the number of pairs.
    Pairs { sep: u8, pairs: usize },
    /// `aabb.ccdd.eeff`.
    Dotted,
    /// `aabbccddeeff`.
    Plain,
}

/// The MAC that starts at `i`: where it ends and its form.
pub(crate) fn mac_at(text: &str, i: usize) -> Option<(usize, MacForm)> {
    let b = text.as_bytes();
    if !b[i].is_ascii_hexdigit() {
        return None;
    }
    pairs_at(b, i).or_else(|| dotted_at(b, i)).or_else(|| plain_at(b, i))
}

/// `aa:bb:cc:dd:ee:ff`. A hex digit after the last pair makes it something else. A run may follow
/// any byte (`mac:02:…`, `bad02:…`, review 0491 r1 f5); inside a word it is exactly 6 pairs, so
/// that `mac:02:aa:…` starts at `02`, not at the `ac` of the word.
fn pairs_at(b: &[u8], i: usize) -> Option<(usize, MacForm)> {
    let pair = |at: usize| b.get(at).is_some_and(u8::is_ascii_hexdigit) && b.get(at + 1).is_some_and(u8::is_ascii_hexdigit);
    let sep = *b.get(i + 2).filter(|c| matches!(c, b':' | b'-'))?;
    if !pair(i) {
        return None;
    }
    let (mut end, mut pairs) = (i + 2, 1);
    while b.get(end) == Some(&sep) && pair(end + 1) {
        (end, pairs) = (end + 3, pairs + 1);
    }
    let in_word = i > 0 && b[i - 1].is_ascii_alphanumeric();
    let fits = if in_word { pairs == MAC_PAIRS } else { pairs >= MAC_PAIRS };
    (fits && !b.get(end).is_some_and(u8::is_ascii_hexdigit)).then_some((end, MacForm::Pairs { sep, pairs }))
}

/// `aabb.ccdd.eeff`: not part of a word or of a longer dotted number.
fn dotted_at(b: &[u8], i: usize) -> Option<(usize, MacForm)> {
    let at = |n: usize| b.get(i + n).copied();
    let alnum = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    let prev = i.checked_sub(1).map(|p| b[p]);
    let form = b.len() >= i + 14
        && (0..3).all(|g| b[i + g * 5..i + g * 5 + 4].iter().all(u8::is_ascii_hexdigit) && (g == 2 || b[i + g * 5 + 4] == b'.'));
    let alone =
        !alnum(prev) && prev != Some(b'.') && !alnum(at(14)) && !(at(14) == Some(b'.') && at(15).is_some_and(|c| c.is_ascii_hexdigit()));
    (form && alone).then_some((i + 14, MacForm::Dotted))
}

/// `aabbccddeeff`: a word of 12 hex digits with at least one letter, so that a 12-digit number (a
/// date) is no MAC.
fn plain_at(b: &[u8], i: usize) -> Option<(usize, MacForm)> {
    let word = b.get(i..i + 12)?;
    let alnum = |c: Option<&u8>| c.is_some_and(u8::is_ascii_alphanumeric);
    let alone = !alnum(i.checked_sub(1).and_then(|p| b.get(p))) && !alnum(b.get(i + 12));
    (alone && word.iter().all(u8::is_ascii_hexdigit) && word.iter().any(u8::is_ascii_alphabetic)).then_some((i + 12, MacForm::Plain))
}

/// The MAC `mac` (in `form`) with its device half masked: the vendor half (the first three
/// octets) says only which maker built the device; the rest names one device.
pub(crate) fn vendor_half(mac: &str, form: MacForm) -> String {
    match form {
        MacForm::Pairs { sep, pairs } => {
            let mut out = mac[..8].to_ascii_lowercase();
            for _ in 3..pairs {
                out.push(char::from(sep));
                out.push_str("xx");
            }
            out
        }
        MacForm::Dotted => format!("{}.{}xx.xxxx", mac[..4].to_ascii_lowercase(), mac[5..7].to_ascii_lowercase()),
        MacForm::Plain => format!("{}xxxxxx", mac[..6].to_ascii_lowercase()),
    }
}
