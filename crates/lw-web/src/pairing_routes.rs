//! The pairing routes of the browsers (task 0443 step 2, docs/design/web-pairing.md §2, §7; state
//! table: ADR 0016): the sign-in page with the code of this browser, its poll, its claim, and the
//! Allow page of the owner. The JSON routes of the command are in `api::pair`.

use crate::guests::{GuestEntry, GuestError};
use crate::pairing::{Approve, Code, Grant, NewError, RANDOM_LEN, Status};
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

/// Tries to make a code when the random code is already in use (chance 8 in 2^40 each time).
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
fn pair_host(headers: &HeaderMap) -> (&str, bool) {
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
    peer: IpAddr,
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
        return (Pair { html, token_open: false }, None);
    }
    let ua = headers.get(header::USER_AGENT).map_or(String::new(), |v| String::from_utf8_lossy(v.as_bytes()).into_owned());
    for _ in 0..NEW_CODE_TRIES {
        let Some(r) = random() else { break };
        match p.new_entry(now, peer, &ua, next, &r) {
            Ok(e) => return (Pair { html: code_block(t, &e.code, host, life.as_secs()), token_open: false }, pair_cookie(e.wait())),
            Err(NewError::Full) => {
                return (Pair { html: format!(r#"<p class="alert" role="alert">{}</p>"#, t.too_many), token_open: true }, None);
            }
            Err(NewError::Taken) => {}
        }
    }
    (Pair::default(), None)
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
/// (open, locked) shows no code.
pub(crate) fn signin_page(st: &AppState, headers: &HeaderMap, peer: IpAddr, v: &View<'_>) -> Response {
    let t = texts(lang(headers, v.query));
    let (mut pair, cookie) = match st.tokens.access() {
        Access::Token(_) => pair_part(st, headers, peer, v.next, t),
        Access::Open | Access::Locked => (Pair::default(), None),
    };
    if let Some(a) = v.alert {
        pair.html = format!("{}\n{}", state_alert(t, a), pair.html);
    }
    pair.token_open |= matches!(v.problem, Problem::WrongToken | Problem::OldCookie);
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

/// `GET /signin/pair/done`: an approved entry is removed and gives the token cookie and a 303 to
/// its `next`; else the sign-in page again, with the state of the old code.
pub(crate) async fn done(State(st): State<AppState>, Extension(Peer(peer)): Extension<Peer>, headers: HeaderMap, uri: Uri) -> Response {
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
        Ok((next, grant)) => match cookie_of(&st, &tok, grant) {
            Ok(secret) => {
                let mut r = signin::signed_in(&next, &secret);
                r.headers_mut().append(header::SET_COOKIE, clear_pair_cookie());
                return r;
            }
            Err(e) => {
                tracing::warn!("web: a view-only approval was not claimed: {}", journal_text(&st.data_dir, &e));
                Some(t.guest_failed)
            }
        },
        Err(Status::Waiting { .. } | Status::Approved) => None,
        Err(Status::Expired) => Some(t.expired),
        Err(Status::Gone) => Some(t.gone),
    };
    signin_page(&st, &headers, peer, &View { query: uri.query(), next: "/", problem: Problem::None, alert, status: StatusCode::OK })
}

/// The text of `e` for the journal: the path of the guests file has no data directory (task 0560).
fn journal_text(data_dir: &std::path::Path, e: &GuestError) -> String {
    lw_store::session_id::journal_error(&data_dir.join(lw_store::META_FILE), &e.text())
}

/// The cookie value of a claimed grant: the owner token, or the secret of a new guest whose hash
/// goes to the guests file (the secret itself is never stored or logged).
fn cookie_of(st: &AppState, owner: &str, grant: Grant) -> Result<String, GuestError> {
    let Grant::View { name, made_by } = grant else { return Ok(owner.to_string()) };
    let secret = guest_secret().ok_or_else(|| GuestError::Write("no random bytes from the OS".into()))?;
    let created = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let entry = GuestEntry { name, secret_sha256: crate::guests::hash_hex(&secret), created, made_by: made_by.into() };
    st.guests.add(owner, entry)?;
    Ok(secret)
}

/// A new guest secret: 26 characters of `a-z2-7` (130 bits), the cookie format of the owner token.
fn guest_secret() -> Option<String> {
    const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut r = [0u8; 26];
    getrandom::fill(&mut r).ok()?;
    Some(r.iter().map(|b| char::from(ALPHABET[usize::from(b & 31)])).collect())
}

/// Who approved: shown by the command and logged without the code's second half.
pub(crate) struct Seen {
    pub(crate) ip: IpAddr,
    pub(crate) ua: String,
}

/// Why an approval was refused.
pub(crate) enum Refused {
    Table(Approve),
    Guest(GuestError),
}

/// The name of a view grant: the typed one, else `guest-<first 4 of the code>`.
pub(crate) fn guest_name(typed: Option<&str>, code: &Code) -> String {
    match typed.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => n.to_string(),
        None => format!("guest-{}", &code.as_str()[..4]),
    }
}

/// Approves `code` with `grant` for the owner token of now. `how`: `scan` or `command`. A view
/// grant is refused here when its guest could not be added (a 21st, a used name, a bad file). One
/// `info` line: the first 4 characters of the code only.
pub(crate) fn approve(st: &AppState, code: &Code, how: &str, grant: Grant) -> Result<Seen, Refused> {
    let Access::Token(tok) = st.tokens.access() else { return Err(Refused::Table(Approve::NotFound)) };
    if let Grant::View { name, .. } = &grant {
        st.guests.can_add(&tok, name).map_err(Refused::Guest)?;
    }
    let kind = if grant == Grant::Full { "full access" } else { "view only" };
    let mut p = lock(st);
    let now = p.now();
    let fp = p.fingerprint(&tok);
    match p.approve(now, code, fp, grant.clone()) {
        Approve::Done => {}
        refused => return Err(Refused::Table(refused)),
    }
    tracing::info!("web: a pairing code was approved ({how}): {kind}");
    tracing::debug!("web: pairing code {}… approved", &code.as_str()[..4]);
    p.by_code(now, code).map(|e| Seen { ip: e.ip, ua: e.ua.clone() }).ok_or(Refused::Table(Approve::NotFound))
}

/// Why pairing cannot give a token now (open UI, bad token file), as a 403.
fn pairing_off(st: &AppState) -> Option<Response> {
    crate::api::pairing_off(st).map(|why| (StatusCode::FORBIDDEN, why).into_response())
}

/// `GET /pair?code=`: the Allow page for the owner; others get the way to approve, without the
/// address or the user agent of the waiting browser.
pub(crate) async fn allow_get(State(st): State<AppState>, Extension(role): Extension<Role>, headers: HeaderMap, uri: Uri) -> Response {
    if let Some(r) = pairing_off(&st) {
        return r;
    }
    let t = texts(lang(&headers, uri.query()));
    let code = signin::query_value(uri.query(), "code").and_then(|c| Code::parse(&c));
    if !role.owner() {
        return answer_page(t, AllowAnswer::NotOwner, code.as_ref());
    }
    let Some(code) = code else { return answer_page(t, AllowAnswer::BadCode, None) };
    let mut p = lock(&st);
    let now = p.now();
    match p.by_code(now, &code) {
        None => answer_page(t, AllowAnswer::NotFound, None),
        Some(e) if e.approved() => answer_page(t, AllowAnswer::Already, None),
        Some(e) => allow_page(t, e, now),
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

/// CSRF rule of `POST /pair` (§7): an `Origin` header is required (every browser sends it on a
/// form POST), and `same_origin` must accept it (this host, or `null` with `same-origin`).
fn origin_is_this_host(headers: &HeaderMap) -> bool {
    headers.contains_key(header::ORIGIN) && crate::api::same_origin(headers)
}

/// `POST /pair`: the owner presses "Allow".
pub(crate) async fn allow_post(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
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
    if !origin_is_this_host(&headers) {
        return (StatusCode::FORBIDDEN, "cross-origin request refused").into_response();
    }
    let t = texts(lang(&headers, uri.query()));
    let Some(code) = Code::parse(&f.code) else { return answer_page(t, AllowAnswer::BadCode, None) };
    let grant = match f.kind.as_str() {
        "full" => Grant::Full,
        "view" => Grant::View { name: guest_name(Some(&f.name), &code), made_by: "scan" },
        _ => return answer_page(t, AllowAnswer::BadCode, None),
    };
    match approve(&st, &code, "scan", grant) {
        Ok(_) => answer_page(t, AllowAnswer::Allowed, None),
        Err(Refused::Table(Approve::Already)) => answer_page(t, AllowAnswer::Already, None),
        Err(Refused::Guest(e)) => crate::pairing_pages::guest_refused_page(t, &e.text()),
        Err(Refused::Table(_)) => answer_page(t, AllowAnswer::NotFound, None),
    }
}

#[cfg(test)]
mod log_tests;
