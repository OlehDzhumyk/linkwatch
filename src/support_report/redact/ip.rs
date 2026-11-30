//! IP addresses in free text. Both families are replaced by documentation addresses
//! (RFC 5737 and RFC 3849), so the text still shows which kind of address stood there.

/// Private, shared, link-local and loopback IPv4 addresses.
fn is_private_v4(o: [u8; 4]) -> bool {
    o[0] == 10
        || (o[0] == 172 && (16..=31).contains(&o[1]))
        || (o[0] == 192 && o[1] == 168)
        || (o[0] == 100 && (64..=127).contains(&o[1]))
        || (o[0] == 169 && o[1] == 254)
        || o[0] == 127
}

pub(super) fn mask_ipv4s(raw: &str) -> String {
    let b = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < b.len() {
        if b[i].is_ascii_digit()
            && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'.'))
            && let Some((end, octets, prefix)) = parse_ipv4_prefix(&raw[i..])
        {
            if ends_address(b, i + end) {
                if is_private_v4(octets) {
                    if prefix.is_some() {
                        out.push_str("192.0.2.0");
                    } else if octets[3] == 1 || octets[3] == 254 {
                        out.push_str("192.0.2.1");
                    } else {
                        out.push_str("192.0.2.10");
                    }
                } else if prefix.is_some() {
                    out.push_str("198.51.100.0");
                } else {
                    out.push_str("198.51.100.1");
                }
                if let Some(p) = prefix {
                    out.push('/');
                    out.push_str(&p);
                }
                i += end;
                continue;
            }
        }
        let ch = raw[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Whether an address that ends at `end` is complete. A letter, a digit or a dot that goes on
/// into a word (`1.2.3.4.example`, `1.2.3.4.5`) means it is part of something else; a full stop
/// at the end of a sentence (`at 192.0.2.5.`) does not.
fn ends_address(b: &[u8], end: usize) -> bool {
    match b.get(end) {
        None => true,
        Some(c) if c.is_ascii_alphanumeric() => false,
        Some(b'.') => !b.get(end + 1).is_some_and(u8::is_ascii_alphanumeric),
        Some(_) => true,
    }
}

fn parse_ipv4_prefix(s: &str) -> Option<(usize, [u8; 4], Option<String>)> {
    let mut end = 0usize;
    for (idx, ch) in s.char_indices() {
        if ch.is_ascii_digit() || ch == '.' {
            end = idx + 1;
        } else {
            break;
        }
    }
    // A full stop after the digits ends the sentence; it is not part of the address.
    let end = s[..end].trim_end_matches('.').len();
    let ip_part = &s[..end];
    let parts: Vec<&str> = ip_part.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut octets = [0u8; 4];
    for (idx, p) in parts.iter().enumerate() {
        if p.is_empty() || p.len() > 3 {
            return None;
        }
        octets[idx] = p.parse::<u8>().ok()?;
    }
    if s[end..].starts_with('/') {
        let mut p_end = end + 1;
        for (idx, ch) in s[end + 1..].char_indices() {
            if ch.is_ascii_digit() {
                p_end = end + 1 + idx + 1;
            } else {
                break;
            }
        }
        if p_end > end + 1 {
            return Some((p_end, octets, Some(s[end + 1..p_end].to_string())));
        }
    }
    Some((end, octets, None))
}

/// What is left of an IPv6 address: a documentation address, or a documentation prefix with the
/// length of the original. Link-local and unique-local addresses get one prefix, all others
/// another, as IPv4 keeps private and public apart.
fn v6_replacement(ip: std::net::Ipv6Addr, prefix_len: Option<&str>) -> String {
    let s0 = ip.segments()[0];
    let private = s0 & 0xffc0 == 0xfe80 || s0 & 0xfe00 == 0xfc00 || ip.to_ipv4_mapped().is_some_and(|v| is_private_v4(v.octets()));
    let base = if private { "2001:db8::" } else { "2001:db8:1::" };
    match prefix_len {
        Some(p) => format!("{base}/{p}"),
        None => format!("{base}10"),
    }
}

fn is_v6_char(c: u8) -> bool {
    c.is_ascii_hexdigit() || c == b':' || c == b'.'
}

/// Replaces IPv6 addresses (`2001:db8::1`, `[2001:db8::1]:80`, `fe80::1%eth0`) and prefixes
/// (`2001:db8:abcd::/56`). `::` and `::1` stay: they name no network.
pub(super) fn mask_ipv6s(raw: &str) -> String {
    let b = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < b.len() {
        if is_v6_char(b[i]) {
            let run_end = i + b[i..].iter().take_while(|c| is_v6_char(**c)).count();
            i = mask_v6_run(raw, i, run_end, &mut out);
            continue;
        }
        let ch = raw[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Handles the run of address characters `raw[start..end]`; returns where to go on.
fn mask_v6_run(raw: &str, start: usize, end: usize, out: &mut String) -> usize {
    let b = raw.as_bytes();
    let mut s = start;
    // A run glued to a word (`cafe::1` in `xcafe::1`) is not an address. A single colon
    // after a word is a separator (`ip:2001:db8::1`).
    if start > 0 && b[start - 1].is_ascii_alphanumeric() {
        if b[start] == b':' && b.get(start + 1) != Some(&b':') {
            s += 1;
            out.push(':');
        } else {
            out.push_str(&raw[start..end]);
            return end;
        }
    }
    // Longest candidate that parses; a closing full stop or colon belongs to the sentence.
    let mut e = end;
    let ip = loop {
        if e <= s {
            out.push_str(&raw[s..end]);
            return end;
        }
        if let Ok(ip) = raw[s..e].parse::<std::net::Ipv6Addr>() {
            break ip;
        }
        if !matches!(b[e - 1], b'.' | b':') {
            out.push_str(&raw[s..end]);
            return end;
        }
        e -= 1;
    };
    if ip.is_unspecified() || ip.is_loopback() {
        out.push_str(&raw[s..e]);
        return e;
    }
    let mut next = e;
    if b.get(next) == Some(&b'%') {
        next += 1 + b[next + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(**c, b'_' | b'-' | b'.')).count();
    }
    let digits = if b.get(next) == Some(&b'/') { b[next + 1..].iter().take_while(|c| c.is_ascii_digit()).count() } else { 0 };
    let prefix_len = (1..=3).contains(&digits).then(|| &raw[next + 1..next + 1 + digits]);
    out.push_str(&v6_replacement(ip, prefix_len));
    next + if prefix_len.is_some() { 1 + digits } else { 0 }
}
