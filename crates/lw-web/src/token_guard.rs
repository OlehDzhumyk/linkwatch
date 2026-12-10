//! The count of wrong tokens per peer (release security review should 1): after
//! [`WRONG_TOKEN_MAX`] wrong tokens in [`WRONG_TOKEN_WINDOW_S`] a peer waits until its window ends.
//! The count is per peer only, so a stranger can never lock the owner out of another device.
//! No token value and no guess is kept or logged: only a keyed hash of the last wrong value.

use crate::limits::{WRONG_TOKEN_MAX, WRONG_TOKEN_PEERS, WRONG_TOKEN_WINDOW_S};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::net::{IpAddr, Ipv6Addr};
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
/// its /64, because a host picks any address of its prefix.
fn peer_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from(v6.to_bits() & !u128::from(u64::MAX))),
        v4 => v4,
    }
}

impl TokenGuard {
    pub(crate) fn new() -> Self {
        Self { epoch: std::time::Instant::now(), keys: Default::default(), peers: Mutex::default() }
    }

    /// The time since the server start: the clock of the windows.
    pub(crate) fn now(&self) -> Duration {
        self.epoch.elapsed()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<IpAddr, Entry>> {
        self.peers.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Seconds until `ip` may give a token again; None when it may now.
    pub(crate) fn wait_at(&self, ip: IpAddr, now: Duration) -> Option<u64> {
        let peers = self.lock();
        let e = peers.get(&peer_key(ip)).filter(|e| e.waits(now))?;
        let left = (e.start + WINDOW).saturating_sub(now);
        Some(left.as_secs() + u64::from(left.subsec_nanos() > 0))
    }

    /// Counts one wrong token `value` of `ip`. The same value as the last wrong one of this peer
    /// (an old cookie, a reload) is not counted again. True when this try reached the limit: the
    /// one moment of the window to write the log line.
    pub(crate) fn wrong_at(&self, ip: IpAddr, value: &[u8], now: Duration) -> bool {
        let hash = self.keys.hash_one(value);
        let key = peer_key(ip);
        let mut peers = self.lock();
        if !peers.contains_key(&key) && peers.len() >= WRONG_TOKEN_PEERS {
            make_room(&mut peers, now);
        }
        let e = peers.entry(key).or_insert(Entry { start: now, wrong: 0, last: hash ^ 1 });
        if now >= e.start + WINDOW {
            *e = Entry { start: now, wrong: 0, last: hash ^ 1 };
        }
        if e.last == hash || e.wrong >= WRONG_TOKEN_MAX {
            return false;
        }
        e.last = hash;
        e.wrong += 1;
        e.wrong == WRONG_TOKEN_MAX
    }

    /// [`Self::wrong_at`] now, with the one `warn` line of the window: the peer and the counts,
    /// never a value.
    pub(crate) fn wrong(&self, ip: IpAddr, value: &[u8]) {
        if self.wrong_at(ip, value, self.now()) {
            tracing::warn!(
                "web: {WRONG_TOKEN_MAX} wrong tokens from {} in {WRONG_TOKEN_WINDOW_S} s; it gets 429 until its window ends",
                peer_key(ip)
            );
        }
    }

    /// The number of peers in the table.
    #[cfg(test)]
    pub(crate) fn peers(&self) -> usize {
        self.lock().len()
    }
}

/// Frees one place of a full table: the entries whose window ended go; else the oldest entry that
/// does not wait; else the oldest entry.
fn make_room(peers: &mut HashMap<IpAddr, Entry>, now: Duration) {
    peers.retain(|_, e| now < e.start + WINDOW);
    if peers.len() < WRONG_TOKEN_PEERS {
        return;
    }
    let oldest = |waiting: bool| peers.iter().filter(|(_, e)| e.waits(now) == waiting).min_by_key(|(_, e)| e.start).map(|(k, _)| *k);
    if let Some(k) = oldest(false).or_else(|| oldest(true)) {
        peers.remove(&k);
    }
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
