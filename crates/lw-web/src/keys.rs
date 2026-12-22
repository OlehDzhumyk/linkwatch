//! New keys of browsers (docs/design/home-mode.md §4 "Ways to a key"): the secret, its name and
//! label, and the sign-in ways that give one. No cookie holds the owner token (task 0566).

use crate::caller::{Caller, clock};
use crate::guests::{Clock, GuestEntry, GuestError, KeyKind, hash_hex};
use crate::signin::{NoKey, see_other, signed_in};
use crate::token::Access;
use crate::{AppState, Role};
use axum::http::{HeaderMap, header};
use axum::response::Response;
use std::sync::Arc;
use tokio::sync::watch;

/// The alphabet of the owner token and of the pairing wait secret.
const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
/// 26 characters of 5 bits: 130 bits.
const SECRET_LEN: usize = 26;
/// Random characters after the browser in a name (20 bits).
const NAME_TAIL: usize = 4;
/// Tries when a random name is already used (chance 36 in 2^20 each time).
const NAME_TRIES: usize = 3;
/// `made_by` of a key that replaced an old cookie ([`crate::limits::OLD_COOKIE_KEYS_MAX`]).
pub(crate) const OLD_COOKIE: &str = "old_cookie";

/// What a new key is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NewKey {
    pub(crate) kind: KeyKind,
    pub(crate) name: String,
    pub(crate) made_by: &'static str,
    /// [`label`] of the browser.
    pub(crate) label: Option<String>,
    /// The hash of the key that approved it ([`Caller::approver`]).
    pub(crate) approver: Option<Arc<str>>,
}

fn random_text(len: usize) -> Result<String, GuestError> {
    let mut r = vec![0u8; len];
    getrandom::fill(&mut r).map_err(|_| GuestError::Write("no random bytes from the OS".into()))?;
    // 32 divides 256, so every character has the same chance.
    Ok(r.iter().map(|b| char::from(ALPHABET[usize::from(b & 31)])).collect())
}

/// A new secret of 130 random bits.
pub(crate) fn new_secret() -> Result<String, GuestError> {
    random_text(SECRET_LEN)
}

/// Adds the key and gives its secret, the value of the cookie. Only its hash goes to the file.
pub(crate) fn issue(st: &AppState, owner: &str, new: &NewKey) -> Result<String, GuestError> {
    issue_with(st, new, |entry, clock| st.guests.add(owner, entry, new.approver.as_deref(), clock))
}

/// [`issue`] with `add` as the change of the list.
fn issue_with(st: &AppState, new: &NewKey, add: impl FnOnce(GuestEntry, &Clock) -> Result<(), GuestError>) -> Result<String, GuestError> {
    let secret = new_secret()?;
    let clock = clock(st);
    let entry = GuestEntry { label: new.label.clone(), ..GuestEntry::new(&new.name, new.kind, hash_hex(&secret), &clock, new.made_by) };
    add(entry, &clock).map(|()| secret)
}

/// A new `full` key for the browser of `headers`, with a random name.
fn issue_full(st: &AppState, owner: &str, headers: &HeaderMap, made_by: &'static str) -> Result<String, GuestError> {
    issue_named(headers, KeyKind::Full, made_by, |new| issue(st, owner, new))
}

/// A new `host` key for the browser of `headers`, from the link of `web open`. `own`: the hash of the
/// `host` key that this browser has now; the new one replaces it.
pub(crate) fn issue_host(st: &AppState, owner: &str, headers: &HeaderMap, own: Option<&str>) -> Result<String, GuestError> {
    issue_named(headers, KeyKind::Host, "open", |new| issue_with(st, new, |entry, clock| st.guests.add_host(owner, entry, own, clock)))
}

/// Calls `issue` with a random name until the name is free.
fn issue_named(
    headers: &HeaderMap,
    kind: KeyKind,
    made_by: &'static str,
    issue: impl Fn(&NewKey) -> Result<String, GuestError>,
) -> Result<String, GuestError> {
    let label = label(user_agent(headers));
    let mut last = GuestError::Unavailable;
    for _ in 0..NAME_TRIES {
        let name = name(label.as_deref(), &random_text(NAME_TAIL)?);
        match issue(&NewKey { kind, name, made_by, label: label.clone(), approver: None }) {
            Err(e @ GuestError::Refused(_)) => last = e,
            other => return other,
        }
    }
    Err(last)
}

fn user_agent(headers: &HeaderMap) -> &str {
    headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("")
}

/// The first word of `table` whose mark is in `ua`.
fn known(ua: &str, table: &[(&str, &'static str)]) -> Option<&'static str> {
    table.iter().find(|(mark, _)| ua.contains(mark)).map(|(_, word)| *word)
}

/// The browser and the system of a user agent in fixed words ("Chrome, Android"), never a part of
/// the user agent itself. None when neither is known. The order matters: Edge, Opera and Samsung
/// Internet also say Chrome, and Chrome also says Safari.
pub(crate) fn label(ua: &str) -> Option<String> {
    let browser = known(
        ua,
        &[
            ("Edg", "Edge"),
            ("OPR/", "Opera"),
            ("SamsungBrowser", "Samsung Internet"),
            ("Firefox", "Firefox"),
            ("FxiOS", "Firefox"),
            ("Chrome", "Chrome"),
            ("CriOS", "Chrome"),
            ("Safari", "Safari"),
        ],
    );
    let system = known(
        ua,
        &[
            ("Android", "Android"),
            ("iPhone", "iPhone"),
            ("iPad", "iPad"),
            ("Windows", "Windows"),
            ("Macintosh", "macOS"),
            ("CrOS", "ChromeOS"),
            ("Linux", "Linux"),
        ],
    );
    match (browser, system) {
        (Some(b), Some(s)) => Some(format!("{b}, {s}")),
        (one, other) => one.or(other).map(str::to_string),
    }
}

/// The name of a key that no person named: `chrome-android-k7mq`; `browser-k7mq` without a label.
pub(crate) fn name(label: Option<&str>, tail: &str) -> String {
    let words = label.unwrap_or("browser").to_ascii_lowercase();
    let words: Vec<&str> = words.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    format!("{}-{tail}", words.join("-"))
}

/// The answer to a right owner token in the form or in the URL: a 303 to `target` with a new `full`
/// key, or without a cookie when this browser already has a key for full access (a bookmark with
/// the token must not fill the list). When no key can be made, the sign-in page says why.
pub(crate) fn sign_in(st: &AppState, owner: &str, headers: &HeaderMap, who: (Role, &Caller), target: &str) -> Response {
    if who.0.owner() && who.1.key.is_some() {
        return see_other(target);
    }
    match issue_full(st, owner, headers, "token") {
        Ok(secret) => signed_in(target, &secret),
        Err(e) => {
            tracing::warn!("web: a sign-in with the token gave no key: {}", journal_text(st, &e));
            NoKey::of(&e).page(headers, target)
        }
    }
}

/// The key that replaces an old cookie, or None: then the old cookie works on.
pub(crate) fn change_old_cookie(st: &AppState, owner: &str, headers: &HeaderMap) -> Option<String> {
    match issue_full(st, owner, headers, OLD_COOKIE) {
        Ok(secret) => {
            st.guests.count_old_cookie_change();
            Some(secret)
        }
        // A client that drops cookies comes here at each page load: no line at INFO or above.
        Err(e @ GuestError::OldCookieKeys) => {
            tracing::debug!("web: an old sign-in got no key of its own: {}", e.text());
            None
        }
        Err(e) => {
            tracing::warn!("web: an old sign-in got no key of its own: {}", journal_text(st, &e));
            None
        }
    }
}

/// The text of `e` for the journal: the path of the key file has no data directory (task 0560).
pub(crate) fn journal_text(st: &AppState, e: &GuestError) -> String {
    lw_store::session_id::journal_error(&st.data_dir.join(lw_store::META_FILE), &e.text())
}

/// Writes the dates that wait for a synced clock ([`crate::guests::Guests::date`]) until `stop`.
pub(crate) async fn keep_dates(st: AppState, mut stop: watch::Receiver<bool>) {
    let mut told = false;
    loop {
        if let Access::Token(owner) = st.tokens.access()
            && let Err(e) = st.guests.date(&owner, &clock(&st))
            && !std::mem::replace(&mut told, true)
        {
            tracing::warn!("web: the end dates of the sign-ins were not saved: {}", journal_text(&st, &e));
        }
        tokio::select! {
            _ = stop.wait_for(|v| *v) => return,
            () = tokio::time::sleep(crate::limits::KEY_DATE_LOOK) => {}
        }
    }
}
