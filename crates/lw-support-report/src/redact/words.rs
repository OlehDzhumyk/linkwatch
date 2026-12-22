//! The form of a word and of the space before it, as the redactor reads them.

/// A word of at least this many characters is a credential, not text. Reason: longer than the
/// common words of English and Ukrainian logs, shorter than the usual keys (32 and more).
const LONG_WORD_CHARS: usize = 20;

/// Signs that keys and passwords have between letters and a plain word does not.
const KEY_SIGNS: [char; 9] = ['_', '+', '=', '@', '$', '^', '&', '~', '|'];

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

/// Whether a word where text most likely goes on is a credential all the same: a value in a quote
/// or after a separator, a long word, a number, or a mix that a plain word and a date do not have
/// (`hunter2`, `dXNlcjpw`, `pass_word`).
pub(super) fn looks_like_credential(tok: &str) -> bool {
    let (lead, core, _) = split_wrappers(tok);
    let mixed_case = core.chars().zip(core.chars().skip(1)).any(|(a, b)| a.is_lowercase() && b.is_uppercase());
    let letter = core.contains(char::is_alphabetic);
    let digit = core.contains(|c: char| c.is_ascii_digit());
    lead.contains(['"', '\''])
        || core.starts_with(['=', ':'])
        || core.chars().count() >= LONG_WORD_CHARS
        || mixed_case
        || (letter && (digit || core.contains(KEY_SIGNS)))
        || (digit && core.chars().all(|c| c.is_ascii_digit()))
}
