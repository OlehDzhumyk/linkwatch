//! Who asks, beside the [`Role`](crate::Role) (docs/design/home-mode.md §2, §3): the way in, the key
//! and whether the request comes from the measuring host itself.
//!
//! State table (task 0566). A column is a way in; "host" is a host peer, "far" any other address.
//!
//! | route | Bearer host | `host` key host | `full` key, Bearer far, old cookie | `view` key | none, `host` key far |
//! |---|---|---|---|---|---|
//! | read the UI | yes | yes | yes | masked | 401 |
//! | POST that controls | yes | yes | yes | 403 | 401 |
//! | approve a browser | yes | yes | yes, old cookie 403 | 403 | 401 |
//! | list the keys | yes | yes | yes | 403 | 401 |
//! | revoke a view key | yes | yes | yes | 403 | 401 |
//! | revoke its own key | - | yes | yes | 403 | 401 |
//! | revoke another `full` or a `host` key | yes | yes | 403 | 403 | 401 |
//! | revoke all, end old sign-ins | yes | yes | 403 | 403 | 401 |
//!
//! Full access from a phone stays possible until task 0567.
//!
//! | cookie with the owner token | `GET /`, `GET /pair` | other route | approval |
//! |---|---|---|---|
//! | no date yet, before the date, or clock not synced | own key | rights of a `full` key, no new key | 403 |
//! | the same, key list full | works on, no key | the same | 403 |
//! | after the date (clock synced) | sign-in page | 401 | 401 |
//! | ended by the host, or a bad key file | sign-in page | 401 | 401 |

use crate::AppState;
use crate::guests::Clock;
use crate::token::Access;
use std::net::IpAddr;
use std::sync::Arc;

/// The own address of the connection (`serve`); absent when it is not known.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LocalAddr(pub(crate) IpAddr);

/// The way in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// The key of this browser.
    Key,
    /// A cookie with the owner token, from before task 0566.
    OldCookie,
    /// The owner token as Bearer, or as `?token=` of an API path (never a host request).
    Bearer,
}

/// The guard adds it to every request that reaches a handler. The default is nobody.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Caller {
    /// A host request: a host peer with a `host` key or with the owner token as Bearer.
    pub(crate) host: bool,
    /// The hash of the key in the cookie. With `Bearer` a view key is left out.
    pub(crate) key: Option<Arc<str>>,
    /// None: no credential, or a server without a token.
    pub(crate) by: Option<By>,
}

impl Caller {
    pub(crate) fn old_cookie(&self) -> bool {
        self.by == Some(By::OldCookie)
    }

    /// The key that an approval of this caller depends on: none for the host and for Bearer.
    pub(crate) fn approver(&self) -> Option<Arc<str>> {
        self.key.clone().filter(|_| !self.host && self.by == Some(By::Key))
    }
}

/// Whether a client at `peer` is on this host: its address is loopback or the own address of the
/// connection. With `listen = "[::]"` an IPv4 address comes as `::ffff:a.b.c.d`.
pub(crate) fn host_peer(peer: IpAddr, local: Option<IpAddr>) -> bool {
    let peer = peer.to_canonical();
    peer.is_loopback() || (!peer.is_unspecified() && local.is_some_and(|l| l.to_canonical() == peer))
}

/// The clock of the host samples. No sample yet, or no NTP reading: not synced.
pub(crate) fn clock(st: &AppState) -> Clock {
    let synced = st.live.read(|s| s.host.as_ref().and_then(|h| h.clock_synced)) == Some(true);
    Clock { now: chrono::Utc::now(), synced }
}

/// Completes when the way in of an open live stream no longer counts: the key was revoked or ended,
/// the old cookies ended, an old cookie became a key, or the owner token changed. Never for a
/// stream without a key and without an old cookie. One look per
/// [`LIVE_TOKEN_CHECK`](crate::limits::LIVE_TOKEN_CHECK).
pub(crate) async fn signed_out(st: AppState, caller: Caller) {
    let changed = st.guests.old_cookies_changed();
    let holds = |owner: &str| match (caller.by, &caller.key) {
        (Some(By::Key), Some(hash)) => st.guests.holds(owner, hash, &clock(&st)),
        (Some(By::OldCookie), _) => st.guests.old_cookies_changed() == changed && st.guests.old_cookie_counts(&clock(&st)),
        _ => true,
    };
    if !matches!(caller.by, Some(By::Key | By::OldCookie)) {
        return std::future::pending().await;
    }
    loop {
        tokio::time::sleep(crate::limits::LIVE_TOKEN_CHECK).await;
        if !matches!(st.tokens.access(), Access::Token(owner) if holds(&owner)) {
            return;
        }
    }
}
