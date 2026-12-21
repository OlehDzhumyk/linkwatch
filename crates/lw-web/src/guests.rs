//! Guest (view-only) credentials (task 0443 step 3, docs/design/web-pairing.md §8, §9; role table:
//! ADR 0017). The binary gives the file reader and writer (`lw_config::guests`; this crate does not
//! import it). The holder reads the file again when its stamp changes, as the token file. A guest
//! counts only while the file names the current owner token, so a new owner token ends every guest,
//! also when the service was stopped. Only SHA-256 hashes are kept; no secret is stored or logged.
//! The file can also hold `host` and `full` keys (task 0565, docs/design/home-mode.md §4). Until task
//! 0566 they let nobody in here, no list shows them, and a write keeps them as they are.

use crate::token::{Stamp, stamp};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What a key of the file may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

impl GuestEntry {
    /// A new view key: it has the life of its cookie.
    pub(crate) fn view(name: &str, secret_sha256: String, now: chrono::DateTime<chrono::Utc>, made_by: &str) -> Self {
        let text = |t: chrono::DateTime<chrono::Utc>| t.format("%Y-%m-%dT%H:%M:%SZ").to_string();
        Self {
            name: name.into(),
            kind: KeyKind::View,
            secret_sha256,
            created: text(now),
            expires: text(now + Duration::from_secs(crate::access::COOKIE_MAX_AGE_S)),
            last_used: None,
            made_by: made_by.into(),
            label: None,
            approved_by: None,
        }
    }

    fn is_view(&self) -> bool {
        self.kind == KeyKind::View
    }
}

/// The key list and the owner it was written for (first 16 hex of the SHA-256 of the owner token).
/// The two fields about old cookies wait for task 0566; a write keeps them.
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

/// Why a guest cannot be added or revoked.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum GuestError {
    /// This server has no guests file (tests, or a process without a data directory).
    Unavailable,
    /// The file is not valid: only `web revoke --all` repairs it.
    BadFile,
    /// The new list breaks a rule (too many guests, a used name, a bad name).
    Refused(String),
    NotFound,
    Write(String),
}

impl GuestError {
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Unavailable => "view-only access is not available in this process".into(),
            Self::BadFile => "the guests file is not valid: sudo linkwatch web revoke --all".into(),
            Self::Refused(why) => format!("cannot add the guest: {why}"),
            Self::NotFound => "no guest with this name".into(),
            Self::Write(why) => why.clone(),
        }
    }
}

/// Which guests a revoke removes.
pub(crate) enum Which<'a> {
    Name(&'a str),
    All,
}

/// The first 16 hex characters of the SHA-256 of the owner token (the `owner` of the file).
pub(crate) fn owner_fingerprint(owner: &str) -> String {
    let mut h = hash_hex(owner);
    h.truncate(16);
    h
}

/// The SHA-256 of a secret, 64 lower-case hex characters.
pub(crate) fn hash_hex(secret: &str) -> String {
    Sha256::digest(secret.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Completes when the guest with the hash `guest` no longer counts (revoked, or the owner token
/// changed); never for an owner stream (`None`). One look per
/// [`LIVE_TOKEN_CHECK`](crate::limits::LIVE_TOKEN_CHECK).
pub(crate) async fn revoked(st: crate::AppState, guest: Option<std::sync::Arc<str>>) {
    let Some(hash) = guest else { return std::future::pending().await };
    loop {
        tokio::time::sleep(crate::limits::LIVE_TOKEN_CHECK).await;
        let holds = match st.tokens.access() {
            crate::token::Access::Token(owner) => st.guests.holds(&owner, &hash),
            crate::token::Access::Open | crate::token::Access::Locked => false,
        };
        if !holds {
            return;
        }
    }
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

/// The guests of a server.
pub(crate) struct Guests {
    store: Option<GuestsStore>,
    state: Mutex<State>,
}

impl Guests {
    pub(crate) fn new(store: Option<GuestsStore>) -> Self {
        Self { store, state: Mutex::new(State { checked: None, stamp: None, read_once: false, listed: Listed::Missing }) }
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

    /// The entries that let a browser in: the view keys of `owner`.
    fn views<'a>(listed: &'a Listed, owner: &str) -> impl Iterator<Item = &'a GuestEntry> {
        Self::valid(listed, owner).iter().filter(|e| e.is_view())
    }

    /// The hash of the first cookie value that is a guest secret of `owner`, or None.
    pub(crate) fn matched<'v>(&self, owner: &str, values: impl Iterator<Item = &'v str>) -> Option<String> {
        let hashes: Vec<String> = values.map(hash_hex).collect();
        if hashes.is_empty() {
            return None;
        }
        self.with(|_, s| {
            let entries: Vec<&GuestEntry> = Self::views(&s.listed, owner).collect();
            // Every entry is compared, so the time does not tell which one matched.
            hashes
                .into_iter()
                .find(|h| entries.iter().fold(false, |hit, e| hit | crate::access::eq_const(e.secret_sha256.as_bytes(), h.as_bytes())))
        })
        .flatten()
    }

    /// Whether the guest with this hash still counts for `owner` (an open live stream asks).
    pub(crate) fn holds(&self, owner: &str, hash: &str) -> bool {
        self.with(|_, s| Self::views(&s.listed, owner).any(|e| e.secret_sha256 == hash)).unwrap_or(false)
    }

    /// The guests of `owner`, oldest first.
    pub(crate) fn list(&self, owner: &str) -> Result<Vec<GuestEntry>, GuestError> {
        self.with(|_, s| match &s.listed {
            Listed::Bad => Err(GuestError::BadFile),
            l => Ok(Self::views(l, owner).cloned().collect()),
        })
        .unwrap_or(Ok(Vec::new()))
    }

    /// The list a write starts from: the valid entries of every kind (none after an owner change),
    /// or a refusal. The fields about old cookies stay also after an owner change: old cookies that
    /// were ended must not count again.
    fn base(listed: &Listed, owner: &str) -> Result<GuestList, GuestError> {
        match listed {
            Listed::Bad => Err(GuestError::BadFile),
            Listed::Missing => Ok(GuestList { owner: owner_fingerprint(owner), ..GuestList::default() }),
            Listed::Good(l) => Ok(GuestList { owner: owner_fingerprint(owner), entries: Self::valid(listed, owner).to_vec(), ..l.clone() }),
        }
    }

    /// Whether a guest named `name` can be added now (asked at the approval).
    pub(crate) fn can_add(&self, owner: &str, name: &str) -> Result<(), GuestError> {
        let placeholder = GuestEntry::view(name, "0".repeat(64), chrono::Utc::now(), "command");
        self.with(|store, s| {
            let mut list = Self::base(&s.listed, owner)?;
            list.entries.push(placeholder);
            (store.check)(&list).map_err(GuestError::Refused)
        })
        .unwrap_or(Err(GuestError::Unavailable))
    }

    /// Adds a guest with the hash of its new secret and writes the file.
    pub(crate) fn add(&self, owner: &str, entry: GuestEntry) -> Result<(), GuestError> {
        self.with(|store, s| {
            let mut list = Self::base(&s.listed, owner)?;
            list.entries.push(entry);
            (store.check)(&list).map_err(GuestError::Refused)?;
            s.save(store, list)
        })
        .unwrap_or(Err(GuestError::Unavailable))
    }

    /// Removes guests and writes the file; gives how many were removed. A key of another
    /// kind stays (task 0566 revokes it). `All` also repairs a bad file.
    pub(crate) fn revoke(&self, owner: &str, which: &Which<'_>) -> Result<usize, GuestError> {
        self.with(|store, s| {
            let mut list = match (which, Self::base(&s.listed, owner)) {
                (Which::All, Err(GuestError::BadFile)) => GuestList { owner: owner_fingerprint(owner), ..GuestList::default() },
                (_, base) => base?,
            };
            let before = list.entries.len();
            match which {
                Which::Name(n) => list.entries.retain(|e| !e.is_view() || e.name != *n),
                Which::All => list.entries.retain(|e| !e.is_view()),
            }
            let removed = before - list.entries.len();
            if removed == 0 && matches!(which, Which::Name(_)) {
                return Err(GuestError::NotFound);
            }
            s.save(store, list).map(|()| removed)
        })
        .unwrap_or(Err(GuestError::Unavailable))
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
                tracing::warn!("web: guests file not valid ({why}); no guest has access, the owner keeps access; run `linkwatch check`");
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
