//! Network names (SSIDs) in free text.
//!
//! A name has no fixed end when it is not quoted, so the mask errs on the side of privacy: an
//! unquoted name runs to the end of the line, or to a comma, a semicolon or a bracket. After `=`
//! it also stops before the next ` key=`.

const MASK: &str = "[hidden-ssid]";

/// Masks the value after the word `SSID` in any letter case: `SSID "Home"`, `SSID: Home Net`,
/// `ssid=Home`, `"ssid":"Home"`. The word and its quotes stay, the name goes.
pub(super) fn mask_ssid_mentions(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase(); // ASCII only: the byte offsets stay the same
    let mut out = String::with_capacity(raw.len());
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find("ssid") {
        let word_end = pos + rel + 4;
        let is_word =
            !raw[..word_end - 4].ends_with(|c: char| c.is_alphanumeric()) && !raw[word_end..].starts_with(|c: char| c.is_alphanumeric());
        match is_word.then(|| value_span(raw, word_end)).flatten() {
            Some((start, end)) => {
                out.push_str(&raw[pos..start]);
                out.push_str(MASK);
                pos = end;
            }
            None => {
                out.push_str(&raw[pos..word_end]);
                pos = word_end;
            }
        }
    }
    out.push_str(&raw[pos..]);
    out
}

/// The byte range of the name after the word that ends at `p`, without its quotes.
fn value_span(raw: &str, p: usize) -> Option<(usize, usize)> {
    let mut j = p;
    if raw[j..].starts_with(['"', '\'']) {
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
    let line_end = raw[j..].find(['\n', '\r']).map_or(raw.len(), |k| j + k);
    let line = &raw[j..line_end];
    if let Some(q) = line.chars().next().filter(|c| matches!(c, '"' | '\'')) {
        let inner_end = line[1..].find(q).map_or(line.len(), |k| k + 1);
        return Some((j + 1, j + inner_end)).filter(|(s, e)| e > s);
    }
    let mut end = line.find([',', ';', ')', ']', '}', '(', '"']).unwrap_or(line.len());
    if sep == Some(b'=') {
        // `ssid=My Home WiFi signal=-50`: a name with spaces runs up to the next `key=`.
        end = next_assignment(&line[..end]).unwrap_or(end);
    }
    let trimmed = line[..end].trim_end().len();
    (trimmed > 0).then_some((j, j + trimmed))
}

/// Where the next ` key=` starts in `s`: the white space before a key word and an equals sign.
fn next_assignment(s: &str) -> Option<usize> {
    s.char_indices().filter(|(_, c)| matches!(c, ' ' | '\t')).map(|(i, _)| i).find(|&i| {
        let rest = s[i..].trim_start_matches([' ', '\t']);
        let key_len = rest.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))).unwrap_or(rest.len());
        key_len > 0 && rest[key_len..].starts_with('=')
    })
}
