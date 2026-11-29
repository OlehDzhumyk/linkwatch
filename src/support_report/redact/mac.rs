//! MAC addresses in free text. The vendor half (the first three octets) stays, because it says
//! only which maker built the device. The device half (the last three octets) is masked, because
//! it names one device.

/// Masks the device half of every MAC address in `raw`. Three forms are known:
/// `aa:bb:cc:dd:ee:ff` (also with `-`), `aabb.ccdd.eeff` and `aabbccddeeff`.
pub(super) fn mask_macs(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < raw.len() {
        if let Some((len, masked)) = mac_at(raw, i) {
            out.push_str(&masked);
            i += len;
            continue;
        }
        let ch = raw[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// The length of the MAC address at `i` and its masked text.
fn mac_at(raw: &str, i: usize) -> Option<(usize, String)> {
    let b = raw.as_bytes();
    if !b[i].is_ascii_hexdigit() {
        return None;
    }
    let prev = i.checked_sub(1).map(|p| b[p]);
    let at = |n: usize| b.get(i + n).copied();
    let lower = |from: usize, to: usize| raw[i + from..i + to].to_ascii_lowercase();
    let alnum = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    if is_sep_form(&b[i..]) && !prev.is_some_and(|c| c.is_ascii_hexdigit()) && !at(17).is_some_and(|c| c.is_ascii_hexdigit()) {
        let sep = b[i + 2] as char;
        return Some((17, format!("{}{sep}xx{sep}xx{sep}xx", lower(0, 8))));
    }
    // `aabb.ccdd.eeff`: not part of a longer dotted number.
    if is_cisco_form(&b[i..])
        && !alnum(prev)
        && prev != Some(b'.')
        && !alnum(at(14))
        && !(at(14) == Some(b'.') && at(15).is_some_and(|c| c.is_ascii_hexdigit()))
    {
        return Some((14, format!("{}.{}xx.xxxx", lower(0, 4), lower(5, 7))));
    }
    // `aabbccddeeff`: at least one letter, so that a 12-digit number (a date) is not a MAC.
    let plain = b.len() >= i + 12 && b[i..i + 12].iter().all(u8::is_ascii_hexdigit) && b[i..i + 12].iter().any(u8::is_ascii_alphabetic);
    if plain && !alnum(prev) && !alnum(at(12)) {
        return Some((12, format!("{}xxxxxx", lower(0, 6))));
    }
    None
}

/// `aa:bb:cc:dd:ee:ff` or the same with `-`.
fn is_sep_form(b: &[u8]) -> bool {
    if b.len() < 17 || (b[2] != b':' && b[2] != b'-') {
        return false;
    }
    (0..6).all(|n| b[n * 3].is_ascii_hexdigit() && b[n * 3 + 1].is_ascii_hexdigit() && (n == 5 || b[n * 3 + 2] == b[2]))
}

/// `aabb.ccdd.eeff`.
fn is_cisco_form(b: &[u8]) -> bool {
    b.len() >= 14 && (0..3).all(|g| b[g * 5..g * 5 + 4].iter().all(u8::is_ascii_hexdigit) && (g == 2 || b[g * 5 + 4] == b'.'))
}
