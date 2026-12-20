//! Network names (SSIDs) in free text (task 0492): the value after the word `SSID` in any letter
//! case: `SSID "Home"`, `SSID: Home Net`, `ssid=Home`, `"ssid":"Home"`, `the SSID is Home`.
//!
//! A quoted name ends at the first quote that no `\` escapes (`{ssid:?}` writes `\"` and `\\`,
//! review 0491 r1 f1); a quote that never ends hides the rest of the text. An unquoted name has no
//! fixed end, so the mask errs on the side of privacy: it runs to the end of the line, or to a
//! comma, a semicolon or a bracket. After `=` it also stops before the next ` key=`. A name in
//! `\"` (JSON in JSON) or after `(` is found too (task 0540 f9).

/// The quotes around a name: JSON in JSON (`\"`, task 0540 f9), JSON and Rust `Debug`, a single
/// quote, HTML. The escaped quote comes first: it starts with a byte that no other one has.
const QUOTES: [&str; 4] = ["\\\"", "\"", "'", "&quot;"];
/// The bracket that may open an unquoted name (`SSID: (Home)`); the name ends at the closing one.
/// Not `[`: a name that a mask already replaced (`[hidden]`) must stay as it is.
const OPENER: char = '(';

/// An SSID that was found after the word at `i`.
pub(crate) struct Ssid {
    /// The byte range of the name, without its quotes. It may be empty (`ssid ""`).
    pub(crate) value: (usize, usize),
    /// Where the mention ends: after the closing quote, else at the end of the name.
    pub(crate) end: usize,
    /// The quote around the name, if any.
    pub(crate) quote: Option<&'static str>,
}

/// The SSID named by the word `ssid` at `i`. The word stands alone; `BSSID "x"` (the form of the
/// guest view, task 0491) counts as well when a quote follows a space.
pub(crate) fn ssid_at(text: &str, i: usize) -> Option<Ssid> {
    if !text.as_bytes()[i].eq_ignore_ascii_case(&b's') || !text.get(i..i + 4).is_some_and(|w| w.eq_ignore_ascii_case("ssid")) {
        return None;
    }
    let after = &text[i + 4..];
    let alnum = |c: char| c.is_alphanumeric();
    let quoted_next = [" \"", " \\\"", " &quot;"].iter().any(|q| after.starts_with(q));
    if after.starts_with(alnum) || (text[..i].ends_with(alnum) && !quoted_next) {
        return None;
    }
    value_at(text, i + 4)
}

/// The name after the word that ends at `p`.
fn value_at(raw: &str, p: usize) -> Option<Ssid> {
    let mut j = p;
    if raw[j..].starts_with("\\\"") {
        j += 2; // the closing quote of a key of JSON in JSON
    } else if raw[j..].starts_with(['"', '\'']) {
        j += 1; // the closing quote of a JSON key
    }
    let key_quoted = j > p;
    let spaced = raw[j..].starts_with([' ', '\t']);
    j += raw[j..].len() - raw[j..].trim_start_matches([' ', '\t']).len();
    let sep = raw[j..].starts_with([':', '=']).then(|| raw.as_bytes()[j]);
    if sep.is_none() && (key_quoted || !spaced) {
        return None;
    }
    if sep.is_some() {
        j += 1;
        j += raw[j..].len() - raw[j..].trim_start_matches([' ', '\t']).len();
    } else if raw[j..].get(..3).is_some_and(|w| w.eq_ignore_ascii_case("is ")) {
        j += 3;
    }
    if let Some(q) = QUOTES.into_iter().find(|q| raw[j..].starts_with(q)) {
        let body = j + q.len();
        let (value_end, end) = match closing_quote(&raw[body..], q) {
            Some(k) => (body + k, body + k + q.len()),
            None => (raw.len(), raw.len()),
        };
        return Some(Ssid { value: (body, value_end), end, quote: Some(q) });
    }
    if raw[j..].starts_with(OPENER) {
        j += 1; // the name is inside the brackets
    }
    let line_end = raw[j..].find(['\n', '\r']).map_or(raw.len(), |k| j + k);
    let line = &raw[j..line_end];
    let mut end = line.find([',', ';', ')', ']', '}', '(', '"']).unwrap_or(line.len());
    if sep == Some(b'=') {
        // `ssid=My Home WiFi signal=-50`: a name with spaces runs up to the next `key=`.
        end = next_assignment(&line[..end]).unwrap_or(end);
    }
    let trimmed = line[..end].trim_end().len();
    (trimmed > 0).then_some(Ssid { value: (j, j + trimmed), end: j + trimmed, quote: None })
}

/// The offset of the quote `q` that ends a quoted name. A quote after an odd number of backslashes
/// is part of the name; after an even number the backslashes are escaped and the quote ends it.
/// The escaped quote `\"` (JSON in JSON) is a `"` after a run of `\`: a run of 1 or 5 (length
/// mod 4 is 1) ends the name, a run of 3 is a literal quote (review 0540 f1). Any other run is
/// not the escaped form, so the name runs on: the mask errs on the side of privacy.
fn closing_quote(s: &str, q: &str) -> Option<usize> {
    let escaped = q == QUOTES[0];
    let target = if escaped { "\"" } else { q };
    let mut from = 0;
    while let Some(k) = s[from..].find(target) {
        let at = from + k;
        let run = s.as_bytes()[..at].iter().rev().take_while(|&&b| b == b'\\').count();
        if escaped && run % 4 == 1 {
            return Some(at - 1);
        }
        if !escaped && run % 2 == 0 {
            return Some(at);
        }
        from = at + target.len();
    }
    None
}

/// Where the next ` key=` starts in `s`: the white space before a key word and an equals sign.
fn next_assignment(s: &str) -> Option<usize> {
    s.char_indices().filter(|(_, c)| matches!(c, ' ' | '\t')).map(|(i, _)| i).find(|&i| {
        let rest = s[i..].trim_start_matches([' ', '\t']);
        let key_len = rest.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))).unwrap_or(rest.len());
        key_len > 0 && rest[key_len..].starts_with('=')
    })
}
