//! The pairing routes of the browsers (task 0443 step 2, docs/design/web-pairing.md §2, §7; state
//! table: ADR 0016): the sign-in page with the code of this browser, its poll, its claim, and the
//! Allow page of the owner. The JSON routes of the command are in `api::pair`.

use crate::caller::{Caller, clock};
use crate::guests::{GuestError, KeyKind};
use crate::home_network::HomeState;
use crate::keys::{self, NewKey};
use crate::pairing::{Approve, Code, NewError, RANDOM_LEN, Status, Typed};
use crate::pairing_pages::{AllowAnswer, allow_page, answer_page, code_block, state_alert, texts};
use crate::signin::{self, Pair, Problem, lang};
use crate::token::Access;
use crate::{AppState, Peer, Role};
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use std::net::IpAddr;
use std::time::Duration;

pub(crate) const PAIR_COOKIE: &str = "linkwatch_pair";

/// Tries to make a code when an entry has the same first 4 characters. The table holds a few tens of
/// entries at most, so the chance is below 1 in 2^14 each time.
const NEW_CODE_TRIES: usize = 3;

const SIGNIN_JS: &str = include_str!("signin.js");

/// The pair cookie: the wait secret, for this browser only. `Path=/` (not `/signin`): the 401
/// sign-in page of any path must see it, or a reload of `/` would make a new code. `Max-Age` is
/// the code life plus the claim window. `SameSite=Strict`: a cross-site page cannot send it.
fn pair_cookie(wait: &str) -> Option<HeaderValue> {
    let age = crate::limits::PAIR_CODE_LIFE_S + crate::limits::PAIR_CLAIM_WINDOW_S;
    HeaderValue::from_str(&format!("{PAIR_COOKIE}={wait}; Max-Age={age}; Path=/; HttpOnly; SameSite=Strict")).ok()
}

fn clear_pair_cookie() -> HeaderValue {
    HeaderValue::from_static("linkwatch_pair=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict")
}

/// The wait secret that the browser sent, or "".
fn wait_of(headers: &HeaderMap) -> &str {
    let cookies = headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';'));
    cookies.filter_map(|kv| kv.trim().split_once('=')).find_map(|(k, v)| (k == PAIR_COOKIE).then_some(v)).unwrap_or("")
}

fn lock(st: &AppState) -> std::sync::MutexGuard<'_, crate::pairing::Pairing> {
    st.pairing.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The `Host` of the request, and whether a browser may pair through it: a name that
/// `host_allowed` refuses (DNS rebinding) gets no code, no QR and no claim (spec §2).
pub(crate) fn pair_host(headers: &HeaderMap) -> (&str, bool) {
    match headers.get(header::HOST).map(HeaderValue::to_str) {
        None => ("", true),
        Some(Ok(host)) => (host, host.is_empty() || crate::access::host_allowed(host)),
        Some(Err(_)) => ("", false),
    }
}

fn random() -> Option<[u8; RANDOM_LEN]> {
    let mut r = [0u8; RANDOM_LEN];
    getrandom::fill(&mut r).ok().map(|()| r)
}

/// The code block of this browser: the entry of its pair cookie, or a new one (then the cookie
/// to set). Without a code (table full, no random bytes) the token field opens.
fn pair_part(
    st: &AppState,
    headers: &HeaderMap,
    peer: Peer,
    next: &str,
    t: &crate::pairing_pages::PairTexts,
) -> (Pair, Option<HeaderValue>) {
    let (host, allowed) = pair_host(headers);
    if !allowed {
        return (Pair::default(), None);
    }
    let life = Duration::from_secs(crate::limits::PAIR_CODE_LIFE_S);
    let mut p = lock(st);
    let now = p.now();
    if let Some(e) = p.find(now, wait_of(headers)) {
        let html = code_block(t, &e.code, host, life.saturating_sub(e.age(now)).as_secs());
        return (Pair { html, token_open: false, host: false }, None);
    }
    let ua = headers.get(header::USER_AGENT).map_or(String::new(), |v| String::from_utf8_lossy(v.as_bytes()).into_owned());
    for _ in 0..NEW_CODE_TRIES {
        let Some(r) = random() else { break };
        match p.new_entry(now, peer, &ua, next, &r) {
            Ok(e) => {
                return (
                    Pair { html: code_block(t, &e.code, host, life.as_secs()), token_open: false, host: false },
                    pair_cookie(e.wait()),
                );
            }
            Err(NewError::Full) => return (no_code(t.too_many), None),
            Err(NewError::Blocked) => return (no_code(t.blocked), None),
            Err(NewError::Taken) => {}
        }
    }
    (Pair::default(), None)
}

/// The reason instead of a code, with the token form open.
fn no_code(why: &str) -> Pair {
    Pair { html: format!(r#"<p class="alert" role="alert">{why}</p>"#), token_open: true, host: false }
}

/// What the sign-in page shows besides the code: the query (language), the page to open after
/// the sign-in, the problem, a line above the code (the state of an old code) and the status.
pub(crate) struct View<'a> {
    pub(crate) query: Option<&'a str>,
    pub(crate) next: &'a str,
    pub(crate) problem: Problem,
    pub(crate) alert: Option<&'a str>,
    pub(crate) status: StatusCode,
}

/// The sign-in page with the pairing code of this browser (§2). A server without a token to give
/// (open, locked) shows no code. On the measuring computer the command for it comes first.
pub(crate) fn signin_page(st: &AppState, headers: &HeaderMap, peer: Peer, v: &View<'_>) -> Response {
    let lang = lang(headers, v.query);
    let t = texts(lang);
    let (mut pair, cookie, block) = match st.tokens.access() {
        Access::Token(_) => {
            let (pair, cookie) = pair_part(st, headers, peer, v.next, t);
            (pair, cookie, crate::host_block::block(lang, pair_host(headers).0, peer))
        }
        Access::Open | Access::Locked => (Pair::default(), None, None),
    };
    if let Some(a) = v.alert {
        // The token form is open here only when this page has no new code to offer.
        pair.html = format!("{}\n{}", state_alert(t, a, !pair.token_open), pair.html);
    }
    if let Some(b) = block {
        (pair.html, pair.host) = (b + &pair.html, true);
    }
    pair.token_open |= matches!(v.problem, Problem::WrongToken | Problem::OldCookie | Problem::NoKey(_));
    let mut r = signin::page(headers, v.query, v.next, v.problem, v.status, &pair);
    if let Some(c) = cookie {
        r.headers_mut().append(header::SET_COOKIE, c);
    }
    r
}

/// `GET /signin.js`: the poll script of the waiting page (no data, no token needed).
pub(crate) async fn script() -> Response {
    crate::asset("text/javascript; charset=utf-8", SIGNIN_JS)
}

/// The fingerprint of the owner token now, or None when there is no token to give.
fn owner_fingerprint(st: &AppState, p: &crate::pairing::Pairing) -> Option<u64> {
    match st.tokens.access() {
        Access::Token(t) => Some(p.fingerprint(&t)),
        Access::Open | Access::Locked => None,
    }
}

/// `GET /signin/pair/status`: the state of this browser's entry. Never holds a secret.
pub(crate) async fn status(State(st): State<AppState>, headers: HeaderMap) -> Response {
    let s = {
        let mut p = lock(&st);
        let now = p.now();
        match owner_fingerprint(&st, &p) {
            Some(fp) => p.status(now, wait_of(&headers), fp),
            None => Status::Gone,
        }
    };
    let left_s = if let Status::Waiting { left_s } = s { left_s } else { 0 };
    let mut r = Json(serde_json::json!({ "state": s.name(), "left_s": left_s })).into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// `GET /signin/pair/done`: an approved entry is removed and gives a new key and a 303 to
/// its `next`; else the sign-in page again, with the state of the old code.
pub(crate) async fn done(State(st): State<AppState>, Extension(peer): Extension<Peer>, headers: HeaderMap, uri: Uri) -> Response {
    let tok = match st.tokens.access() {
        Access::Token(t) => t,
        Access::Open => return signin::see_other("/"),
        Access::Locked => {
            let v = View { query: uri.query(), next: "/", problem: Problem::BadFile, alert: None, status: StatusCode::OK };
            return signin_page(&st, &headers, peer, &v);
        }
    };
    if !pair_host(&headers).1 {
        return signin_page(
            &st,
            &headers,
            peer,
            &View { query: uri.query(), next: "/", problem: Problem::None, alert: None, status: StatusCode::OK },
        );
    }
    let claimed = {
        let mut p = lock(&st);
        let fp = p.fingerprint(&tok);
        let now = p.now();
        p.claim(now, wait_of(&headers), fp)
    };
    let t = texts(lang(&headers, uri.query()));
    let alert = match claimed {
        Ok((next, new)) => match keys::issue(&st, &tok, &new) {
            Ok(secret) => {
                let mut r = signin::signed_in(&next, &secret);
                r.headers_mut().append(header::SET_COOKIE, clear_pair_cookie());
                return r;
            }
            Err(e) => {
                tracing::warn!("web: an approval was not claimed: {}", keys::journal_text(&st, &e));
                Some(t.guest_failed)
            }
        },
        Err(Status::Waiting { .. } | Status::Approved) => None,
        Err(Status::Rejected) => Some(t.rejected),
        Err(Status::Expired) => Some(t.expired),
        Err(Status::Gone) => Some(t.gone),
    };
    signin_page(&st, &headers, peer, &View { query: uri.query(), next: "/", problem: Problem::None, alert, status: StatusCode::OK })
}

/// What the owner chose for a waiting browser.
pub(crate) struct Choice<'a> {
    pub(crate) kind: KeyKind,
    /// The typed name of a view-only device.
    pub(crate) name: Option<&'a str>,
    /// `scan`, `command` or `access`.
    pub(crate) made_by: &'static str,
    /// The id of the device that the page showed: the code must still be of this device.
    pub(crate) id: Option<&'a str>,
}

/// The browser that was approved, shown by the command, and the name of its key.
pub(crate) struct Seen {
    pub(crate) code: Code,
    pub(crate) ip: IpAddr,
    pub(crate) ua: String,
    pub(crate) name: String,
}

/// Why an approval was refused.
pub(crate) enum Refused {
    Table(Approve),
    Guest(GuestError),
    /// The caller is in without a key, so nobody could end what it approved (home-mode.md §3, task 0576).
    NoKey,
    /// Full access without a host request (home-mode.md §3).
    NotHost,
    /// View access while home mode is on and the caller is not at home (home-mode.md §10, decision 1).
    NotHome,
    /// The caller has an old cookie: its page load gives it a key, and a key must be the approver.
    OldCookie,
}

/// The name of a view grant: the typed one, else `guest-<first 4 of the code>`.
pub(crate) fn guest_name(typed: Option<&str>, code: &Code) -> String {
    match typed.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => n.to_string(),
        None => format!("guest-{}", code.head()),
    }
}

/// Whether this caller cannot let a device in for viewing now: home mode is on and the request does not
/// come from the home network. The measuring computer always can (state table 5 in `caller`).
fn not_home(st: &AppState, caller: &Caller, peer: Peer) -> bool {
    !caller.host && !matches!(crate::home_state::request_state(st, false, peer), HomeState::Off | HomeState::Home)
}

/// Approves the typed code for the owner token of now; full access only for a host request, whatever the
/// route and the page, and nothing from another place than home while home mode is on. Refused here when
/// the key could not be added (a full list, a used name, a bad file). One line without a part of the code, at every level: 4 characters
/// are enough to approve.
pub(crate) fn approve(st: &AppState, caller: &Caller, peer: Peer, typed: &Typed, choice: &Choice<'_>) -> Result<Seen, Refused> {
    let Access::Token(tok) = st.tokens.access() else { return Err(Refused::Table(Approve::NotFound)) };
    if caller.keyless() {
        return Err(Refused::NoKey);
    }
    if choice.kind != KeyKind::View && !caller.host {
        return Err(Refused::NotHost);
    }
    if caller.old_cookie() {
        return Err(Refused::OldCookie);
    }
    if not_home(st, caller, peer) {
        return Err(Refused::NotHome);
    }
    let mut p = lock(st);
    let now = p.now();
    let shown = p.by_code(now, typed).filter(|e| choice.id.is_none_or(|id| e.id == id));
    let Some(e) = shown else { return Err(Refused::Table(Approve::NotFound)) };
    let (code, ip, ua, label) = (e.code.clone(), e.from.ip, e.ua.clone(), keys::label(&e.ua));
    let name = match choice.kind {
        KeyKind::View => guest_name(choice.name, &code),
        KeyKind::Full | KeyKind::Host => keys::name(label.as_deref(), code.head()),
    };
    st.guests.can_add(&tok, choice.kind, &name, &clock(st)).map_err(Refused::Guest)?;
    let new = NewKey { kind: choice.kind, name: name.clone(), made_by: choice.made_by, label, approver: caller.approver() };
    let fp = p.fingerprint(&tok);
    match p.approve(now, typed, fp, new) {
        Approve::Done => {}
        refused => return Err(Refused::Table(refused)),
    }
    let kind = if choice.kind == KeyKind::View { "view only" } else { "full access" };
    tracing::info!("web: a pairing code was approved ({}): {kind}", choice.made_by);
    Ok(Seen { code, ip, ua, name })
}

/// Why pairing cannot give a token now (open UI, bad token file), as a 403.
fn pairing_off(st: &AppState) -> Option<Response> {
    crate::api::pairing_off(st).map(|why| (StatusCode::FORBIDDEN, why).into_response())
}

/// The refusal of a device that is in without a key (task 0576); the guard gives the same one before.
fn no_key() -> Response {
    (StatusCode::FORBIDDEN, crate::everyone::NO_KEY).into_response()
}

/// `GET /pair?code=`: the Allow page for the owner; others get the way to approve, without the
/// address or the user agent of the waiting browser.
pub(crate) async fn allow_get(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    Extension(caller): Extension<Caller>,
    Extension(peer): Extension<Peer>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    if let Some(r) = pairing_off(&st) {
        return r;
    }
    let t = texts(lang(&headers, uri.query()));
    let code = signin::query_value(uri.query(), "code").and_then(|c| Code::parse(&c));
    if !role.owner() {
        return answer_page(t, AllowAnswer::NotOwner, code.as_ref());
    }
    if caller.keyless() {
        return no_key();
    }
    let Some(code) = code else { return answer_page(t, AllowAnswer::BadCode, None) };
    let away = not_home(&st, &caller, peer);
    let mut p = lock(&st);
    let now = p.now();
    match p.by_code(now, &Typed::from(&code)) {
        None => answer_page(t, AllowAnswer::NotFound, None),
        Some(e) if e.approved() => answer_page(t, AllowAnswer::Already, None),
        Some(e) if away => answer_page(t, AllowAnswer::NotHome, Some(&e.code)),
        Some(e) => allow_page(t, e, now, caller.host),
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct AllowForm {
    code: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    name: String,
}

/// `POST /pair`: the owner presses "Allow".
pub(crate) async fn allow_post(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    Extension(caller): Extension<Caller>,
    Extension(peer): Extension<Peer>,
    headers: HeaderMap,
    uri: Uri,
    axum::Form(f): axum::Form<AllowForm>,
) -> Response {
    if let Some(r) = pairing_off(&st) {
        return r;
    }
    if !role.owner() {
        return (StatusCode::UNAUTHORIZED, "sign in as the owner to approve a browser").into_response();
    }
    // The guard refused a cookie without `Origin` already.
    if !crate::api::same_origin(&headers) {
        return (StatusCode::FORBIDDEN, "cross-origin request refused").into_response();
    }
    let t = texts(lang(&headers, uri.query()));
    let Some(code) = Code::parse(&f.code) else { return answer_page(t, AllowAnswer::BadCode, None) };
    let kind = match f.kind.as_str() {
        "full" => KeyKind::Full,
        "view" => KeyKind::View,
        _ => return answer_page(t, AllowAnswer::BadCode, None),
    };
    match approve(&st, &caller, peer, &Typed::from(&code), &Choice { kind, name: Some(&f.name), made_by: "scan", id: None }) {
        Ok(_) => answer_page(t, AllowAnswer::Allowed, None),
        Err(Refused::Table(Approve::Already)) => answer_page(t, AllowAnswer::Already, None),
        Err(Refused::Guest(e)) => crate::pairing_pages::guest_refused_page(t, &e.text()),
        Err(Refused::NoKey) => no_key(),
        Err(Refused::NotHost) => answer_page(t, AllowAnswer::OnlyHost, Some(&code)),
        Err(Refused::NotHome) => answer_page(t, AllowAnswer::NotHome, Some(&code)),
        Err(Refused::OldCookie) => answer_page(t, AllowAnswer::LoadAgain, None),
        Err(Refused::Table(_)) => answer_page(t, AllowAnswer::NotFound, None),
    }
}

#[cfg(test)]
pub(crate) mod log_tests;
