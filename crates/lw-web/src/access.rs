//! Access control for every request: the optional token (header, cookie, URL), the Host check,
//! the sign-in page for a person without the token, and the security headers.
//! The cases and their answers: the state table of task 0439.

use crate::caller::{By, Caller, Ends, LocalAddr, clock};
use crate::guests::{KeyKind, hash_hex};
use crate::home_network::HomeState;
use crate::token::Access;
use crate::{AppState, Peer, Role, everyone, keys, signin};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

pub(crate) const TOKEN_COOKIE: &str = "linkwatch_token";

/// Lifetime of a key and of its cookie: 90 days. A person signs in on a phone about once per season,
/// not after each browser restart; a lost device stops working after this time at the latest,
/// and a token change stops every device at once.
pub(crate) const COOKIE_MAX_AGE_S: u64 = 90 * 24 * 3600;

/// `Referrer-Policy` of every response (task 0475). `same-origin`: a same-origin form POST carries
/// the real `Origin` (a browser on plain HTTP sends no `Sec-Fetch-*`, and under `no-referrer` it
/// sends `Origin: null`), and no `Referer` goes to another origin, so a URL with `?token=` never
/// leaves this host. Never `unsafe-url`, `origin-when-cross-origin` or `no-referrer-when-downgrade`.
/// The sign-in and pairing pages repeat it in `<meta name="referrer">`.
const REFERRER_POLICY: &str = "same-origin";

/// The app page CSP. The sign-in page sets its own (it must send a form); `secured` keeps it.
const APP_CSP: &str = "default-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// What a request carried for one way of giving the token. `Wrong`: also a value that nobody compared
/// and that counts as wrong ([`creds`]).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Given {
    Absent,
    Wrong,
    Right,
    /// Given beside a key that makes it needless ([`creds`]): not compared, not counted, no effect.
    Unused,
}

impl Given {
    /// `tok` None (locked, or the values are not to be compared): every given value is wrong. The same
    /// value again is one value.
    fn of(values: &[&str], tok: Option<&[u8]>) -> Self {
        match (values, tok) {
            ([], _) => Self::Absent,
            ([v, ..], Some(t)) if one_value(values) && eq_const(v.as_bytes(), t) => Self::Right,
            _ => Self::Wrong,
        }
    }

    fn unused(values: &[&str]) -> Self {
        if values.is_empty() { Self::Absent } else { Self::Unused }
    }

    /// A given value that can be a try of the owner token.
    fn is_try(self) -> bool {
        matches!(self, Self::Wrong | Self::Right)
    }
}

/// The values are one value, once or many times.
fn one_value(values: &[&str]) -> bool {
    values.first().is_some_and(|v| values.iter().all(|other| other == v))
}

/// Paths that a person without the token may load: the sign-in page, its style and poll script,
/// the pairing routes (task 0443), the link of `web open` (task 0567). They hold no measurement data;
/// the pairing handlers decide by [`Role`] who is the owner.
fn public_path(path: &str) -> bool {
    matches!(path, "/signin" | "/signin.css" | "/signin.js" | "/signin/pair/status" | "/signin/pair/done" | "/pair" | "/open")
}

/// Paths of the app itself (API, script, style): without the token they answer 401 plain text,
/// never the sign-in page.
fn app_resource(path: &str) -> bool {
    path.starts_with("/api/") || path.starts_with("/js/") || path == "/style.css"
}

/// Host names a browser may use for the UI without a token. Anything else is refused so a
/// web page cannot read the API through DNS rebinding (attacker domain resolving to this box).
pub(crate) fn host_allowed(host: &str) -> bool {
    let Some(h) = host_name(host) else { return false };
    if host.starts_with('[') {
        return h.parse::<std::net::Ipv6Addr>().is_ok();
    }
    let h = h.to_ascii_lowercase();
    h.parse::<std::net::Ipv4Addr>().is_ok()
        || h == "localhost"
        || !h.contains('.')
        || [".local", ".lan", ".home.arpa", ".internal"].iter().any(|s| h.ends_with(s))
}

/// The name in a `Host` value without the port, or the address in brackets; "" for `:8080`. None: a
/// bracket form that is not complete.
pub(crate) fn host_name(host: &str) -> Option<&str> {
    let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    let Some(v6) = host.strip_prefix('[') else {
        return Some(host.rsplit_once(':').filter(|(_, port)| digits(port)).map_or(host, |(name, _)| name));
    };
    let (addr, rest) = v6.split_once(']')?;
    (rest.is_empty() || rest.strip_prefix(':').is_some_and(|p| !p.is_empty() && digits(p))).then_some(addr)
}

pub(crate) fn eq_const(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Host check (DNS rebinding defence) for every request that is served without a token.
fn host_refused(headers: &HeaderMap) -> Option<Response> {
    let hdr = headers.get(header::HOST)?;
    let Ok(host) = hdr.to_str() else {
        return Some(secured((StatusCode::FORBIDDEN, "invalid Host header").into_response(), None));
    };
    (!host.is_empty() && !host_allowed(host)).then(|| secured((StatusCode::FORBIDDEN, "unexpected Host header").into_response(), None))
}

/// The token in the `Authorization`, `Cookie` and URL of a request.
struct Creds {
    bearer: Given,
    cookie: Given,
    query: Given,
}

impl Creds {
    /// The request gives a token in a way that `cookie_counts` lets count. A key is no token.
    fn gives(&self, cookie_counts: bool) -> bool {
        self.bearer.is_try() || self.query.is_try() || (cookie_counts && self.cookie.is_try())
    }

    /// A wrong token that counts for the limit of should 1: a bearer or `?token=` that is not the
    /// owner's, also beside a `view` key: its answer shows which token is right (task 0596). A cookie
    /// counts only when it lets nobody in and `cookie_counts`.
    fn wrong(&self, role: Role, cookie_counts: bool) -> bool {
        let cookie = cookie_counts && role == Role::Anonymous && self.cookie.is_try();
        !self.owner_token() && (self.bearer == Given::Wrong || self.query == Given::Wrong || cookie)
    }

    /// The owner token as Bearer or as `?token=`.
    fn owner_token(&self) -> bool {
        self.bearer == Given::Right || self.query == Given::Right
    }

    /// A page at a URL with `?token=` opens signed in: the token is right, or nobody asked because the
    /// browser has its own key. The answer is the same for both, so it does not tell a right token.
    fn query_opens(&self) -> bool {
        matches!(self.query, Given::Right | Given::Unused)
    }

    /// Nothing but cookies, if anything.
    fn only_cookies(&self) -> bool {
        self.bearer == Given::Absent && self.query == Given::Absent
    }
}

/// The values of every `linkwatch_token` cookie of a request.
fn token_cookies(headers: &HeaderMap) -> impl Iterator<Item = &str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .filter_map(|(k, v)| (k == TOKEN_COOKIE).then_some(v))
}

/// The value of every `Authorization: Bearer` header of a request.
fn bearers(headers: &HeaderMap) -> impl Iterator<Item = &str> {
    headers.get_all(header::AUTHORIZATION).iter().filter_map(|v| v.to_str().ok()?.strip_prefix("Bearer ")).map(str::trim)
}

fn query_tokens(req: &Request) -> impl Iterator<Item = &str> {
    req.uri().query().unwrap_or("").split('&').filter_map(|kv| kv.split_once('=')).filter_map(|(k, v)| (k == "token").then_some(v))
}

/// The one place that compares a request with the owner token `tok` before a handler runs. `key`: the
/// kind of the key of this browser ([`key_of`]). The wrong-token limit counts requests, so a request
/// tests one value at most (task 0568, review r1 S1); the table of all cases: `token_guard`.
///
/// 1. Beside a `full` or `host` key that counts here, nothing is compared (task 0603).
/// 2. The value of `Authorization: Bearer` or `?token=`. With two different values, none is
///    compared and each is wrong.
/// 3. Without such a value, the only cookie, on a request where a cookie counts ([`cookie_counts`]).
///    An old cookie beside `?token=` is not compared: the person opened a link with the token.
///
/// `everyone`: the request is in without a key ([`may_be_everyone`]). Then no cookie is compared too: a
/// right owner token would get another answer than a wrong one, and no wrong one is counted.
///
/// A key is no guess: every cookie is looked up as a key, so an old cookie beside a key does no harm.
/// On `POST /signin` only the value of the form is compared (`signin::submit`).
fn creds(req: &Request, tok: Option<&[u8]>, key: Option<KeyKind>, everyone: bool) -> Creds {
    let bearers: Vec<&str> = bearers(req.headers()).collect();
    let queries: Vec<&str> = query_tokens(req).collect();
    let cookies: Vec<&str> = token_cookies(req.headers()).collect();
    if everyone || key.is_some_and(|kind| kind != KeyKind::View) {
        return Creds { bearer: Given::unused(&bearers), query: Given::unused(&queries), cookie: Given::unused(&cookies) };
    }
    let typed = [bearers.as_slice(), &queries].concat();
    let one = tok.filter(|_| one_value(&typed) && !sign_in_form(req));
    let cookie = match key {
        Some(_) => Given::unused(&cookies),
        None => Given::of(&cookies, tok.filter(|_| typed.is_empty() && cookie_counts(req))),
    };
    Creds { bearer: Given::of(&bearers, one), query: Given::of(&queries, one), cookie }
}

/// The value of a request that is wrong, for the keyed hash of the wrong-token count (never kept):
/// what [`creds`] looks at, so the Bearer and `?token=`, else the cookies. Not a cookie beside a Bearer:
/// a proxy adds one Bearer to the requests of many browsers, and that is one value (task 0603).
fn wrong_value(req: &Request) -> Vec<u8> {
    let mut values: Vec<&str> = bearers(req.headers()).chain(query_tokens(req)).collect();
    if values.is_empty() {
        values = token_cookies(req.headers()).collect();
    }
    values.dedup();
    values.into_iter().flat_map(|v| v.bytes().chain([0])).collect()
}

/// `POST /signin`: its form value is the try, and `signin::submit` counts it. An old cookie on it
/// does not count too (task 0493 r1 f7; [`cookie_counts`]).
fn sign_in_form(req: &Request) -> bool {
    req.method() == Method::POST && req.uri().path() == "/signin"
}

/// A cookie is compared with the owner token, and a wrong one counts for the limit of should 1. Not
/// compared and not counted: a cookie on a request whose answer is the same
/// for each role (task 0494, 0493 r2 f2 f3): a GET of a public path but `/pair`, and the form
/// POST. A stale cookie goes with each load of the sign-in form and its style, and must never
/// close that form. `/pair` shows the Allow page only to the owner, and a guest gets 403 on any
/// other method, so a cookie there is a checked guess and counts. A Bearer or `?token=` counts on every path,
/// but not beside a key with full access ([`creds`]).
/// `/open` answers a `host` key in another way too, but only from this host, and such a key has 130
/// random bits: no guess finds it. A stale cookie must not close the link.
fn cookie_counts(req: &Request) -> bool {
    let path = req.uri().path();
    let read_only = matches!(*req.method(), Method::GET | Method::HEAD);
    let same_for_each_role = public_path(path) && path != "/pair" && (read_only || sign_in_form(req));
    !same_for_each_role
}

/// A request that gives a token: in a way the guard counts, or as the body of `POST /signin`.
fn gives_token(req: &Request, c: &Creds) -> bool {
    c.gives(cookie_counts(req)) || sign_in_form(req)
}

/// The answer of the guard to a guest (`View`) before any handler runs (ADR 0017): every method
/// but GET and HEAD, and the owner-only reads. `POST /signin` stays open: it only checks a pasted
/// owner token. No list of POST routes: a later one is closed for guests without a change here.
fn view_refused(method: &Method, path: &str) -> Option<Response> {
    let read_only = matches!(*method, Method::GET | Method::HEAD);
    let owner_only = path.starts_with("/api/pair") || path.starts_with("/api/credentials");
    let sign_in = path == "/signin" && *method == Method::POST;
    ((!read_only && !sign_in) || owner_only)
        .then(|| (StatusCode::FORBIDDEN, "view-only access: ask the owner for full access").into_response())
}

/// Whether "full access for everyone" can apply (task 0576): a request without a valid key for full access
/// and without a try of the token, right or wrong. Not on a public path whose answer is the same for each
/// role ([`cookie_counts`]).
fn may_be_everyone(req: &Request, key: Option<KeyKind>) -> bool {
    let typed = req.headers().contains_key(header::AUTHORIZATION) || query_tokens(req).next().is_some();
    key.is_none_or(|kind| kind == KeyKind::View) && !typed && cookie_counts(req)
}

/// The key of this browser that counts at this place: a `host` key only from a host peer.
fn key_of(st: &AppState, req: &Request, tok: &str, at_host: bool) -> Option<(String, KeyKind)> {
    let found = st.guests.find(tok, token_cookies(req.headers()), &clock(st));
    found.filter(|(_, kind)| *kind != KeyKind::Host || at_host)
}

/// The wrong-token limit for this request: counts a wrong token, and gives the rest of the wait when the
/// client must wait; None when the request goes on. The rule and its reasons: `token_guard`.
fn must_wait(st: &AppState, req: &Request, c: &Creds, role: Role, client: Peer) -> Option<u64> {
    if !gives_token(req, c) {
        return None;
    }
    let wrong = c.wrong(role, cookie_counts(req)).then(|| wrong_value(req));
    st.wrong_tokens.check(client.ip, wrong.as_deref())
}

/// Who asks (home-mode.md §2, §3; the state table in `caller`). `key`: the key of this browser
/// ([`key_of`]); a locked server has none. The owner token in a cookie counts only as an old cookie.
/// `everyone`: let in without a key.
fn who(st: &AppState, c: &Creds, key: Option<&(String, KeyKind)>, at_host: bool, everyone: Option<Ends>) -> (Role, Caller) {
    if let Some(ends) = everyone {
        return (Role::Owner, Caller { by: Some(By::Everyone(ends)), ..Caller::default() });
    }
    if c.owner_token() {
        return (Role::Owner, Caller { host: at_host && c.bearer == Given::Right, key: None, by: Some(By::Bearer) });
    }
    match key {
        Some((hash, kind)) => {
            let role = if *kind == KeyKind::View { Role::View } else { Role::Owner };
            (role, Caller { host: *kind == KeyKind::Host, key: Some(hash.as_str().into()), by: Some(By::Key) })
        }
        None if c.cookie == Given::Right && st.guests.old_cookie_counts(&clock(st)) => {
            (Role::Owner, Caller { by: Some(By::OldCookie), ..Caller::default() })
        }
        None => (Role::Anonymous, Caller::default()),
    }
}

/// A request that can change something and comes by a cookie needs the `Origin` of this host with its
/// port (home-mode.md §3; the table in `caller`). Another port of this host name is the same site for
/// a browser, so `SameSite` does not stop it. One check for every route; only Bearer may leave the
/// header out, because no page can make a browser send it. On `POST /signin` an old cookie is not
/// compared ([`creds`]), so any cookie needs it there: the answer does not tell a right one.
fn origin_refused(req: &Request, c: &Creds, caller: &Caller) -> Option<Response> {
    let read_only = matches!(*req.method(), Method::GET | Method::HEAD);
    let same = req.headers().contains_key(header::ORIGIN) && crate::api::same_origin(req.headers());
    let by_cookie = caller.by_cookie() || (sign_in_form(req) && c.only_cookies() && c.cookie != Given::Absent);
    (by_cookie && !read_only && !same).then(|| {
        (StatusCode::FORBIDDEN, "cross-origin request refused: a request with a cookie needs the Origin of this host").into_response()
    })
}

/// A page load that changes an old cookie to a key (home-mode.md §4). One page load sends many
/// requests, so only the pages do it. `/pair` too: a phone can open it first, and the view keys
/// that it approves need its key.
fn changes_old_cookie(req: &Request, caller: &Caller) -> bool {
    caller.old_cookie() && *req.method() == Method::GET && matches!(req.uri().path(), "/" | "/index.html" | "/pair")
}

/// Access control (optional token, guest role, Host check) and security headers for every
/// response. A locked server (bad token file at start) answers as a server with a token that
/// nobody has. The role table: ADR 0017.
pub(crate) async fn guard(State(st): State<AppState>, mut req: Request, next: Next) -> Response {
    let peer = req.extensions().get::<ConnectInfo<std::net::SocketAddr>>().map_or(std::net::Ipv4Addr::UNSPECIFIED.into(), |c| c.0.ip());
    let client = Peer { ip: peer.to_canonical(), local: req.extensions().get::<LocalAddr>().map(|l| l.0.ip()) };
    req.extensions_mut().insert(client);
    let tok = match st.tokens.access() {
        Access::Open => {
            if let Some(r) = host_refused(req.headers()) {
                return r;
            }
            req.extensions_mut().insert(Role::Owner);
            req.extensions_mut().insert(Caller::default());
            return secured(next.run(req).await, None);
        }
        Access::Token(t) => Some(t),
        Access::Locked => None,
    };
    let key = tok.as_deref().and_then(|t| key_of(&st, &req, t, client.at_host()));
    let kind = key.as_ref().map(|(_, kind)| *kind);
    let ask = tok.as_deref().filter(|_| may_be_everyone(&req, kind)).and_then(|_| everyone::ask_of(&req));
    let everyone = match ask {
        Some(ask) => everyone::let_in(&st, ask).await,
        None => None,
    };
    let c = creds(&req, tok.as_deref().map(str::as_bytes), kind, everyone.is_some());
    let (role, caller) = who(&st, &c, key.as_ref(), client.at_host(), everyone);
    // Should 1: a peer with too many wrong tokens waits; a locked server has no token to guess.
    if tok.is_some()
        && let Some(wait) = must_wait(&st, &req, &c, role, client)
    {
        return secured(crate::token_guard::too_many(wait), None);
    }
    // Any answer can carry the cookie of a renewed key, a refusal too: the key itself is good.
    // Not the view key of a request that is in without it: nothing of that way stays.
    let own = tok.clone().zip(key.filter(|_| everyone.is_none()));
    let renewed = own.as_ref().and_then(|(tok, key)| renewed_secret(&st, tok, key, req.headers(), client));
    let mut answer = answer(&st, req, next, Asked { tok, c, role, caller, client }).await;
    // The request can end its own key ("Sign out"): then the browser gets no cookie back.
    if let Some((secret, (tok, (hash, _)))) = renewed.zip(own)
        && st.guests.holds(&tok, &hash, &clock(&st))
    {
        keep_key_cookie(&mut answer, &secret);
    }
    answer
}

/// Notes the use of the key of this browser. Its secret when the key got a new end date: at home, with
/// the first request of a day (task 0571; state table 5 in `caller`).
fn renewed_secret(st: &AppState, tok: &str, (hash, kind): &(String, KeyKind), headers: &HeaderMap, client: Peer) -> Option<String> {
    let at_home = || crate::home_state::request_state(st, *kind == KeyKind::Host, client) == HomeState::Home;
    if !st.guests.used(tok, hash, &clock(st), at_home) {
        return None;
    }
    token_cookies(headers).find(|secret| hash_hex(secret) == *hash).map(str::to_string)
}

/// Adds the cookie of a renewed key, unless the answer has a new key for this browser already.
fn keep_key_cookie(answer: &mut Response, secret: &str) {
    let new_key = |v: &HeaderValue| v.as_bytes().strip_prefix(TOKEN_COOKIE.as_bytes()).is_some_and(|rest| rest.starts_with(b"="));
    let h = answer.headers_mut();
    if !h.get_all(header::SET_COOKIE).iter().any(new_key) {
        set_key_cookie(h, secret);
    }
}

/// What the guard knows about a request of a server that is not open.
struct Asked {
    /// None: a locked server.
    tok: Option<Arc<str>>,
    c: Creds,
    role: Role,
    caller: Caller,
    client: Peer,
}

/// The answer for the role of the request. A request without a key passed the origin check already (E7).
async fn answer(st: &AppState, mut req: Request, next: Next, asked: Asked) -> Response {
    let Asked { tok, c, role, caller, client } = asked;
    if role == Role::View
        && let Some(r) = view_refused(req.method(), req.uri().path())
    {
        return secured(r, None);
    }
    if let Some(r) = everyone::refused(req.uri().path()).filter(|_| caller.keyless()) {
        return secured(r, None);
    }
    if let Some(r) = origin_refused(&req, &c, &caller) {
        return secured(r, None);
    }
    req.extensions_mut().insert(caller.clone());
    req.extensions_mut().insert(role);
    let read_only = matches!(*req.method(), Method::GET | Method::HEAD);
    if read_only && c.query != Given::Absent && public_path(req.uri().path()) {
        return secured(signin::token_left_url(st, &req, (role, &caller), tok.as_deref().filter(|_| c.query_opens())), None);
    }
    let own_key = tok.as_deref().filter(|_| changes_old_cookie(&req, &caller)).and_then(|t| keys::change_old_cookie(st, t, req.headers()));
    if public_path(req.uri().path()) || role == Role::View {
        // The owner may approve a browser on a public path: the handler needs to know who asks.
        return secured(next.run(req).await, own_key.as_deref());
    }
    let locked = tok.is_none();
    match tok {
        // The token leaves the URL of a page: the browser gets a key, or keeps its own one, and loads the
        // same page. On an API path the token in the URL is for scripts and gives no cookie.
        Some(tok) if c.query_opens() && read_only && !app_resource(req.uri().path()) => {
            let target = signin::local_target(req.uri().path(), req.uri().query());
            secured(keys::sign_in(st, &tok, req.headers(), (role, &caller), &target), None)
        }
        Some(_) if role == Role::Owner => secured(next.run(req).await, own_key.as_deref()),
        _ => anonymous_request(st, req, next, &c, client, locked).await,
    }
}

/// A request without a credential: the open read view, the sign-in page, or 401.
async fn anonymous_request(st: &AppState, req: Request, next: Next, c: &Creds, peer: Peer, locked: bool) -> Response {
    let path = req.uri().path();
    let read_only = matches!(*req.method(), Method::GET | Method::HEAD);
    if st.open_view && read_only {
        if let Some(r) = host_refused(req.headers()) {
            return r;
        }
        return secured(next.run(req).await, None);
    }
    if read_only && !app_resource(path) {
        // Locked: the file on the device is bad; the token of the person is not to blame.
        let problem = if locked { signin::Problem::BadFile } else { signin::Problem::from_given(c.query, c.cookie) };
        let next = signin::local_target(path, req.uri().query());
        let view =
            crate::pairing_routes::View { query: req.uri().query(), next: &next, problem, alert: None, status: StatusCode::UNAUTHORIZED };
        let page = crate::pairing_routes::signin_page(st, req.headers(), peer, &view);
        return secured(page, None);
    }
    secured((StatusCode::UNAUTHORIZED, "token required: open the UI in a browser to sign in").into_response(), None)
}

/// Adds the cookie of the key `secret` to an answer. No cache may keep this answer, whatever its
/// handler said: a proxy would give the secret to another person.
pub(crate) fn set_key_cookie(h: &mut HeaderMap, secret: &str) {
    if let Some(v) = key_cookie(secret) {
        h.append(header::SET_COOKIE, v);
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
}

/// The `Set-Cookie` value that keeps the key `secret` in this browser for [`COOKIE_MAX_AGE_S`].
/// `SameSite=Lax`, not `Strict`: a link from another app (`/?token=`) answers a redirect, and
/// with `Strict` the browser would not send the new cookie on it. Every control request is a
/// POST with a JSON body and a same-origin check, so Lax keeps CSRF closed.
fn key_cookie(secret: &str) -> Option<HeaderValue> {
    HeaderValue::from_str(&format!("{TOKEN_COOKIE}={secret}; Max-Age={COOKIE_MAX_AGE_S}; Path=/; HttpOnly; SameSite=Lax")).ok()
}

pub(crate) fn secured(mut r: Response, set_cookie: Option<&str>) -> Response {
    let h = r.headers_mut();
    h.entry(header::CONTENT_SECURITY_POLICY).or_insert(HeaderValue::from_static(APP_CSP));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static(REFERRER_POLICY));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    if let Some(secret) = set_cookie {
        set_key_cookie(h, secret);
    }
    r
}
