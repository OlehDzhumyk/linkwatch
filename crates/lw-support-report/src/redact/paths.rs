//! File paths and secrets in free text.
//!
//! One tokenizer reads the whole text. A token is a run of non-white-space characters, and every
//! kind of white space (space, tab, new line) is kept as it was. A path or a secret can sit inside
//! a token (`?a=1&token=x`, `path=/home/alice/x`, `file:///root/x`), so each token is scanned, not only
//! its first characters.

use super::words::{ends_phrase, has_blank_line, is_dash, is_plain_text, split_wrappers};

/// Directories whose paths name a user or a machine.
const PATH_PREFIXES: [&str; 8] = ["/home/", "/Users/", "/var/", "/etc/", "/tmp/", "/root/", "/srv/", "~/"];

/// Characters after which a path may start inside a token (`path=/home/u`, `(/tmp/x)`).
const PATH_LEADERS: &str = "=:,;\"'(<[{|";

/// A path ends at one of these.
const PATH_STOPS: &str = "\"'<>,;)";

/// The one scheme word that is also a key, so it announces a credential anywhere.
const BEARER: &str = "bearer";

/// The scheme words that a credential follows.
const CREDENTIAL_SCHEMES: [&str; 3] = ["basic", "digest", BEARER];

/// Keys whose value is a secret. The value is masked even when it is empty in this token
/// (`password: hunter2`: the secret is the next token).
const STRONG_KEYS: [&str; 9] = ["token", "password", "passwd", "passphrase", "pwd", "secret", "psk", "apikey", BEARER];

/// Keys whose value is masked only when it follows in the same token (`key=x`, `"auth":"x"`).
/// The words are common in plain text, so an empty value does not mask the next token.
const WEAK_KEYS: [&str; 5] = ["key", "pass", "auth", "sig", "signature"];

/// The key of an HTTP credential header, also as the end of a compound (`Proxy-Authorization`).
/// All of its value is a secret, with any scheme or none: a list of schemes always misses one.
const HEADER_KEY: &str = "authorization";

/// What replaces a secret value.
const SECRET_MASK: &str = "[redacted-token]";

/// Characters that end an unquoted secret value.
const VALUE_STOPS: &str = "&;,\"')>]}";

/// Replaces paths and secret values with `[path]` and `[redacted-token]`.
pub(super) fn strip_paths_and_secrets(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut state = State::default();
    for (is_space, piece) in runs(raw) {
        if is_space {
            state.space(piece, &mut out);
        } else {
            state.token(piece, &mut out);
        }
    }
    out
}

/// What an earlier token tells about the next ones.
#[derive(Default)]
struct State {
    /// A quoted secret value that is still open: the quote character to wait for.
    open_quote: Option<char>,
    /// What the next token can be.
    expect: Expect,
    /// A secret runs to the end of this line: drop all text up to there.
    dropping_line: bool,
    /// A line break came after the last token.
    new_line: bool,
    /// The last token was `bearer` as a key with no separator, so one can still follow.
    bare_scheme: bool,
}

/// What the next token can be: how far a key, its separator and its value are read.
#[derive(Clone, Copy, Default, PartialEq)]
enum Expect {
    #[default]
    Nothing,
    /// After a key without its separator (`password`, `"api_key"`): `=` or `:` follows, alone or
    /// glued to the value (`=hunter2`).
    Separator(Strength),
    /// After a key and its separator (`password:`): the value follows.
    Value(Strength),
    /// After `Basic` or `Bearer`: the credential follows, here or on a later line. `=` or `:`
    /// can come first (`bearer = x`).
    Credential,
    /// As `Credential`, but a blank line or punctuation came between (`bearer. Then`): text most
    /// likely goes on, so a token that is surely text ([`is_plain_text`]) ends the wait (task 0599).
    MaybeCredential,
    /// After `Digest`: the rest of the line is one secret.
    LineSecret,
}

impl State {
    /// Copies a white-space run, unless it lies inside a secret. A line break ends the rest of
    /// a `Digest` line.
    fn space(&mut self, piece: &str, out: &mut String) {
        if piece.contains(['\n', '\r']) {
            self.dropping_line = false;
            self.new_line = true;
            match self.expect {
                Expect::LineSecret => self.expect = Expect::Nothing,
                Expect::Credential if has_blank_line(piece) => self.expect = Expect::MaybeCredential,
                _ => {}
            }
        }
        // White space inside a quoted secret belongs to the secret.
        if !self.dropping_line && self.open_quote.is_none() {
            out.push_str(piece);
        }
    }

    fn token(&mut self, tok: &str, out: &mut String) {
        let new_line = std::mem::take(&mut self.new_line);
        let bare_scheme = std::mem::take(&mut self.bare_scheme);
        if self.dropping_line {
            return;
        }
        if let Some(q) = self.open_quote {
            // The rest of a quoted secret: drop it up to the closing quote.
            if let Some(p) = tok.find(q) {
                out.push_str(&tok[p..]);
                self.open_quote = None;
            }
            return;
        }
        let mut before = std::mem::take(&mut self.expect);
        let credential = matches!(before, Expect::Credential | Expect::MaybeCredential);
        // `bearer ="x"`: a separator glued to its value reads as after any other key. After
        // `Authorization: Basic` it does so only for a quote that stays open, to mask up to its end.
        if credential && (opens_quoted_value(tok) || (bare_scheme && has_glued_value(tok))) {
            before = Expect::Separator(Strength::Strong);
        }
        match before {
            Expect::LineSecret => return self.drop_line(out),
            Expect::Separator(key) if is_separator_token(tok, key) => {
                out.push_str(tok);
                self.expect = Expect::Value(key);
                return;
            }
            // `bearer` is also a key: its separator is not the credential.
            Expect::Credential | Expect::MaybeCredential if is_separator_token(tok, Strength::Strong) => {
                out.push_str(tok);
                self.expect = Expect::Credential;
                return;
            }
            _ => {}
        }
        let (lead, core, trail) = split_wrappers(tok);
        // `Bearer` is a scheme word anywhere, the others only as an `Authorization` value.
        let header = before == Expect::Value(Strength::Header);
        if core.eq_ignore_ascii_case(BEARER) || (header && is_credential_scheme(core)) {
            out.push_str(tok);
            self.expect = if !header && ends_phrase(trail) { Expect::MaybeCredential } else { after_scheme(core) };
            self.bare_scheme = !header && trail.chars().all(|c| matches!(c, '"' | '\''));
        } else if before == Expect::MaybeCredential && is_credential_scheme(core) && !opens_quote(lead, trail) {
            // `Bearer, Basic x`: the wait goes on, but `Basic setup done` can still be text.
            out.push_str(tok);
            self.expect = if after_scheme(core) == Expect::LineSecret { Expect::LineSecret } else { Expect::MaybeCredential };
        } else if credential && is_dash(core) {
            out.push_str(tok);
            self.expect = Expect::MaybeCredential;
        } else if !core.is_empty() && holds_secret(before, new_line, tok) {
            self.mask_token(before, (lead, core, trail), out);
        } else {
            self.scan(tok, before, out);
            // Punctuation alone (`(`) does not end the wait for a value.
            let waits = core.is_empty() && (credential || matches!(before, Expect::Value(_)));
            if self.expect == Expect::Nothing {
                self.expect = match before {
                    Expect::Credential if waits && ends_phrase(trail) => Expect::MaybeCredential,
                    // A lone quote opens a value.
                    Expect::MaybeCredential if waits && matches!(tok, "\"" | "'") => Expect::Credential,
                    _ if waits => before,
                    _ => expect_after(core, trail),
                };
            }
        }
    }

    /// Masks a token that a key or a scheme word announced. An `Authorization` value without a
    /// quote has no known end but the line's.
    fn mask_token(&mut self, before: Expect, (lead, core, trail): (&str, &str, &str), out: &mut String) {
        if before == Expect::Value(Strength::Header) && !lead.contains(['"', '\'']) {
            return self.drop_line(out);
        }
        // A quoted secret with white space inside: the following tokens belong to it.
        self.open_quote = lead.chars().next_back().filter(|q| matches!(q, '"' | '\'') && !trail.contains(*q));
        out.push_str(lead);
        out.push_str(SECRET_MASK);
        out.push_str(trail);
        // `token: Basic x`: the scheme word is masked as a value, and its credential too.
        if lead.is_empty() && trail.is_empty() && is_credential_scheme(core) {
            self.expect = after_scheme(core);
        } else if matches!(before, Expect::Credential | Expect::MaybeCredential) && self.open_quote.is_none() {
            // The masked word can be a key all the same (`my_token`, then `= x` on its line), but not
            // the first word of a quoted secret (`"token foo" = bar`).
            self.expect = expect_after(core, trail);
        }
    }

    /// Writes one mask for all that is left of the line.
    fn drop_line(&mut self, out: &mut String) {
        out.push_str(SECRET_MASK);
        self.dropping_line = true;
    }

    /// Copies `tok` and masks the paths and secret values in it. After a key that ended the token
    /// before, a value glued to its separator (`=hunter2`) is a secret.
    fn scan(&mut self, tok: &str, before: Expect, out: &mut String) {
        let mut i = 0;
        while i < tok.len() {
            let rest = &tok[i..];
            let prev = tok[..i].chars().next_back();
            if i == 0
                && let Expect::Separator(key) = before
                && let Some(hit) = glued_value(rest, key)
            {
                i += self.mask(rest, hit, out);
                continue;
            }
            if prev.is_none_or(|p| PATH_LEADERS.contains(p)) && starts_path(rest) {
                out.push_str("[path]");
                i += path_len(rest);
                continue;
            }
            if rest.starts_with("://")
                && prev.is_some_and(|p| p.is_ascii_alphanumeric())
                && let Some(len) = userinfo_len(&rest[3..])
            {
                out.push_str("://");
                out.push_str(SECRET_MASK);
                i += 3 + len;
                continue;
            }
            if prev.is_none_or(|p| !is_key_char(p))
                && let Some(hit) = secret_at(rest)
            {
                i += self.mask(rest, hit, out);
                continue;
            }
            let ch = rest.chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }

    /// Writes the kept part of `rest` and the mask for `hit`. Returns the bytes of `rest` it covers.
    fn mask(&mut self, rest: &str, hit: SecretHit, out: &mut String) -> usize {
        out.push_str(&rest[..hit.keep]);
        let header = hit.key == Strength::Header;
        if hit.wait_next {
            self.expect = Expect::Value(hit.key);
            // `Authorization:` keeps its scheme word, so no mask comes before it.
            if !header {
                out.push_str(SECRET_MASK);
            }
            return hit.consumed;
        }
        // A header value without a quote runs to the end of the line, except in a query (`&`).
        let unquoted = hit.close_quote.is_none() && hit.open_quote.is_none();
        if header && unquoted && !rest[hit.consumed..].starts_with('&') {
            let value = &rest[hit.keep..];
            if is_credential_scheme(value) {
                out.push_str(value);
                self.expect = after_scheme(value);
            } else {
                self.drop_line(out);
            }
            return rest.len();
        }
        out.push_str(SECRET_MASK);
        if let Some(q) = hit.close_quote {
            out.push(q);
        }
        self.open_quote = hit.open_quote;
        // `token=Basic x`: as above, the credential is the next token.
        if unquoted && is_credential_scheme(&rest[hit.keep..]) {
            self.expect = after_scheme(&rest[hit.keep..]);
        }
        hit.consumed
    }
}

/// The length of the user information in `user:pass@host/...` (the text after `scheme://`), or
/// `None` when the address has none. The whole `user:pass` is a secret, as a user name can be.
fn userinfo_len(after: &str) -> Option<usize> {
    let authority_end = after.find(|c: char| "/?#\"'<>".contains(c)).unwrap_or(after.len());
    after[..authority_end].rfind('@').filter(|at| *at > 0)
}

/// Splits white-space runs from the rest.
fn runs(s: &str) -> impl Iterator<Item = (bool, &str)> {
    let mut rest = s;
    std::iter::from_fn(move || {
        let space = rest.chars().next()?.is_whitespace();
        let end = rest.find(|c: char| c.is_whitespace() != space).unwrap_or(rest.len());
        let (head, tail) = rest.split_at(end);
        rest = tail;
        Some((space, head))
    })
}

fn starts_path(s: &str) -> bool {
    if PATH_PREFIXES.iter().any(|p| s.starts_with(p)) || s.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("file:")) {
        return true;
    }
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// The length of the path at the start of `s`, without a closing full stop or similar.
fn path_len(s: &str) -> usize {
    let end = s.find(|c: char| PATH_STOPS.contains(c)).unwrap_or(s.len());
    s[..end].trim_end_matches(['.', ':', '!', '?']).len().max(1)
}

fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')
}

/// How sure a key word is a secret key.
#[derive(Clone, Copy, PartialEq)]
enum Strength {
    /// An `Authorization` key: a secret in any form, up to the end of the line.
    Header,
    /// The key is a secret key in any form (`password`, `token`).
    Strong,
    /// A common word (`key`, `auth`): a secret only when `=` or a quote shows it is a key.
    Weak,
}

/// Whether `word` is one of the [`CREDENTIAL_SCHEMES`], in any case.
fn is_credential_scheme(word: &str) -> bool {
    CREDENTIAL_SCHEMES.iter().any(|scheme| word.eq_ignore_ascii_case(scheme))
}

/// What follows a scheme word: for `Digest` the rest of the line, else one credential.
fn after_scheme(scheme: &str) -> Expect {
    if scheme.eq_ignore_ascii_case("digest") { Expect::LineSecret } else { Expect::Credential }
}

/// Whether `tok` is the secret that `before` announced. A header value or a credential does not
/// continue on the next line when that line starts a new header (`Host:`). A credential also
/// leaves a next-line word that holds a key and its separator to that key (`password=x`).
fn holds_secret(before: Expect, new_line: bool, tok: &str) -> bool {
    match before {
        Expect::Value(Strength::Header) => !(new_line && tok.ends_with(':')),
        Expect::Value(_) => true,
        Expect::Credential => !(new_line && starts_own_value(tok)),
        Expect::MaybeCredential if new_line => !starts_own_value(tok) && !is_plain_text(tok),
        Expect::MaybeCredential => !is_key_with_value(tok) && !is_plain_text(tok),
        _ => false,
    }
}

/// Whether `tok` is a header name (`Host:`) or holds a secret key with its separator. Such a word
/// on its own line must be read as itself, or its value stays in the text. A key word with no
/// separator (`prod-key`) is not such a word: it can be the credential.
fn starts_own_value(tok: &str) -> bool {
    tok.ends_with(':') || tok.char_indices().any(|(i, _)| !tok[..i].ends_with(is_key_char) && secret_at(&tok[i..]).is_some())
}

/// Whether `tok` is a secret key with its value and no more (`password=x`), or a key whose value is
/// the next token (`password=`). In `a=1,token=x` or `token=x,rest` more than the value can be secret.
fn is_key_with_value(tok: &str) -> bool {
    let (lead, core, _) = split_wrappers(tok);
    secret_at(&tok[lead.len()..]).is_some_and(|hit| hit.wait_next || hit.consumed >= core.len())
}

/// Whether the punctuation around a word opens a quote that it does not close.
fn opens_quote(lead: &str, trail: &str) -> bool {
    lead.chars().next_back().is_some_and(|q| matches!(q, '"' | '\'') && !trail.contains(q))
}

/// What a token with no value in it tells about the next one: it is a bare key, or an
/// `Authorization` key with punctuation before its separator (`[Authorization]:`).
fn expect_after(core: &str, trail: &str) -> Expect {
    if let Some(key) = bare_key_strength(core, trail) {
        Expect::Separator(key)
    } else if trail.contains(':') && core.chars().all(is_key_char) && key_strength(core, false) == Some(Strength::Header) {
        Expect::Value(Strength::Header)
    } else {
        Expect::Nothing
    }
}

/// Splits a key at `_`, `-` and `.`: the last part, and whether a non-empty part comes before it.
fn key_parts(key: &str) -> (&str, bool) {
    let mut parts = key.rsplit(['_', '-', '.']);
    let last = parts.next().unwrap_or("");
    (last, parts.next().is_some_and(|p| !p.is_empty()))
}

/// The strength of a key word (case does not matter), or `None` when it is no secret key.
/// A weak word is strong when it ends a compound key (`api_key`, `x-api-key`) or is quoted as a
/// key (`"auth":`): then it is a name in structured data, not a word in a sentence.
fn key_strength(key: &str, quoted: bool) -> Option<Strength> {
    let (last, compound) = key_parts(key);
    let last = last.to_ascii_lowercase();
    let last = last.as_str();
    if last == HEADER_KEY {
        Some(Strength::Header)
    } else if STRONG_KEYS.contains(&last) {
        Some(Strength::Strong)
    } else if WEAK_KEYS.contains(&last) {
        Some(if compound || quoted { Strength::Strong } else { Strength::Weak })
    } else {
        None
    }
}

/// A key token with no separator (`password`, `"password"`): what it is when `=` or `:` follows.
fn bare_key_strength(core: &str, trail: &str) -> Option<Strength> {
    let quotes_only = trail.chars().all(|c| matches!(c, '"' | '\''));
    (quotes_only && !core.is_empty() && core.chars().all(is_key_char)).then(|| key_strength(core, !trail.is_empty())).flatten()
}

/// A token that is only the separator after a key: `=`, or `:` after a key that is not weak.
fn is_separator_token(tok: &str, key: Strength) -> bool {
    tok == "=" || (tok == ":" && key != Strength::Weak)
}

/// A value glued to its separator in a token that follows a bare key (`password =hunter2`,
/// `psk :hunter2`, `"password" :"hunter2"`). A weak word (`key`) does not give it: the text
/// `key =5` stays a plain sentence.
fn glued_value(tok: &str, key: Strength) -> Option<SecretHit> {
    (key != Strength::Weak && tok.starts_with(['=', ':'])).then(|| value_hit(tok, 1, key)).flatten()
}

/// A token with a separator and a value (`="x"`). With no value before a stop character
/// (`=&x`) it is not one: the whole token stays a credential, so nothing of it is shown.
fn has_glued_value(tok: &str) -> bool {
    !is_separator_token(tok, Strength::Strong) && glued_value(tok, Strength::Strong).is_some()
}

/// A separator with a quoted value that goes on in the next token (`="two`).
fn opens_quoted_value(tok: &str) -> bool {
    glued_value(tok, Strength::Strong).is_some_and(|hit| hit.open_quote.is_some())
}

/// A secret value found at the start of a string.
struct SecretHit {
    /// The key that the value belongs to.
    key: Strength,
    /// Bytes copied as they are: the key, its separator and an opening quote.
    keep: usize,
    /// Bytes that the hit covers, `keep` included.
    consumed: usize,
    /// The closing quote to write after the mask.
    close_quote: Option<char>,
    /// The value is quoted and the token ends before the closing quote.
    open_quote: Option<char>,
    /// The value is empty here: the next token holds it.
    wait_next: bool,
}

/// `password=hunter2`, `?token=x`, `"secret":"x"`, `key="a b"`.
fn secret_at(s: &str) -> Option<SecretHit> {
    let key_len = s.find(|c: char| !is_key_char(c)).unwrap_or(s.len());
    let mut j = key_len;
    if s[j..].starts_with(['"', '\'']) {
        j += 1; // the closing quote of a JSON key
    }
    let key = key_strength(&s[..key_len], j > key_len)?;
    if !s[j..].starts_with(['=', ':']) {
        return None;
    }
    value_hit(s, j + 1, key)
}

/// The value that starts at byte `j` of `s`, right after the separator of a secret key.
fn value_hit(s: &str, j: usize, key: Strength) -> Option<SecretHit> {
    let val = &s[j..];
    let hit = |keep: usize, consumed: usize| SecretHit { key, keep, consumed, close_quote: None, open_quote: None, wait_next: false };
    if val.is_empty() {
        // `password:` at the end of a token: the value is the next token.
        return (key != Strength::Weak).then(|| SecretHit { wait_next: true, ..hit(j, j) });
    }
    let Some(q) = val.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
        let end = val.find(|c: char| VALUE_STOPS.contains(c)).unwrap_or(val.len());
        return (end > 0).then(|| hit(j, j + end));
    };
    Some(match val[1..].find(q) {
        Some(p) => SecretHit { close_quote: Some(q), ..hit(j + 1, j + p + 2) },
        None => SecretHit { open_quote: Some(q), ..hit(j + 1, s.len()) },
    })
}
