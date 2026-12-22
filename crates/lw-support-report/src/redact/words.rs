//! The form of a word and of the space before it, as the redactor reads them.

use chrono::{DateTime, NaiveDate, NaiveTime};

/// A word of at least this many characters is a credential, not text. Reason: longer than the
/// common words of English and Ukrainian logs, shorter than the usual keys (32 and more).
const LONG_WORD_CHARS: usize = 20;

/// A token without the punctuation around it: `("abc",` gives `("`, `abc`, `",`.
pub(super) fn split_wrappers(tok: &str) -> (&str, &str, &str) {
    let lead_end = tok.find(|c: char| !"(\"'<[{".contains(c)).unwrap_or(tok.len());
    let core_end = tok[lead_end..].trim_end_matches(|c: char| ",;:)\"'>]}.!?".contains(c)).len() + lead_end;
    (&tok[..lead_end], &tok[lead_end..core_end], &tok[core_end..])
}

/// Whether a white-space run holds an empty line.
pub(super) fn has_blank_line(space: &str) -> bool {
    space.matches('\n').count().max(space.matches('\r').count()) >= 2
}

/// Whether the punctuation after a word ends its phrase (`bearer.`, `bearer)`). A quote does not,
/// and `:` is a separator.
pub(super) fn ends_phrase(trail: &str) -> bool {
    !trail.contains(':') && trail.contains(|c: char| !matches!(c, '"' | '\''))
}

/// A dash between words is punctuation, not a credential.
pub(super) fn is_dash(core: &str) -> bool {
    matches!(core, "-" | "–" | "—")
}

/// Whether a token is surely text where text most likely goes on (`bearer. Then`): a plain word, a
/// date or a time, without a quote before it. Every other token there is masked.
///
/// Remaining risk (accepted in task 0599): a secret that is one plain word of letters
/// (`bearer. secretword`) is shown, because no form tells it from the next word of the text.
pub(super) fn is_plain_text(tok: &str) -> bool {
    let (lead, core, _) = split_wrappers(tok);
    !lead.contains(['"', '\'']) && (is_plain_word(core) || is_date_or_time(core))
}

/// Letters only, at most the first one a capital; one `-` or apostrophe can join two parts
/// (`next`, `Next`, `re-sent`, `don't`).
fn is_plain_word(core: &str) -> bool {
    let is_part = |part: &str| !part.is_empty() && part.chars().all(char::is_alphabetic);
    core.chars().count() < LONG_WORD_CHARS && core.split(['-', '\'', '’']).all(is_part) && !core.chars().skip(1).any(char::is_uppercase)
}

/// `2026-03-02`, `09:15`, `09:15:30`, `2026-03-02T09:15:30Z`; real dates of this century only, so a
/// number with separators (`1234-5678`) is none.
fn is_date_or_time(core: &str) -> bool {
    let shape: String = core.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
    match shape.as_str() {
        "0000-00-00" => core.starts_with("20") && NaiveDate::parse_from_str(core, "%Y-%m-%d").is_ok(),
        "00:00" => NaiveTime::parse_from_str(core, "%H:%M").is_ok(),
        "00:00:00" => NaiveTime::parse_from_str(core, "%H:%M:%S").is_ok(),
        "0000-00-00T00:00:00Z" | "0000-00-00T00:00:00+00:00" => core.starts_with("20") && DateTime::parse_from_rfc3339(core).is_ok(),
        _ => false,
    }
}
