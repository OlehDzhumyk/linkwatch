//! Redaction of free text in the support pack: paths, tokens and the device half of MACs;
//! IPv4 and IPv6 addresses, SSIDs, the host name and the point names in strict mode. Addresses,
//! MACs and SSIDs go through the one masker of free text, `lw_model::mask_text` (task 0492).

mod paths;
#[cfg(test)]
mod tests;

use super::RedactionLevel;
use crate::model::{Audience, alias_mac_names, mask_text};
use crate::session::SessionResult;

/// The place of a Wi-Fi name until the masker ran, a character of no text: the masker takes a word
/// after "ssid" for a name, and would leave a bracket of `[hidden-ssid]`.
const SSID_MARK: &str = "\u{E000}";
/// The word that the masker writes for a Wi-Fi name in a strict pack.
const HIDDEN_SSID: &str = "[hidden-ssid]";

/// A name that says nothing alone: replacing each "5" of a text would hide the numbers of the pack.
const MIN_NAME_CHARS: usize = 2;

#[derive(Clone)]
pub(super) struct Redactor {
    level: RedactionLevel,
    /// Strict: the names of the computer.
    hosts: Vec<(String, &'static str)>,
    /// Strict: the names of the computer, the Wi-Fi networks and the points, longest first.
    names: Vec<(String, &'static str)>,
}

impl Redactor {
    pub(super) fn new(level: RedactionLevel, sessions: &[SessionResult]) -> Self {
        let (mut hosts, mut names) = (Vec::new(), Vec::new());
        if level == RedactionLevel::Strict {
            for s in sessions {
                add_name(&mut names, &s.label, "[point]");
                let Some(m) = &s.meta else { continue };
                add_name(&mut hosts, &m.host, "[host]");
                for ssid in m.targets.iter().filter_map(|t| t.ssid.as_deref()) {
                    add_name(&mut names, ssid, SSID_MARK);
                }
                for place in [&m.point, &m.label].into_iter().flatten() {
                    add_name(&mut names, place, "[point]");
                }
            }
            names.extend(hosts.iter().cloned());
            names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        }
        Self { level, hosts, names }
    }

    /// `raw` as it may leave the host at this level. A name made from a MAC becomes its alias at
    /// every level, `none` too (ADR 0018 D5 rule 2, task 0490). For a text that linkwatch made: it
    /// names no Wi-Fi network, and a point only by the name of [`Self::name_sessions`].
    pub(super) fn text(&self, raw: &str) -> String {
        self.hide(raw, &self.hosts)
    }

    /// The same for a text of a person or of another device (a note, a router log line): strict also
    /// hides the Wi-Fi names and the point names of the sessions. Not for a text that linkwatch
    /// made: a point named "router" would change what it says.
    pub(super) fn free_text(&self, raw: &str) -> String {
        self.hide(raw, &self.names)
    }

    fn hide(&self, raw: &str, names: &[(String, &'static str)]) -> String {
        let mut out = paths::strip_paths_and_secrets(&alias_mac_names(raw));
        // Before the masker: it hides only the first word after "ssid" of a name with spaces.
        for (name, repl) in names {
            out = replace_case_insensitive(&out, name, repl);
        }
        let audience = match self.level {
            RedactionLevel::None => return out,
            RedactionLevel::Standard => Audience::PackStandard,
            RedactionLevel::Strict => Audience::PackStrict,
        };
        mask_text(&out, audience).replace(SSID_MARK, HIDDEN_SSID)
    }

    /// Strict: the sessions with the point label of the pack as their name, because the findings of
    /// a comparison name each session. `None` for one session and at the other levels.
    pub(super) fn name_sessions(&self, sessions: &[SessionResult], word: &str) -> Option<Vec<SessionResult>> {
        (self.level == RedactionLevel::Strict && sessions.len() > 1).then(|| {
            let mut out = sessions.to_vec();
            for (idx, s) in out.iter_mut().enumerate() {
                s.label = self.point_label(idx, "", word);
            }
            out
        })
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

fn add_name(names: &mut Vec<(String, &'static str)>, raw: &str, repl: &'static str) {
    let name = raw.trim();
    if name.chars().count() >= MIN_NAME_CHARS && !names.iter().any(|(n, _)| n == name) {
        names.push((name.to_string(), repl));
    }
}

/// `text` in lower case with every byte position kept: a letter whose lower case has another
/// length stays.
fn lower_same_len(text: &str) -> String {
    let lower = |c: char| c.to_lowercase().next().filter(|l| c.to_lowercase().len() == 1 && l.len_utf8() == c.len_utf8()).unwrap_or(c);
    text.chars().map(lower).collect()
}

/// `next` continues the word that ends (or starts) with `edge`. A letter of another alphabet does
/// not: Ukrainian adds its endings to a Latin name.
fn same_word(edge: Option<char>, next: Option<char>) -> bool {
    next.is_some_and(|n| n.is_alphanumeric() && edge.is_none_or(|e| e.is_ascii() == n.is_ascii()))
}

/// Replaces every whole-word, case-insensitive `needle` in `hay`. Each search starts after
/// the previous match start, so the work grows linearly with `hay` for a given `needle`.
fn replace_case_insensitive(hay: &str, needle: &str, repl: &str) -> String {
    if needle.is_empty() {
        return hay.to_string();
    }
    let hay_l = lower_same_len(hay);
    let needle_l = lower_same_len(needle);
    let mut out = String::with_capacity(hay.len());
    let mut pos = 0usize;
    while let Some(rel) = hay_l[pos..].find(&needle_l) {
        let abs = pos + rel;
        let right = abs + needle.len();
        // Preserve word boundaries when matching short names inside words.
        let inside = same_word(needle.chars().next(), hay[..abs].chars().next_back())
            || same_word(needle.chars().next_back(), hay[right..].chars().next());
        if !inside {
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
