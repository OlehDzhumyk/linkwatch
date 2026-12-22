//! Who asks, beside the [`Role`](crate::Role) (docs/design/home-mode.md §2, §3): the way in, the key
//! and whether the request comes from the measuring host itself.
//!
//! State table 1 (tasks 0566, 0567): the credential and the place. "Host peer" is one row for four
//! cases: loopback and the own address of the connection, each also IPv4-mapped (`listen = "[::]"`).
//! "Far" is any other address, IPv4-mapped too. A proxy on the host is a host peer.
//!
//! | credential | from a host peer | from far |
//! |---|---|---|
//! | Bearer | **host request**, and the only one that makes a sign-in link | rights of a `full` key |
//! | `host` key | **host request** | nobody |
//! | `full` key | `full` key: no host right | `full` key |
//! | `?token=` of an API path | rights of a `full` key | rights of a `full` key |
//! | old cookie | rights of a `full` key | rights of a `full` key |
//! | `view` key | `view` key | `view` key |
//! | none, or a wrong one | nobody; `/open` with the code of the link gives a `host` key | nobody; `/open` answers 403 and the link stays |
//!
//! A browser with a `full` key, or with a `host` key on the host, has the row of its key also when the
//! request gives a Bearer or a `?token=`: that token is not compared (task 0603, `token_guard`).
//!
//! While home mode gives full access to everyone (task 0576, [`everyone`](crate::everyone)), the last two
//! rows, an old cookie and a wrong one get **everyone** from far, if the rules E1-E7 hold for the request.
//! No cookie is compared then: else the answer would tell a right owner token without a limit.
//!
//! State table 2: what each may do.
//!
//! | route | host request | `full` key and its equals | `view` key | nobody |
//! |---|---|---|---|---|
//! | read the UI | yes | yes | masked | 401 |
//! | POST that controls | yes | yes | 403 | 401 |
//! | approve a browser with full access | yes | 403 | 403 | 401 |
//! | approve a browser for view only | yes | yes, old cookie 403 | 403 | 401 |
//! | list the waiting browsers | Bearer: with codes; `host` key: with ids, no code | with ids, no code | 403 | 401 |
//! | match a typed code, reject a waiting browser (task 0568) | yes | yes, also an old cookie | 403 | 401 |
//! | list the keys | yes | yes | 403 | 401 |
//! | revoke a view key | yes | yes | 403 | 401 |
//! | revoke its own key | yes | yes | 403 | 401 |
//! | revoke another `full` or a `host` key | yes | 403 | 403 | 401 |
//! | revoke all, end old sign-ins | yes | 403 | 403 | 401 |
//! | make a sign-in link | Bearer only, `host` key 403 | 403 | 403 | 401 |
//!
//! | route | everyone, without a key (task 0576) |
//! |---|---|
//! | read the UI, POST that controls | yes, unmasked; its live streams use the places of a guest |
//! | probe of the router (`/api/router/probe`) | only the router of the home path, else 403 |
//! | `/pair`, `/api/pair*`, `/api/credentials*`, a sign-in link | 403 from the guard, and from each handler too |
//! | a new measurement with an undo, its cancel | yes, as each owner; the rules hold again after the 5 s |
//! | home mode off, "everyone" off | yes |
//! | home mode on, a new router, decline, "everyone" on | 403 |
//! | a cookie, a key, a renewal of the `view` key beside it | never |
//!
//! State table 3: a request that is not GET or HEAD, by a cookie (the guard asks, for every route).
//!
//! | `Origin` | cookie | Bearer |
//! |---|---|---|
//! | this host with its port | goes on | goes on |
//! | none | 403 | goes on |
//! | another port of this host name, another host | 403 | 403 |
//! | `null` | 403; goes on with `Sec-Fetch-Site: same-origin` | the same |
//!
//! State table 4: old cookies.
//!
//! | cookie with the owner token | `GET /`, `GET /pair` | other route | approval |
//! |---|---|---|---|
//! | no date yet, before the date, or clock not synced | own key | rights of a `full` key, no new key | 403 |
//! | the same, key list full, or [`OLD_COOKIE_KEYS_MAX`](crate::limits::OLD_COOKIE_KEYS_MAX) keys from old cookies | works on, no key | the same | 403 |
//! | after the date (clock synced) | sign-in page | 401 | 401 |
//! | ended by the host, or a bad key file | sign-in page | 401 | 401 |
//!
//! State table 5 (task 0571): home mode. "Not home" is `away`, `router_changed` or `unknown`. A right that has
//! no row here does not depend on home mode. The equals of a `full` key are those of table 1.
//!
//! | route | home mode | host request | `full` key and its equals | `view` key | nobody, also with `view = "open"` |
//! |---|---|---|---|---|---|
//! | `GET /api/home`: the state | each | yes | yes | yes | 401 |
//! | its Wi-Fi names, addresses, MACs and offer | each | yes | yes | no | 401 |
//! | turn on, confirm a new router, decline the offer | each | yes; 409 when the network changed or cannot be a home | 403 | 403 | 401 |
//! | turn off | each | yes | yes | 403 | 401 |
//! | "everyone" on | `home`, not home | yes; 409 when the saved home changed | 403 | 403 | 401 |
//! | the same | off | 409 | 403 | 403 | 401 |
//! | "everyone" off | each | yes | yes | 403 | 401 |
//! | `GET /api/control`: undo or dialog, the switch that waits (task 0573) | each | yes | yes | no | no |
//! | a new measurement with `undo` | `home` | after 5 s | after 5 s | 403 | 401 |
//! | the same | off, not home | 409: the page asks first | 409 | 403 | 401 |
//! | cancel it | each | yes | yes | 403 | 401 |
//! | approve a browser for view only | off, `home` | yes | yes, old cookie 403 | 403 | 401 |
//! | the same | not home | yes | 403 | 403 | 401 |
//! | the first request of a day with a key | `home` | the end moves to 90 days from now, with a cookie | the same | the same | – |
//! | the same | off, not home | the end stays | the end stays | the end stays | – |
//!
//! The state of a host request is the best one of all paths, else that of the path of its connection
//! (`lw_core::home_network`). A Bearer or an old cookie has no key, so nothing of it is renewed. A server
//! without an owner token (open, locked) has no home mode: `/api/home` gives 403, or 401 when it is locked.

use crate::AppState;
use crate::guests::Clock;
use crate::token::Access;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

/// The own address and port of the connection (`serve`); absent when it is not known.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LocalAddr(pub(crate) SocketAddr);

/// The two ends of the TCP connection of a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ends {
    pub(crate) peer: SocketAddr,
    pub(crate) local: SocketAddr,
}

/// The way in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// The key of this browser.
    Key,
    /// A cookie with the owner token, from before task 0566.
    OldCookie,
    /// The owner token as Bearer, or as `?token=` of an API path (never a host request).
    Bearer,
    /// No key: home mode gives full access to everyone on the home network. An open live stream asks for
    /// this connection again.
    Everyone(Ends),
}

/// The guard adds it to every request that reaches a handler. The default is nobody.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Caller {
    /// A host request: a host peer with a `host` key or with the owner token as Bearer.
    pub(crate) host: bool,
    /// The hash of the key in the cookie. None with `Bearer`: only a view key can be beside it.
    pub(crate) key: Option<Arc<str>>,
    /// None: no credential, or a server without a token.
    pub(crate) by: Option<By>,
}

impl Caller {
    pub(crate) fn old_cookie(&self) -> bool {
        self.by == Some(By::OldCookie)
    }

    /// A command that root ran on the host: the owner token as Bearer from a host peer. The only
    /// caller that gets pairing codes in an answer.
    pub(crate) fn host_command(&self) -> bool {
        self.host && self.by == Some(By::Bearer)
    }

    /// The caller comes by a cookie, so any page in its browser can make it send a request.
    pub(crate) fn by_cookie(&self) -> bool {
        matches!(self.by, Some(By::Key | By::OldCookie))
    }

    /// In without a key, so without a right over keys and pairing (home-mode.md §3). Each handler of these
    /// asks for it, beside the guard.
    pub(crate) fn keyless(&self) -> bool {
        matches!(self.by, Some(By::Everyone(_)))
    }

    /// The key that an approval of this caller depends on, a `host` key too: a revoke before the claim
    /// ends the approval. None for Bearer.
    pub(crate) fn approver(&self) -> Option<Arc<str>> {
        self.key.clone().filter(|_| self.by == Some(By::Key))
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

/// Whether the way in of `caller` counts with the owner token `owner`: its key or its old cookie. A Bearer is the
/// token itself, so the caller of this function compares the token.
fn counts(st: &AppState, caller: &Caller, owner: &str) -> bool {
    match (caller.by, &caller.key) {
        (Some(By::Key), Some(hash)) => st.guests.holds(owner, hash, &clock(st)),
        (Some(By::OldCookie), _) => st.guests.old_cookie_counts(&clock(st)),
        (Some(By::Bearer), _) => true,
        _ => false,
    }
}

/// Whether the way in of a request that was let in counts now (the end of the wait of a switch, `api/undo`).
pub(crate) async fn still_in(st: &AppState, caller: &Caller) -> bool {
    if let Some(By::Everyone(ends)) = caller.by {
        return crate::everyone::still_in(st, ends).await;
    }
    matches!(st.tokens.access(), Access::Token(owner) if counts(st, caller, &owner))
}

/// Completes when the way in of an open live stream no longer counts: the key was revoked or ended,
/// the old cookies ended, an old cookie became a key, the owner token changed, or home mode no longer lets
/// everyone in here. Never for a Bearer and for a reader without a credential. One look per
/// [`LIVE_TOKEN_CHECK`](crate::limits::LIVE_TOKEN_CHECK).
pub(crate) async fn signed_out(st: AppState, caller: Caller) {
    if let Some(By::Everyone(ends)) = caller.by {
        return crate::everyone::ended(&st, ends).await;
    }
    let changed = st.guests.old_cookies_changed();
    let holds = |owner: &str| {
        let same = !caller.old_cookie() || st.guests.old_cookies_changed() == changed;
        same && counts(&st, &caller, owner)
    };
    if !caller.by_cookie() {
        return std::future::pending().await;
    }
    loop {
        tokio::time::sleep(crate::limits::LIVE_TOKEN_CHECK).await;
        if !matches!(st.tokens.access(), Access::Token(owner) if holds(&owner)) {
            return;
        }
    }
}
