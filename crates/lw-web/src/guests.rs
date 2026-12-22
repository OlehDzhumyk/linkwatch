//! The keys of the browsers (docs/design/home-mode.md §4, ADR 0021; before task 0566 only guests:
//! docs/design/web-pairing.md §8). The binary gives the file reader and writer (`lw_config::guests`;
//! this crate does not import it). The holder reads the file again when its stamp changes, as the
//! token file. A key counts only while the file names the current owner token, so a new owner token
//! ends every key, also when the service was stopped. Only SHA-256 hashes are kept; no secret is
//! stored or logged. This file reads the list; `change` changes it.
//!
//! What a file does (a bad or lost file never gives more than a good one):
//!
//! | file | keys | cookie with the owner token |
//! |---|---|---|
//! | none | none | counts (no version with keys has written yet) |
//! | good, of this owner token | each key that has not ended | until `old_cookie_until`, never after `old_cookies_ended` |
//! | good, of another owner token | none | as above: an end stays an end |
//! | bad | none | no: the file could have said that they ended |

mod change;

pub(crate) use change::Which;

use crate::token::{Stamp, stamp};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What a key of the file may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum KeyKind {
    Host,
    Full,
    View,
}

/// One key, as the file holds it (`lw_config::guests::Guest` describes the fields).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestEntry {
    pub name: String,
    pub kind: KeyKind,
    pub secret_sha256: String,
    pub created: String,
    pub expires: String,
    pub last_used: Option<String>,
    pub made_by: String,
    pub label: Option<String>,
    pub approved_by: Option<String>,
}

/// The wall clock, and whether the host says that it is synced (`HostSample.clock_synced`). An
/// unknown state is not synced: a host without a clock battery can start in a wrong year.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clock {
    pub(crate) now: chrono::DateTime<chrono::Utc>,
    pub(crate) synced: bool,
}

impl Clock {
    /// The time in the form of the file. Texts of this form sort as their times.
    fn text(&self) -> String {
        self.now.format("%Y-%m-%dT%H:%M:%SZ").to_string()
    }

    /// The end of a life that starts now: a key lives as long as its cookie.
    fn life_end(&self) -> String {
        Self { now: self.now + Duration::from_secs(crate::access::COOKIE_MAX_AGE_S), ..*self }.text()
    }

    fn day(&self) -> String {
        self.now.format("%Y-%m-%d").to_string()
    }
}

impl GuestEntry {
    /// A new key. With a clock that is not synced its end date waits ([`Self::undated`]).
    pub(crate) fn new(name: &str, kind: KeyKind, secret_sha256: String, clock: &Clock, made_by: &str) -> Self {
        Self {
            name: name.into(),
            kind,
            secret_sha256,
            created: clock.text(),
            expires: if clock.synced { clock.life_end() } else { clock.text() },
            last_used: None,
            made_by: made_by.into(),
            label: None,
            approved_by: None,
        }
    }

    /// The key has no end date yet (`expires` equals `created`): it was made, or imported from a
    /// version 1 file, without a synced clock. Its life starts at the first look with one.
    pub(crate) fn undated(&self) -> bool {
        self.expires == self.created
    }

    /// Sorts keys by their last use, the oldest first: the day of the last use, else the day when the
    /// key was made. On one day a key that was never used comes first, then the older one.
    fn last_use(&self) -> (&str, bool, &str) {
        let made = self.created.get(..10).unwrap_or(&self.created);
        (self.last_used.as_deref().unwrap_or(made), self.last_used.is_some(), &self.created)
    }

    /// A life that starts now ends on a later day: the key was not renewed today. A clock that went back
    /// makes no life shorter.
    fn renews(&self, clock: &Clock) -> bool {
        self.expires.get(..10) < clock.life_end().get(..10)
    }

    /// The end date is over. Never while the clock is not synced.
    fn ended(&self, clock: &Clock) -> bool {
        clock.synced && !self.undated() && self.expires <= clock.text()
    }
}

/// The key list and the owner it was written for (first 16 hex of the SHA-256 of the owner token).
/// An old cookie holds the owner token itself; no new cookie does (task 0566).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuestList {
    pub owner: String,
    pub old_cookie_until: Option<String>,
    pub old_cookies_ended: bool,
    pub entries: Vec<GuestEntry>,
}

/// What the file holds, from the reader of the binary.
pub enum GuestsRead {
    Missing,
    Good(GuestList),
    /// Why the file gives no guest. Never holds a value from the file.
    Bad(String),
}

/// The guests file of a server and the functions of the binary that read, write and check it.
#[derive(Clone)]
pub struct GuestsStore {
    pub path: PathBuf,
    /// Least time between two looks at the file (`limits::TOKEN_FILE_RECHECK_S`; 0 in tests).
    pub recheck: Duration,
    pub read: fn(&Path) -> GuestsRead,
    /// Writes atomically; refuses a list that breaks a rule of `check`.
    pub write: fn(&Path, &GuestList) -> Result<(), String>,
    /// The rules of a list (count, unique names, name syntax): asked before an approval.
    pub check: fn(&GuestList) -> Result<(), String>,
}

/// Why a key cannot be added or revoked.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum GuestError {
    /// This server has no guests file (tests, or a process without a data directory).
    Unavailable,
    /// The file is not valid: only `web revoke --all` repairs it.
    BadFile,
    /// The new list breaks a rule (too many keys, a used name, a bad name).
    Refused(String),
    NotFound,
    /// Too many keys came from old cookies ([`crate::limits::OLD_COOKIE_KEYS_MAX`]).
    OldCookieKeys,
    /// The key of the browser that approved this one is no longer in the list at the claim: revoked,
    /// ended, replaced by a new sign-in link in that browser, or pushed out by a 5th `host` key.
    NoApprover,
    /// This caller has no right to this revoke (home-mode.md §3).
    Forbidden(&'static str),
    Write(String),
}

impl GuestError {
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Unavailable => "keys of browsers are not available in this process".into(),
            Self::BadFile => "the guests file is not valid: sudo linkwatch web revoke --all".into(),
            Self::Refused(why) => format!("cannot add the browser: {why}"),
            Self::NotFound => "no device with this name".into(),
            Self::OldCookieKeys => "too many devices moved from an older sign-in: end one that you do not use".into(),
            Self::NoApprover => "the device that approved this browser is no longer signed in".into(),
            Self::Forbidden(why) => (*why).into(),
            Self::Write(why) => why.clone(),
        }
    }
}

/// The first 16 hex characters of the SHA-256 of the owner token (the `owner` of the file). The binary gives
/// it to `linkwatch check` too.
pub fn owner_fingerprint(owner: &str) -> String {
    let mut h = hash_hex(owner);
    h.truncate(16);
    h
}

/// The SHA-256 of a secret, 64 lower-case hex characters.
pub(crate) fn hash_hex(secret: &str) -> String {
    Sha256::digest(secret.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

enum Listed {
    Missing,
    Good(GuestList),
    Bad,
}

struct State {
    checked: Option<Instant>,
    stamp: Option<Stamp>,
    read_once: bool,
    listed: Listed,
}

/// The keys of a server.
pub(crate) struct Guests {
    store: Option<GuestsStore>,
    state: Mutex<State>,
    /// How many old cookies this process changed to a key ([`Self::old_cookies_changed`]).
    changed: AtomicU64,
}

impl Guests {
    pub(crate) fn new(store: Option<GuestsStore>) -> Self {
        let state = Mutex::new(State { checked: None, stamp: None, read_once: false, listed: Listed::Missing });
        Self { store, state, changed: AtomicU64::new(0) }
    }

    /// Runs `f` on the list of now; reads the file when its stamp changed (at most once per recheck).
    fn with<T>(&self, f: impl FnOnce(&GuestsStore, &mut State) -> T) -> Option<T> {
        let store = self.store.as_ref()?;
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if s.checked.is_none_or(|t| t.elapsed() >= store.recheck) {
            s.refresh(store);
        }
        Some(f(store, &mut s))
    }

    /// The entries of every kind for `owner`: none when the file names another owner or is bad.
    fn valid<'a>(listed: &'a Listed, owner: &str) -> &'a [GuestEntry] {
        match listed {
            Listed::Good(l) if crate::access::eq_const(l.owner.as_bytes(), owner_fingerprint(owner).as_bytes()) => &l.entries,
            _ => &[],
        }
    }

    /// The hash and the kind of the first cookie value that is a key of `owner`, or None. The caller
    /// decides where a `host` key counts.
    pub(crate) fn find<'v>(&self, owner: &str, values: impl Iterator<Item = &'v str>, clock: &Clock) -> Option<(String, KeyKind)> {
        let hashes: Vec<String> = values.map(hash_hex).collect();
        if hashes.is_empty() {
            return None;
        }
        self.with(|_, s| {
            let entries = Self::valid(&s.listed, owner);
            // Every entry is compared, so the time does not tell which one matched.
            let entry = |h: &String| {
                entries
                    .iter()
                    .fold(None, |hit, e| if crate::access::eq_const(e.secret_sha256.as_bytes(), h.as_bytes()) { Some(e) } else { hit })
            };
            hashes.iter().filter_map(|h| Some((h, entry(h)?))).find(|(_, e)| !e.ended(clock)).map(|(h, e)| (h.clone(), e.kind))
        })
        .flatten()
    }

    /// Whether the key with this hash still counts for `owner` (an open live stream asks).
    pub(crate) fn holds(&self, owner: &str, hash: &str, clock: &Clock) -> bool {
        self.with(|_, s| Self::valid(&s.listed, owner).iter().any(|e| e.secret_sha256 == hash && !e.ended(clock))).unwrap_or(false)
    }

    /// Whether a cookie with the owner token still counts (the table at the top).
    pub(crate) fn old_cookie_counts(&self, clock: &Clock) -> bool {
        let counts = |l: &GuestList| {
            let over = |until: &String| clock.synced && *until <= clock.text();
            !l.old_cookies_ended && !l.old_cookie_until.as_ref().is_some_and(over)
        };
        self.with(|_, s| match &s.listed {
            Listed::Missing => true,
            Listed::Good(l) => counts(l),
            Listed::Bad => false,
        })
        .unwrap_or(true)
    }

    /// How many old cookies became a key. A live stream with an old cookie ends when this changes:
    /// its browser may have a key now, and the revoke of that key must reach every stream of it.
    pub(crate) fn old_cookies_changed(&self) -> u64 {
        self.changed.load(Ordering::Relaxed)
    }

    pub(crate) fn count_old_cookie_change(&self) {
        self.changed.fetch_add(1, Ordering::Relaxed);
    }

    /// The keys of `owner` that have not ended, oldest first.
    pub(crate) fn list(&self, owner: &str, clock: &Clock) -> Result<Vec<GuestEntry>, GuestError> {
        self.with(|_, s| match &s.listed {
            Listed::Missing => Ok(Vec::new()),
            l => change::base(l, owner, clock).map(|l| l.entries),
        })
        .unwrap_or(Ok(Vec::new()))
    }
}

impl State {
    /// Reads the file when it changed. One log line per change; no hash or secret is logged.
    fn refresh(&mut self, store: &GuestsStore) {
        self.checked = Some(Instant::now());
        let stamp = stamp(&store.path);
        if self.read_once && stamp == self.stamp {
            return;
        }
        self.read_once = true;
        self.stamp = stamp;
        self.listed = match (store.read)(&store.path) {
            GuestsRead::Missing => Listed::Missing,
            GuestsRead::Good(l) => Listed::Good(l),
            GuestsRead::Bad(why) => {
                tracing::warn!(
                    "web: guests file not valid ({why}); no browser is signed in, the owner token still works on this host; run `linkwatch check`"
                );
                Listed::Bad
            }
        };
    }

    fn save(&mut self, store: &GuestsStore, list: GuestList) -> Result<(), GuestError> {
        (store.write)(&store.path, &list).map_err(GuestError::Write)?;
        self.stamp = stamp(&store.path);
        self.read_once = true;
        self.listed = Listed::Good(list);
        Ok(())
    }
}
