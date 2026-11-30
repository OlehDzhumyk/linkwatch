//! File paths and secrets in free text.
//!
//! One tokenizer reads the whole text. A token is a run of non-white-space characters, and every
//! kind of white space (space, tab, new line) is kept as it was. A path or a secret can sit inside
//! a token (`?a=1&token=x`, `path=/home/alice/x`, `file:///root/x`), so each token is scanned, not only
//! its first characters.

/// Directories whose paths name a user or a machine.
const PATH_PREFIXES: [&str; 8] = ["/home/", "/Users/", "/var/", "/etc/", "/tmp/", "/root/", "/srv/", "~/"];

/// Characters after which a path may start inside a token (`path=/home/u`, `(/tmp/x)`).
const PATH_LEADERS: &str = "=:,;\"'(<[{|";

/// A path ends at one of these.
const PATH_STOPS: &str = "\"'<>,;)";

/// Keys whose value is a secret. The value is masked even when it is empty in this token
/// (`password: hunter2`: the secret is the next token).
const STRONG_KEYS: [&str; 9] = ["token", "password", "passwd", "passphrase", "pwd", "secret", "psk", "apikey", "bearer"];

/// Keys whose value is masked only when it follows in the same token (`key=x`, `"auth":"x"`).
/// The words are common in plain text, so an empty value does not mask the next token.
const WEAK_KEYS: [&str; 6] = ["key", "pass", "auth", "authorization", "sig", "signature"];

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
    /// The next token is a secret (after `Bearer`, `Basic` or `password:`).
    secret_next: bool,
    /// The last token was an `Authorization:` key: a scheme word after it (`Basic`, `Digest`)
    /// is followed by the credentials.
    auth_key: bool,
    /// The last token was a secret key without its separator (`password`, `"api_key"`): a
    /// following token that is only `=` or `:` makes the token after it a secret, and a
    /// following token that starts with the separator (`=hunter2`) holds the secret itself.
    key_pending: Option<Strength>,
    /// After `Digest`: the rest of the header value (to the end of the line) is one secret.
    header_rest: HeaderRest,
}

/// How much of a `Digest` header value is masked.
#[derive(Clone, Copy, Default, PartialEq)]
enum HeaderRest {
    #[default]
    Off,
    /// `Digest` was the last token: the next token starts the masked value.
    Pending,
    /// The mask is written: drop all text up to the end of the line.
    Masked,
}

impl State {
    /// Copies a white-space run, unless it lies inside a secret. A line break ends a `Digest` value.
    fn space(&mut self, piece: &str, out: &mut String) {
        if self.header_rest == HeaderRest::Masked && !piece.contains(['\n', '\r']) {
            return;
        }
        if piece.contains(['\n', '\r']) {
            self.header_rest = HeaderRest::Off;
        }
        // White space inside an open quoted secret belongs to the secret.
        if self.open_quote.is_none() {
            out.push_str(piece);
        }
    }

    fn token(&mut self, tok: &str, out: &mut String) {
        match self.header_rest {
            HeaderRest::Off => {}
            HeaderRest::Pending => {
                out.push_str(SECRET_MASK);
                self.header_rest = HeaderRest::Masked;
                return;
            }
            HeaderRest::Masked => return,
        }
        if let Some(q) = self.open_quote {
            // The rest of a quoted secret: drop it up to the closing quote.
            if let Some(p) = tok.find(q) {
                out.push_str(&tok[p..]);
                self.open_quote = None;
            }
            return;
        }
        let pending = self.key_pending.take();
        let after_auth_key = std::mem::take(&mut self.auth_key);
        if let Some(strength) = pending
            && is_separator_token(tok, strength)
        {
            out.push_str(tok);
            self.secret_next = true;
            return;
        }
        let (lead, core, trail) = split_wrappers(tok);
        let scheme = if after_auth_key && is_credential_scheme(core) { Some(core) } else { glued_scheme(core) };
        if let Some(scheme) = scheme.or_else(|| core.eq_ignore_ascii_case("bearer").then_some(core)) {
            out.push_str(tok);
            if scheme.eq_ignore_ascii_case("digest") {
                self.header_rest = HeaderRest::Pending;
            } else {
                self.secret_next = true;
            }
        } else if self.secret_next && !core.is_empty() {
            self.secret_next = false;
            // A quoted secret with white space inside: the following tokens belong to it.
            self.open_quote = lead.chars().next_back().filter(|q| matches!(q, '"' | '\'') && !trail.contains(*q));
            out.push_str(lead);
            out.push_str(SECRET_MASK);
            out.push_str(trail);
        } else {
            self.scan(tok, out, pending);
            self.key_pending = bare_key_strength(core, trail);
            self.auth_key = trail.contains(':') && is_authorization_key(core);
        }
    }

    /// Copies `tok` and masks the paths and secret values in it. `pending` is the strength of a
    /// secret key that ended the token before: a value glued to its separator (`=hunter2`)
    /// is then a secret.
    fn scan(&mut self, tok: &str, out: &mut String, pending: Option<Strength>) {
        let mut i = 0;
        while i < tok.len() {
            let rest = &tok[i..];
            let prev = tok[..i].chars().next_back();
            if i == 0
                && let Some(hit) = pending.and_then(|strength| glued_value(rest, strength))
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
        out.push_str(SECRET_MASK);
        if let Some(q) = hit.close_quote {
            out.push(q);
        }
        self.open_quote = hit.open_quote;
        self.secret_next |= hit.wait_next;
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

/// A token without the punctuation around it: `("abc",` gives `("`, `abc`, `",`.
fn split_wrappers(tok: &str) -> (&str, &str, &str) {
    let lead_end = tok.find(|c: char| !"(\"'<[{".contains(c)).unwrap_or(tok.len());
    let core_end = tok[lead_end..].trim_end_matches(|c: char| ",;:)\"'>]}.!?".contains(c)).len() + lead_end;
    (&tok[..lead_end], &tok[lead_end..core_end], &tok[core_end..])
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
    /// The key is a secret key in any form (`password`, `token`).
    Strong,
    /// A common word (`key`, `auth`): a secret only when `=` or a quote shows it is a key.
    Weak,
}

/// `Basic` and `Digest`: the scheme words whose next token is a credential, like `Bearer`.
fn is_credential_scheme(core: &str) -> bool {
    core.eq_ignore_ascii_case("basic") || core.eq_ignore_ascii_case("digest")
}

/// `Authorization:Basic` or `Authorization=Digest`: key, separator and scheme word in one token.
/// Returns the scheme word.
fn glued_scheme(core: &str) -> Option<&str> {
    let (key, scheme) = core.split_once([':', '='])?;
    (is_authorization_key(key) && (is_credential_scheme(scheme) || scheme.eq_ignore_ascii_case("bearer"))).then_some(scheme)
}

/// `Authorization` or a compound of it (`Proxy-Authorization`), case does not matter.
fn is_authorization_key(core: &str) -> bool {
    key_parts(core).0.eq_ignore_ascii_case("authorization")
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
    if STRONG_KEYS.contains(&last) {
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

/// A token that is only the separator after a key: `=`, or `:` after a strong key.
fn is_separator_token(tok: &str, key: Strength) -> bool {
    tok == "=" || (tok == ":" && key == Strength::Strong)
}

/// A value glued to its separator in a token that follows a bare key (`password =hunter2`,
/// `psk :hunter2`, `"password" :"hunter2"`). Only a strong key gives it: for a weak word (`key`)
/// the text `key =5` stays a plain sentence.
fn glued_value(tok: &str, key: Strength) -> Option<SecretHit> {
    (key == Strength::Strong && tok.starts_with(['=', ':'])).then(|| value_hit(tok, 1, true)).flatten()
}

/// A secret value found at the start of a string.
struct SecretHit {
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
    let strong = key_strength(&s[..key_len], j > key_len)? == Strength::Strong;
    if !s[j..].starts_with(['=', ':']) {
        return None;
    }
    value_hit(s, j + 1, strong)
}

/// The value that starts at byte `j` of `s`, right after the separator of a secret key.
fn value_hit(s: &str, j: usize, strong: bool) -> Option<SecretHit> {
    let val = &s[j..];
    let hit = |keep: usize, consumed: usize| SecretHit { keep, consumed, close_quote: None, open_quote: None, wait_next: false };
    if val.is_empty() {
        // `password:` at the end of a token: the value is the next token.
        return strong.then(|| SecretHit { wait_next: true, ..hit(j, j) });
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
