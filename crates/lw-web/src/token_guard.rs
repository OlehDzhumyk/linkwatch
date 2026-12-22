//! The count of wrong tokens per peer (release security review should 1): after
//! [`WRONG_TOKEN_MAX`] wrong tokens in [`WRONG_TOKEN_WINDOW_S`] a peer waits until its window ends.
//! The count is per peer address only (IPv6: the full address), so a stranger can never lock the
//! owner out of a device with another address. Known cost: docs/design/web-token.md §6.
//!
//! What a request gets (tasks 0568, 0596, 0603). "Own key": a `full` key, or a `host` key from a host
//! peer. "No key" is also a key that ended or was revoked, a `host` key from another device, and each
//! other cookie value. "Token": the values of `Authorization: Bearer` and of `?token=` together. The
//! same value two or more times is one value. "Page": the sign-in page, or 401 on a path of the app.
//!
//! | the cookie | the token | compared | counted | the address is free | the address waits |
//! |---|---|---|---|---|---|
//! | own key | none | - | no | rights of the key | the same |
//! | own key | right, wrong, or two different values | no | no | rights of the key; a page drops `?token=` | the same |
//! | `view` key | none | - | no | view | the same |
//! | `view` key | right | yes | no | owner | 429 |
//! | `view` key | wrong | yes | yes | view | 429 |
//! | `view` key | two different values | no | yes | view | 429 |
//! | no key | right | yes | no | owner | 429 |
//! | no key | wrong | yes | yes | page | 429 |
//! | no key | two different values | no | yes | page | 429 |
//! | none | none | - | no | page | the same |
//! | old cookie with the owner token | none | yes | no | rights of a `full` key | 429 |
//! | another value | none | yes | yes | page | 429 |
//! | any of these | in the form of `POST /signin` | yes | a wrong one | sign-in, or the page | 429 |
//!
//! The last three rows are for a cookie where it counts (`access::cookie_counts`); on the sign-in page and
//! its files a cookie is not compared and not counted.
//!
//! Reasons:
//!
//! * A key has 130 random bits, so no guess finds it. A client of the same proxy must not sign the owner
//!   out, so a key goes on in the wait.
//! * A token beside an own key gives nothing that the key does not give, except the host right of a Bearer.
//!   So it is not compared: the answer is the same for a right and a wrong one, and nobody can test
//!   tokens with it. It is not counted, so a proxy that adds its own Bearer does not lock its browsers
//!   out (task 0603). The commands on this computer send no cookie, so their Bearer is compared.
//! * A `view` key has no owner right, and its person may sign in with the token. So the token is compared,
//!   and the answer shows if it is right. That is no free test: it counts and waits as without a key.
//! * A right token in the wait gets 429 too: a right one that passes shows a guess loop which one is
//!   right, and a `[web] token` can be short.
//!
//! The count is per request, so a request tests one owner token at most (`access::creds`; the form:
//! `signin::submit`). The same wrong value as the last one of this address is not counted again: it tests
//! nothing new. The look at the limit and the count are one step ([`TokenGuard::check_at`]), so parallel
//! requests get no more tries: exactly [`WRONG_TOKEN_MAX`] in one window.
//!
//! So the right owner token as Bearer waits too. The commands on this computer do not need an
//! exception: they connect from an address of 127.0.0.0/8 that they draw for each connection
//! (`cli::web_approve::own_source`), and nobody sent wrong tokens from it.
//!
//! No token value and no guess is kept or logged: only a keyed hash of the last wrong value.

use crate::limits::{WRONG_TOKEN_MAX, WRONG_TOKEN_PEERS, WRONG_TOKEN_WINDOW_S};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::Duration;

const WINDOW: Duration = Duration::from_secs(WRONG_TOKEN_WINDOW_S);

/// The wrong tries of one peer in its window.
struct Entry {
    /// Start of the window (time since the server start).
    start: Duration,
    wrong: u32,
    /// The keyed hash of the last wrong value: the same value again is not counted.
    last: u64,
}

impl Entry {
    fn waits(&self, now: Duration) -> bool {
        self.wrong >= WRONG_TOKEN_MAX && now < self.start + WINDOW
    }
}

/// The wrong-token counts of the server. Memory only.
pub(crate) struct TokenGuard {
    epoch: std::time::Instant,
    /// Random key of the value hash, new per process.
    keys: std::collections::hash_map::RandomState,
    peers: Mutex<HashMap<IpAddr, Entry>>,
}

/// The key of a peer: an IPv4-mapped IPv6 address is its IPv4 address; an IPv6 address counts by
/// the full address. Not by its /64: a home LAN is one /64, and one device of it could lock out
/// every other (task 0493 r1 f2). A peer that takes a new address for each 9 wrong tokens is not
/// bounded (0493 r2 f1): no address reaches the limit. The defence is the token length (130 random
/// bits, docs/design/web-token.md §6), not this count.
fn peer_key(ip: IpAddr) -> IpAddr {
    ip.to_canonical()
}

impl TokenGuard {
    pub(crate) fn new() -> Self {
        Self { epoch: std::time::Instant::now(), keys: Default::default(), peers: Mutex::default() }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<IpAddr, Entry>> {
        self.peers.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The one step for a request of `ip` that gives a token: the look at the limit and the count.
    /// `wrong`: the value, when it is wrong; None for a right one. `Err(wait)`: `ip` waits, so this
    /// request gets 429 also with a right token. One lock holds both parts: of many requests that are
    /// compared at the same time, only [`WRONG_TOKEN_MAX`] wrong ones get an answer, and no right one
    /// after them (task 0603).
    ///
    /// The same value as the last wrong one of this peer (an old cookie, a reload) is not counted again.
    /// `Ok(true)` when this try reached the limit: the one moment of the window to write the log line.
    /// `Err(wait)` also when the table is full of waiting peers and `ip` is new with a wrong value: no
    /// entry is dropped, so this try waits too (task 0493 r1 f4).
    pub(crate) fn check_at(&self, ip: IpAddr, wrong: Option<&[u8]>, now: Duration) -> Result<bool, u64> {
        let key = peer_key(ip);
        let mut peers = self.lock();
        if let Some(e) = peers.get(&key).filter(|e| e.waits(now)) {
            return Err(secs_left(e.start + WINDOW, now));
        }
        let Some(value) = wrong else { return Ok(false) };
        let hash = self.keys.hash_one(value);
        if !peers.contains_key(&key) && peers.len() >= WRONG_TOKEN_PEERS {
            make_room(&mut peers, now)?;
        }
        let e = peers.entry(key).or_insert(Entry { start: now, wrong: 0, last: hash ^ 1 });
        if now >= e.start + WINDOW {
            *e = Entry { start: now, wrong: 0, last: hash ^ 1 };
        }
        if e.last == hash {
            return Ok(false);
        }
        e.last = hash;
        e.wrong += 1;
        Ok(e.wrong == WRONG_TOKEN_MAX)
    }

    /// [`Self::check_at`] now, with the one `warn` line of the window: the counts, never a value;
    /// the peer at DEBUG. Some(wait) when this request must get 429 now.
    pub(crate) fn check(&self, ip: IpAddr, wrong: Option<&[u8]>) -> Option<u64> {
        let reached = match self.check_at(ip, wrong, self.epoch.elapsed()) {
            Ok(reached) => reached,
            Err(wait) => return Some(wait),
        };
        if reached {
            // The address goes to DEBUG only: the journal goes into public bug reports (task 0552).
            tracing::warn!(
                "web: {WRONG_TOKEN_MAX} wrong tokens from one peer in {WRONG_TOKEN_WINDOW_S} s; it gets 429 until its window ends"
            );
            tracing::debug!(peer = %peer_key(ip), "web: the peer of the wrong tokens");
        }
        None
    }

    /// The number of peers in the table.
    #[cfg(test)]
    pub(crate) fn peers(&self) -> usize {
        self.lock().len()
    }
}

/// Whole seconds from `now` to `end`, rounded up.
fn secs_left(end: Duration, now: Duration) -> u64 {
    let left = end.saturating_sub(now);
    left.as_secs() + u64::from(left.subsec_nanos() > 0)
}

/// Frees one place of a full table: the entries whose window ended go; else the oldest entry that
/// does not wait. A waiting entry never goes: `Err` gives the seconds until the first window ends.
fn make_room(peers: &mut HashMap<IpAddr, Entry>, now: Duration) -> Result<(), u64> {
    peers.retain(|_, e| now < e.start + WINDOW);
    if peers.len() < WRONG_TOKEN_PEERS {
        return Ok(());
    }
    let oldest = peers.iter().filter(|(_, e)| !e.waits(now)).min_by_key(|(_, e)| e.start).map(|(k, _)| *k);
    if let Some(k) = oldest {
        peers.remove(&k);
        return Ok(());
    }
    let first_end = peers.values().map(|e| e.start + WINDOW).min().unwrap_or(now);
    Err(secs_left(first_end, now).max(1))
}

/// The answer to a peer that waits: 429 with `Retry-After`, and no value of the request.
pub(crate) fn too_many(wait: u64) -> Response {
    let mut r = (StatusCode::TOO_MANY_REQUESTS, format!("too many wrong tokens: wait {wait} s")).into_response();
    if let Ok(v) = HeaderValue::from_str(&wait.to_string()) {
        r.headers_mut().insert(header::RETRY_AFTER, v);
    }
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}
