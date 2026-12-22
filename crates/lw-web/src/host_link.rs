//! The one-time sign-in link of the browser on the measuring computer (task 0567,
//! docs/design/home-mode.md §5): `sudo linkwatch web open` asks for it with the owner token, the
//! browser opens it and gets a `host` key. The link is in memory only, as a hash. No line of the
//! journal holds its code.

use crate::caller::{By, Caller};
use crate::guests::{GuestError, hash_hex, owner_fingerprint};
use crate::host_block::LinkProblem;
use crate::pairing_routes::{View, pair_host, signin_page};
use crate::signin::{self, NoKey, Problem, see_other, signed_in};
use crate::token::Access;
use crate::{AppState, Peer, keys};
use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The page after the sign-in: the devices and their access.
const ACCESS_PAGE: &str = "/#access";
const LIFE: Duration = Duration::from_secs(crate::limits::HOST_LINK_LIFE_S);

/// Two clocks. The monotonic one stands still while the computer sleeps, the wall clock can be set
/// back: a link is as old as the clock that says more.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    pub(crate) mono: Duration,
    pub(crate) wall: Duration,
}

struct Link {
    code_sha256: String,
    /// The fingerprint of the owner token that asked: a new token ends the link.
    owner: String,
    made: Moment,
}

impl Link {
    fn lives(&self, now: Moment) -> bool {
        now.mono.saturating_sub(self.made.mono).max(now.wall.saturating_sub(self.made.wall)) < LIFE
    }
}

/// The one link of a server.
pub(crate) struct HostLink {
    epoch: Instant,
    link: Mutex<Option<Link>>,
}

impl HostLink {
    pub(crate) fn new() -> Self {
        Self { epoch: Instant::now(), link: Mutex::default() }
    }

    pub(crate) fn now(&self) -> Moment {
        Moment { mono: self.epoch.elapsed(), wall: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default() }
    }

    /// A new link for `owner`; gives its code. The link before it ends.
    pub(crate) fn make(&self, now: Moment, owner: &str) -> Result<String, GuestError> {
        let code = keys::new_secret()?;
        let link = Link { code_sha256: hash_hex(&code), owner: owner_fingerprint(owner), made: now };
        *self.link.lock().unwrap_or_else(PoisonError::into_inner) = Some(link);
        Ok(code)
    }

    /// Whether `code` is the link of now. A right code ends the link; a wrong one leaves it.
    pub(crate) fn take(&self, now: Moment, owner: &str, code: &str) -> bool {
        let same = |a: &str, b: &str| crate::access::eq_const(a.as_bytes(), b.as_bytes());
        let mut link = self.link.lock().unwrap_or_else(PoisonError::into_inner);
        link.take_if(|l| !l.lives(now) || l.owner != owner_fingerprint(owner));
        link.take_if(|l| same(&l.code_sha256, &hash_hex(code))).is_some()
    }
}

/// `GET /open?code=`: a browser on this computer with the code of the link gets a `host` key. Any
/// other request gets the sign-in page with the reason, and the link stays.
pub(crate) async fn open(
    State(st): State<AppState>,
    Extension(peer): Extension<Peer>,
    Extension(caller): Extension<Caller>,
    method: Method,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    // A HEAD (a link preview) must not use up the link.
    if method != Method::GET {
        return (StatusCode::OK, [(header::CACHE_CONTROL, "no-store")]).into_response();
    }
    let page = |problem, status| signin_page(&st, &headers, peer, &View { query: uri.query(), next: "/", problem, alert: None, status });
    let tok = match st.tokens.access() {
        Access::Token(t) => t,
        Access::Open => return see_other("/"),
        Access::Locked => return page(Problem::BadFile, StatusCode::FORBIDDEN),
    };
    if !peer.at_host() || !pair_host(&headers).1 {
        return page(Problem::Link(LinkProblem::Elsewhere), StatusCode::FORBIDDEN);
    }
    // A browser that has a `host` key: a used link just opens the page (a browser can load a link
    // twice), and a new link replaces its key.
    let own = caller.key.as_deref().filter(|_| caller.host && caller.by == Some(By::Key));
    let code = signin::query_value(uri.query(), "code").unwrap_or_default();
    if !st.host_link.take(st.host_link.now(), &tok, &code) {
        return if own.is_some() { see_other(ACCESS_PAGE) } else { page(Problem::Link(LinkProblem::Over), StatusCode::FORBIDDEN) };
    }
    match keys::issue_host(&st, &tok, &headers, own) {
        Ok(secret) => {
            tracing::info!("web: a browser on this computer signed in with a link");
            signed_in(ACCESS_PAGE, &secret)
        }
        Err(e) => {
            tracing::warn!("web: a sign-in link gave no key: {}", keys::journal_text(&st, &e));
            NoKey::of(&e).page(&headers, "/")
        }
    }
}
