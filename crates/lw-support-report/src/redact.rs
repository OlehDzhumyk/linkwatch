//! Redaction of free text in the support pack: paths, tokens and the device half of MACs;
//! IPv4 and IPv6 addresses, SSIDs, the host name and the point names in strict mode. Addresses,
//! MACs and SSIDs go through the one masker of free text, `lw_model::mask_text` (task 0492).

mod names;
mod paths;
#[cfg(test)]
mod tests;

use super::RedactionLevel;
use crate::model::{Audience, alias_mac_names, mask_text};
use crate::session::SessionResult;

/// The place of a foreign text in a line of linkwatch until the line is masked, a
/// character of no text.
const QUOTE: char = '\u{E000}';

#[derive(Clone)]
pub(super) struct Redactor {
    level: RedactionLevel,
    /// Strict: the names of the computer, the Wi-Fi networks and the points.
    names: Vec<names::Name>,
}

impl Redactor {
    pub(super) fn new(level: RedactionLevel, sessions: &[SessionResult]) -> Self {
        let mut names = Vec::new();
        for s in sessions.iter().filter(|_| level == RedactionLevel::Strict) {
            names::add(&mut names, &s.label, names::POINT);
            let Some(m) = &s.meta else { continue };
            for ssid in m.targets.iter().filter_map(|t| t.ssid.as_deref()) {
                names::add(&mut names, ssid, names::SSID);
            }
            for place in [&m.point, &m.label].into_iter().flatten() {
                names::add(&mut names, place, names::POINT);
            }
            names::add(&mut names, &m.host, names::HOST);
        }
        Self { level, names }
    }

    /// `raw` as it may leave the host at this level. A name made from a MAC becomes its alias at
    /// every level, `none` too (ADR 0018 D5 rule 2, task 0490). For a text that linkwatch made: it
    /// names no computer and no point, except by the name of [`Self::name_sessions`], and a Wi-Fi
    /// network only after the word "SSID". A point named "router" does not change what it says.
    pub(super) fn text(&self, raw: &str) -> String {
        self.hide(raw, &[])
    }

    /// The same for a text of a person or of another device (a note, a router log line): strict also
    /// hides the names of the computer, the Wi-Fi networks and the points of the sessions.
    pub(super) fn free_text(&self, raw: &str) -> String {
        match self.level {
            RedactionLevel::Strict => self.hide(&names::cut_session_ids(raw), &self.names),
            RedactionLevel::Standard | RedactionLevel::None => self.hide(raw, &[]),
        }
    }

    /// A line of linkwatch that ends with, or holds, the words `foreign` of another device: only
    /// these go through the names, so the time and the label of the line stay.
    pub(super) fn quoting(&self, line: &str, foreign: &str) -> String {
        if foreign.is_empty() {
            return self.text(line);
        }
        match line.rsplit_once(foreign) {
            Some((head, tail)) => self.text(&format!("{head}{QUOTE}{tail}")).replacen(QUOTE, &self.free_text(foreign), 1),
            None => self.free_text(line),
        }
    }

    fn hide(&self, raw: &str, names: &[names::Name]) -> String {
        let out = paths::strip_paths_and_secrets(&alias_mac_names(raw));
        match self.level {
            RedactionLevel::None => out,
            RedactionLevel::Standard => mask_text(&out, Audience::PackStandard).into_owned(),
            RedactionLevel::Strict => names::mask_with_names(&out, names, Audience::PackStrict),
        }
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
