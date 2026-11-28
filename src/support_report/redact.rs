//! Redaction of free text in the support pack: paths, tokens, MACs; IPs, SSIDs and host name in strict mode.

use super::RedactionLevel;
use crate::session::SessionResult;

#[derive(Clone)]
pub(super) struct Redactor {
    level: RedactionLevel,
    secrets_and_ids: Vec<(String, String)>,
}

impl Redactor {
    pub(super) fn new(level: RedactionLevel, sessions: &[SessionResult]) -> Self {
        let mut pairs = Vec::new();
        if level == RedactionLevel::Strict {
            for s in sessions {
                if let Some(m) = &s.meta
                    && !m.host.trim().is_empty()
                {
                    pairs.push((m.host.trim().to_string(), "[host]".to_string()));
                }
            }
        }
        Self { level, secrets_and_ids: pairs }
    }

    pub(super) fn text(&self, raw: &str) -> String {
        let mut out = strip_fs_paths_and_tokens(raw);
        if matches!(self.level, RedactionLevel::Standard | RedactionLevel::Strict) {
            out = mask_macs(&out);
        }
        if self.level == RedactionLevel::Strict {
            out = mask_ipv4s(&out);
            out = mask_ssid_mentions(&out);
            for (needle, repl) in &self.secrets_and_ids {
                if !needle.is_empty() {
                    out = replace_case_insensitive(&out, needle, repl);
                }
            }
        }
        out
    }

    pub(super) fn point_label(&self, idx: usize, raw: &str) -> String {
        if self.level == RedactionLevel::Strict {
            let letter = ((b'A') + ((idx % 26) as u8)) as char;
            return format!("Point {letter}");
        }
        let cleaned = self.text(raw);
        if cleaned.trim().is_empty() { format!("Point {}", idx + 1) } else { cleaned }
    }
}

fn replace_case_insensitive(hay: &str, needle: &str, repl: &str) -> String {
    if needle.is_empty() {
        return hay.to_string();
    }
    let hay_l = hay.to_ascii_lowercase();
    let needle_l = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(hay.len());
    let mut pos = 0usize;
    while let Some(rel) = hay_l[pos..].find(&needle_l) {
        let abs = pos + rel;
        // Preserve ASCII boundaries when matching short hostnames inside words.
        let left_ok = abs == 0 || !hay.as_bytes()[abs - 1].is_ascii_alphanumeric();
        let right = abs + needle.len();
        let right_ok = right >= hay.len() || !hay.as_bytes()[right].is_ascii_alphanumeric();
        if left_ok && right_ok {
            out.push_str(&hay[pos..abs]);
            out.push_str(repl);
            pos = right;
        } else {
            let next = hay[pos..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&hay[pos..pos + next]);
            pos += next;
        }
    }
    out.push_str(&hay[pos..]);
    out
}

fn strip_fs_paths_and_tokens(raw: &str) -> String {
    let mut words = Vec::new();
    for tok in raw.split(' ') {
        let trimmed = tok.trim_matches(|c: char| matches!(c, ',' | ';' | ')' | '(' | '"' | '\''));
        if trimmed.starts_with("/home/")
            || trimmed.starts_with("/Users/")
            || trimmed.starts_with("/var/")
            || trimmed.starts_with("/etc/")
            || trimmed.starts_with("/tmp/")
            || trimmed.starts_with("C:\\")
        {
            words.push("[path]");
        } else if trimmed.starts_with("token=") || trimmed.starts_with("?token=") {
            words.push("[redacted-token]");
        } else {
            words.push(tok);
        }
    }
    words.join(" ")
}

fn mask_macs(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 17 <= bytes.len()
            && is_mac_slice(&bytes[i..i + 17])
            && (i == 0 || !bytes[i - 1].is_ascii_hexdigit())
            && (i + 17 == bytes.len() || !bytes[i + 17].is_ascii_hexdigit())
        {
            let sep = bytes[i + 2] as char;
            out.push_str("xx");
            out.push(sep);
            out.push_str("xx");
            out.push(sep);
            out.push_str("xx");
            out.push_str(&raw[i + 8..i + 17].to_ascii_lowercase());
            i += 17;
            continue;
        }
        let ch = raw[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_mac_slice(b: &[u8]) -> bool {
    if b.len() != 17 {
        return false;
    }
    let sep = b[2];
    if sep != b':' && sep != b'-' {
        return false;
    }
    for idx in 0..6 {
        let base = idx * 3;
        if !b[base].is_ascii_hexdigit() || !b[base + 1].is_ascii_hexdigit() {
            return false;
        }
        if idx < 5 && b[base + 2] != sep {
            return false;
        }
    }
    true
}

fn mask_ipv4s(raw: &str) -> String {
    let b = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < b.len() {
        if b[i].is_ascii_digit()
            && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'.'))
            && let Some((end, octets, prefix)) = parse_ipv4_prefix(&raw[i..])
        {
            let next_ok = i + end >= b.len() || !(b[i + end].is_ascii_alphanumeric() || b[i + end] == b'.');
            if next_ok {
                let is_priv = octets[0] == 10
                    || (octets[0] == 172 && (16..=31).contains(&octets[1]))
                    || (octets[0] == 192 && octets[1] == 168)
                    || (octets[0] == 100 && (64..=127).contains(&octets[1]))
                    || (octets[0] == 169 && octets[1] == 254)
                    || octets[0] == 127;
                if is_priv {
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

fn parse_ipv4_prefix(s: &str) -> Option<(usize, [u8; 4], Option<String>)> {
    let mut end = 0usize;
    for (idx, ch) in s.char_indices() {
        if ch.is_ascii_digit() || ch == '.' {
            end = idx + 1;
        } else {
            break;
        }
    }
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

fn mask_ssid_mentions(raw: &str) -> String {
    // Mask quoted/token SSID forms like `SSID "MyHome"` / `SSID 'MyHome'` while advancing cursor.
    let mut out = raw.to_string();
    for marker in ["SSID ", "ssid ", "SSID: ", "ssid: "] {
        let mut cursor = 0usize;
        while cursor < out.len() {
            let Some(rel) = out[cursor..].find(marker) else { break };
            let pos = cursor + rel;
            let after = pos + marker.len();
            let rest = &out[after..];
            let repl_end = if let Some(inner) = rest.strip_prefix('"') {
                inner.find('"').map(|k| after + k + 2)
            } else if let Some(inner) = rest.strip_prefix('\'') {
                inner.find('\'').map(|k| after + k + 2)
            } else {
                rest.find(|c: char| c.is_whitespace() || c == ',' || c == ')')
                    .map(|k| after + k)
                    .or(Some(out.len()))
            };
            if let Some(end) = repl_end {
                let repl = "[hidden-ssid]";
                out.replace_range(pos..end, repl);
                cursor = pos + repl.len();
            } else {
                cursor = after;
            }
        }
    }
    out
}
