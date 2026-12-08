//! Access control for every request: the optional token (header, cookie, URL), the Host check,
//! the sign-in page for a person without the token, and the security headers.
//! The cases and their answers: the state table of task 0439.

use crate::token::Access;
use crate::{AppState, Authed, Peer, signin};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

pub(crate) const TOKEN_COOKIE: &str = "linkwatch_token";

/// Lifetime of the token cookie: 90 days. A person signs in on a phone about once per season,
/// not after each browser restart; a lost device stops working after this time at the latest,
/// and a token change stops every device at once.
pub(crate) const COOKIE_MAX_AGE_S: u64 = 90 * 24 * 3600;

/// The app page CSP. The sign-in page sets its own (it must send a form); `secured` keeps it.
const APP_CSP: &str = "default-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// What a request carried for one way of giving the token.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Given {
    Absent,
    Wrong,
    Right,
}

impl Given {
    /// `tok` None (locked): every given value is wrong.
    fn of<'a>(mut values: impl Iterator<Item = &'a str>, tok: Option<&[u8]>) -> Self {
        let right = |v: &str| tok.is_some_and(|t| eq_const(v.as_bytes(), t));
        values.try_fold(Self::Absent, |_, v| if right(v) { Err(()) } else { Ok(Self::Wrong) }).unwrap_or(Self::Right)
    }
}

/// Paths that a person without the token may load: the sign-in page, its style and poll script,
/// the pairing routes (task 0443). They hold no measurement data; the pairing handlers decide by
/// [`Authed`] who is the owner.
fn public_path(path: &str) -> bool {
    matches!(path, "/signin" | "/signin.css" | "/signin.js" | "/signin/pair/status" | "/signin/pair/done" | "/pair")
}

/// Paths of the app itself (API, script, style): without the token they answer 401 plain text,
/// never the sign-in page.
fn app_resource(path: &str) -> bool {
    path.starts_with("/api/") || path.starts_with("/js/") || path == "/style.css"
}

/// Host names a browser may use for the UI without a token. Anything else is refused so a
/// web page cannot read the API through DNS rebinding (attacker domain resolving to this box).
pub(crate) fn host_allowed(host: &str) -> bool {
    let h = match host.strip_prefix('[') {
        Some(v6) => {
            let Some((addr, rest)) = v6.split_once(']') else { return false };
            let port_ok = rest.is_empty() || rest.strip_prefix(':').is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
            return port_ok && addr.parse::<std::net::Ipv6Addr>().is_ok();
        }
        None => host.rsplit_once(':').map_or(host, |(h, p)| if p.bytes().all(|b| b.is_ascii_digit()) { h } else { host }),
    };
    let h = h.to_ascii_lowercase();
    h.parse::<std::net::Ipv4Addr>().is_ok()
        || h == "localhost"
        || !h.contains('.')
        || [".local", ".lan", ".home.arpa", ".internal"].iter().any(|s| h.ends_with(s))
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
    bearer: bool,
    cookie: Given,
    query: Given,
}

fn creds(req: &Request, tok: Option<&[u8]>) -> Creds {
    let headers = req.headers();
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|v| tok.is_some_and(|t| eq_const(v.trim().as_bytes(), t)));
    let cookies = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .filter_map(|(k, v)| (k == TOKEN_COOKIE).then_some(v));
    let query =
        req.uri().query().unwrap_or("").split('&').filter_map(|kv| kv.split_once('=')).filter_map(|(k, v)| (k == "token").then_some(v));
    Creds { bearer, cookie: Given::of(cookies, tok), query: Given::of(query, tok) }
}

/// Access control (optional token, Host check) and security headers for every response.
/// A locked server (bad token file at start) answers as a server with a token that nobody has.
pub(crate) async fn guard(State(st): State<AppState>, mut req: Request, next: Next) -> Response {
    let peer = req.extensions().get::<ConnectInfo<std::net::SocketAddr>>().map_or(std::net::Ipv4Addr::UNSPECIFIED.into(), |c| c.0.ip());
    req.extensions_mut().insert(Peer(peer));
    let tok = match st.tokens.access() {
        Access::Open => {
            if let Some(r) = host_refused(req.headers()) {
                return r;
            }
            req.extensions_mut().insert(Authed(true));
            return secured(next.run(req).await, None);
        }
        Access::Token(t) => Some(t),
        Access::Locked => None,
    };
    let path = req.uri().path();
    let read_only = matches!(*req.method(), Method::GET | Method::HEAD);
    let c = creds(&req, tok.as_deref().map(str::as_bytes));
    if public_path(path) {
        // The owner may approve a browser there: the handler needs to know who asks.
        req.extensions_mut().insert(Authed(c.bearer || c.cookie == Given::Right));
        return secured(next.run(req).await, None);
    }
    let locked = tok.is_none();
    if let (true, Some(tok)) = (c.bearer || c.cookie == Given::Right || c.query == Given::Right, tok) {
        if c.query == Given::Right && read_only && !app_resource(path) {
            // The token leaves the URL: the browser keeps the cookie and loads the same page.
            let target = signin::local_target(path, req.uri().query());
            return secured(signin::signed_in(&target, &tok), None);
        }
        let cookie = (c.query == Given::Right && c.cookie != Given::Right).then_some(&*tok);
        req.extensions_mut().insert(Authed(true));
        return secured(next.run(req).await, cookie);
    }
    if st.open_view && read_only {
        if let Some(r) = host_refused(req.headers()) {
            return r;
        }
        req.extensions_mut().insert(Authed(false));
        return secured(next.run(req).await, None);
    }
    if read_only && !app_resource(path) {
        // Locked: the file on the device is bad; the token of the person is not to blame.
        let problem = if locked { signin::Problem::BadFile } else { signin::Problem::from_given(c.query, c.cookie) };
        let next = signin::local_target(path, req.uri().query());
        let view =
            crate::pairing_routes::View { query: req.uri().query(), next: &next, problem, alert: None, status: StatusCode::UNAUTHORIZED };
        let page = crate::pairing_routes::signin_page(&st, req.headers(), peer, &view);
        return secured(page, None);
    }
    secured((StatusCode::UNAUTHORIZED, "token required: open the UI in a browser to sign in").into_response(), None)
}

/// The `Set-Cookie` value that keeps the token in this browser for [`COOKIE_MAX_AGE_S`].
/// `SameSite=Lax`, not `Strict`: a link from another app (`/?token=`) answers a redirect, and
/// with `Strict` the browser would not send the new cookie on it. Every control request is a
/// POST with a JSON body and a same-origin check, so Lax keeps CSRF closed.
pub(crate) fn token_cookie(tok: &str) -> Option<HeaderValue> {
    HeaderValue::from_str(&format!("{TOKEN_COOKIE}={tok}; Max-Age={COOKIE_MAX_AGE_S}; Path=/; HttpOnly; SameSite=Lax")).ok()
}

pub(crate) fn secured(mut r: Response, set_cookie: Option<&str>) -> Response {
    let h = r.headers_mut();
    h.entry(header::CONTENT_SECURITY_POLICY).or_insert(HeaderValue::from_static(APP_CSP));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    if let Some(v) = set_cookie.and_then(token_cookie) {
        h.insert(header::SET_COOKIE, v);
    }
    r
}
