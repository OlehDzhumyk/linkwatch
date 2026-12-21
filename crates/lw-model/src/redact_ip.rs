//! IPv4 and IPv6 addresses in free text (task 0492).

use std::net::{Ipv4Addr, Ipv6Addr};

/// An IPv6 group has at most 4 hex digits; a longer word before a colon is a label.
const MAX_GROUP_DIGITS: usize = 4;
/// An address glued to a word (`xcafe::1`) has at least this many groups.
const MIN_GLUED_GROUPS: usize = 2;
/// A prefix length of IPv6 has 1 to 3 digits (`/56`, `/128`).
const MAX_V6_PREFIX_DIGITS: usize = 3;
/// The longest run that `parsed_at` reads. An IPv6 text has at most 45 bytes; a longer candidate
/// never parses. The cap keeps a hostile run of hex digits and colons O(L) in all (review 0540 f2).
const MAX_ADDRESS_RUN: usize = 64;

/// An IPv4 address that was found: where it ends, the address, and whether `/n` follows.
pub(crate) struct V4 {
    pub(crate) end: usize,
    pub(crate) ip: Ipv4Addr,
    pub(crate) prefix: bool,
}

/// An IPv6 address that was found: where the address ends, where its zone (`%wlan0`) ends, the
/// address, and whether `/n` follows.
pub(crate) struct V6 {
    pub(crate) addr_end: usize,
    pub(crate) end: usize,
    pub(crate) ip: Ipv6Addr,
    pub(crate) prefix: bool,
}

/// The IPv4 address at `i`. It does not start inside a number or a hex word, nor after the dot of
/// a number (`v1.2.3.4.5`, `x1.10.0.0.1`); a full stop after it ends the sentence (`at 10.0.0.1.`).
/// A word before or after it does not hide it (`app.10.0.0.1.nip.io`, `upstream:10.0.0.1`).
pub(crate) fn v4_at(text: &str, i: usize) -> Option<V4> {
    let b = text.as_bytes();
    if !b[i].is_ascii_digit() {
        return None;
    }
    let starts = match i.checked_sub(1).map(|p| b[p]) {
        None => true,
        Some(b'.') => i < 2 || !b[i - 2].is_ascii_digit(),
        Some(c) => !c.is_ascii_hexdigit(),
    };
    if !starts {
        return None;
    }
    let run = b[i..].iter().take_while(|c| c.is_ascii_digit() || **c == b'.').count();
    let candidate = text[i..i + run].trim_end_matches('.');
    let ip = parse_v4(candidate)?;
    let end = i + candidate.len();
    let prefix = b.get(end) == Some(&b'/') && b.get(end + 1).is_some_and(u8::is_ascii_digit);
    Some(V4 { end, ip, prefix })
}

/// Four parts of 1 to 3 digits, each at most 255. A leading zero is allowed (`010`).
fn parse_v4(s: &str) -> Option<Ipv4Addr> {
    let mut octets = [0u8; 4];
    let mut parts = s.split('.');
    for o in &mut octets {
        let p = parts.next().filter(|p| (1..=3).contains(&p.len()))?;
        *o = p.parse().ok()?;
    }
    parts.next().is_none().then_some(Ipv4Addr::from(octets))
}

/// The IPv6 address at `i`. It does not start inside a hex word or an address. After a `:` it
/// starts unless that colon is inside an address (`gateway:fe80::1` starts one; in
/// `2001:4860:4860::8888` the tail `4860:4860::8888` is no address, task 0464).
pub(crate) fn v6_at(text: &str, i: usize) -> Option<V6> {
    let b = text.as_bytes();
    if !(b[i].is_ascii_hexdigit() || b[i] == b':') {
        return None;
    }
    let starts = match i.checked_sub(1).map(|p| b[p]) {
        None | Some(b'.') => true,
        Some(b':') => !colon_in_address(text, i - 1),
        Some(c) => !c.is_ascii_hexdigit(),
    };
    if !starts {
        return None;
    }
    let (ip, len) = parsed_at(text, i)?;
    // Glued to a word, one group is code, not an address (`std::vector`, `io::Error`).
    let glued = i.checked_sub(1).is_some_and(|p| b[p].is_ascii_alphanumeric());
    if glued && text[i..i + len].split(':').filter(|g| !g.is_empty()).count() < MIN_GLUED_GROUPS {
        return None;
    }
    let addr_end = i + len;
    let end = addr_end + zone_len(&text[addr_end..]);
    let digits = if b.get(end) == Some(&b'/') { b[end + 1..].iter().take_while(|c| c.is_ascii_digit()).count() } else { 0 };
    let prefix = (1..=MAX_V6_PREFIX_DIGITS).contains(&digits);
    if end == addr_end && !prefix && is_code(text, i, addr_end, ip) {
        return None;
    }
    Some(V6 { addr_end, end, ip, prefix })
}

/// The IPv6 form `text[i..end]` is a part of a code path, not an address (`e::ce` in `core::cell`,
/// task 0553). All of these are true:
/// - A letter or digit touches it: it is cut out of a word.
/// - Its one separator is `::`, and each side of that is empty or a name (no digit starts a name; a
///   word before it, `sha2::core`, holds the start of the first name).
/// - No home network has its first group, so no address of a home is shown. Its last group is no
///   such group too: an address can start there (`core::fe80::1`).
/// - It is not the tail of a longer address ([`after_separator`]), and no `.` or `-` with a digit
///   follows (`b10.0.0.1`, `a02-00-…`).
fn is_code(text: &str, i: usize, end: usize, ip: Ipv6Addr) -> bool {
    let b = text.as_bytes();
    let in_word = i.checked_sub(1).is_some_and(|p| b[p].is_ascii_alphanumeric());
    let digit = |at: usize| b.get(at).is_some_and(u8::is_ascii_digit);
    let path = text[i..end].split_once("::").is_some_and(|(first, second)| {
        !first.contains(':') && !second.contains([':', '.']) && !second.starts_with(|c: char| c.is_ascii_digit())
    });
    (in_word || b.get(end).is_some_and(u8::is_ascii_alphanumeric))
        && path
        && (in_word || !digit(i))
        && ![ip.segments()[0], ip.segments()[7]].into_iter().any(in_home_range)
        && !after_separator(b, i)
        && !(matches!(b.get(end), Some(b'.' | b'-')) && digit(end + 1))
}

/// The first group of an address that a network can have: 2000::/3 (global) or fc00::/6 and above
/// (unique local, link-local, multicast).
fn in_home_range(group: u16) -> bool {
    matches!(group, 0x2000..=0x3fff | 0xfc00..)
}

/// The form at `i` can be the tail of an address whose first group is glued to a word: a `.` or
/// one `:` is before it (`node2001:db8::ab`), or a `::` after such a group (`nodefe80::ab::`).
/// Another name before the `::` is a path (`serde::de::Error`).
fn after_separator(b: &[u8], i: usize) -> bool {
    match &b[..i] {
        [.., b'.'] => true,
        [head @ .., b':', b':'] => head
            .last_chunk::<MAX_GROUP_DIGITS>()
            .and_then(|g| std::str::from_utf8(g).ok())
            .and_then(|g| u16::from_str_radix(g, 16).ok())
            .is_some_and(in_home_range),
        [.., b':'] => true,
        _ => false,
    }
}

/// The `:` at `colon` is inside an address: the word before it is a group (1 to 4 hex digits) and
/// the address read from the start of its run reaches past the colon. An empty word, a non-ASCII
/// word, a longer word or an invalid run is a label (`added:fe80::1`). Only the 5 bytes before the
/// colon are read for the word: a longer word is a label anyway (review 0540 f2).
/// Review 0545 f8: the address is read from the start of the run, not from the word. In a run of
/// more than 8 groups the first address ends at a colon; an address after that colon starts
/// there (`<8 groups>:fd12::1`). Read from the word, the tail joined the word and stayed visible.
fn colon_in_address(text: &str, colon: usize) -> bool {
    let b = text.as_bytes();
    let low = colon.saturating_sub(MAX_GROUP_DIGITS + 1);
    let start = match b[low..colon].iter().rposition(|c| !c.is_ascii_alphanumeric()) {
        Some(p) => low + p + 1,
        None if low == 0 => 0,
        None => return false,
    };
    let group = &b[start..colon];
    (1..=MAX_GROUP_DIGITS).contains(&group.len())
        && group.iter().all(u8::is_ascii_hexdigit)
        && run_start(b, start).is_some_and(|run| parsed_at(text, run).is_some_and(|(_, len)| run + len > colon))
}

/// The start of the run of hex digits, colons and dots that holds `at`, at most
/// [`MAX_ADDRESS_RUN`] bytes back. `None` for a longer run: no address read from its start reaches
/// `at`, so the colon is no part of one and an address may start after it (privacy first).
fn run_start(b: &[u8], at: usize) -> Option<usize> {
    let low = at.saturating_sub(MAX_ADDRESS_RUN);
    let in_run = |c: &u8| c.is_ascii_hexdigit() || matches!(c, b':' | b'.');
    match b[low..at].iter().rposition(|c| !in_run(c)) {
        Some(p) => Some(low + p + 1),
        None if low == 0 => Some(0),
        None => None,
    }
}

/// The longest address at `start`: the run of hex digits, colons and dots, cut at its last `.` or
/// `:` until it parses. What is cut belongs to the sentence (`fe80::1: down`, `fe80::1.`), to a
/// word (`fd00::1.dev`, `fe80::1:deadbeef`) or is a port (`<8 groups>:53`, task 0540 f7). Only
/// the first [`MAX_ADDRESS_RUN`] bytes are read.
fn parsed_at(text: &str, start: usize) -> Option<(Ipv6Addr, usize)> {
    let b = &text.as_bytes()[start..];
    let run = b.iter().take(MAX_ADDRESS_RUN).take_while(|c| c.is_ascii_hexdigit() || matches!(c, b':' | b'.')).count();
    let mut candidate = &text[start..start + run];
    loop {
        // An address has a colon and a hex digit: `::` alone is punctuation, `1.2.3.4` is IPv4.
        if candidate.contains(':')
            && candidate.bytes().any(|c| c.is_ascii_hexdigit())
            && let Ok(ip) = candidate.parse()
        {
            return Some((ip, candidate.len()));
        }
        candidate = &candidate[..candidate.rfind([':', '.'])?];
    }
}

/// `%wlan0` after an address (RFC 4007). A dot ends the zone, unless a letter or digit follows
/// (`eth0.10`).
fn zone_len(rest: &str) -> usize {
    let Some(zone) = rest.strip_prefix('%') else { return 0 };
    let b = zone.as_bytes();
    let n = (0..b.len())
        .take_while(|&i| {
            b[i].is_ascii_alphanumeric()
                || matches!(b[i], b'_' | b'-')
                || (b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_alphanumeric))
        })
        .count();
    if n == 0 { 0 } else { 1 + n }
}
