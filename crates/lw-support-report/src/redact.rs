//! Redaction of free text in the support pack: paths, tokens and the device half of MACs;
//! IPv4 and IPv6 addresses, SSIDs and the host name in strict mode. Addresses, MACs and SSIDs go
//! through the one masker of free text, `lw_model::mask_text` (task 0492).

mod paths;
#[cfg(test)]
mod tests;
mod words;

use super::RedactionLevel;
use crate::model::{Audience, alias_mac_names, mask_text};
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

    /// `raw` as it may leave the host at this level. A name made from a MAC becomes its alias at
    /// every level, `none` too (ADR 0018 D5 rule 2, task 0490).
    pub(super) fn text(&self, raw: &str) -> String {
        let mut out = paths::strip_paths_and_secrets(&alias_mac_names(raw));
        let audience = match self.level {
            RedactionLevel::None => None,
            RedactionLevel::Standard => Some(Audience::PackStandard),
            RedactionLevel::Strict => Some(Audience::PackStrict),
        };
        if let Some(to) = audience {
            out = mask_text(&out, to).into_owned();
        }
        if self.level == RedactionLevel::Strict {
            for (needle, repl) in &self.secrets_and_ids {
                if !needle.is_empty() {
                    out = replace_case_insensitive(&out, needle, repl);
                }
            }
        }
        out
    }

    pub(super) fn point_label(&self, idx: usize, raw: &str, word: &str) -> String {
        if self.level == RedactionLevel::Strict {
            let letter = ((b'A') + ((idx % 26) as u8)) as char;
            return format!("{word} {letter}");
        }
        let cleaned = self.text(raw);
        if cleaned.trim().is_empty() { format!("{word} {}", idx + 1) } else { cleaned }
    }
}

/// Replaces every whole-word, ASCII case-insensitive `needle` in `hay`. Each search starts after
/// the previous match start, so the work grows linearly with `hay` for a given `needle`.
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
            // Not a whole word: keep the text up to one character past the match start and search
            // on from there. Stepping one character from `pos` instead searched the same gap again
            // for every character before the match (quadratic in the text length).
            let next = abs + hay[abs..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&hay[pos..next]);
            pos = next;
        }
    }
    out.push_str(&hay[pos..]);
    out
}
