//! The web token of every request (task 0440, docs/design/web-token.md §2.8, §2.9): the config
//! token, or the token file read again when it changes, so a new token needs no restart.
//! A missing, unreadable or bad file never opens the UI once a token was required.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What the token file holds, from the reader of the binary (`lw_config::credentials`).
pub enum TokenRead {
    Missing,
    Good(String),
    /// Why the file gives no token. Never holds the secret.
    Bad(String),
}

/// Reads the token file; the binary gives the config reader (this crate does not import it).
pub type TokenReader = fn(&Path) -> TokenRead;

/// The token file of a server without a config token.
#[derive(Clone)]
pub struct TokenFile {
    pub path: PathBuf,
    /// Least time between two looks at the file (`limits::TOKEN_FILE_RECHECK_S`; 0 in tests).
    pub recheck: Duration,
    pub read: TokenReader,
    /// No file at start gives the open UI of a config without a token (as before 0440). False
    /// when the listen address was chosen because the file existed: then no file means locked.
    pub open_if_missing: bool,
}

/// The access rule for one request.
#[derive(Clone)]
pub(crate) enum Access {
    /// No token at all: everyone may read and nobody may control (as before 0440).
    Open,
    Token(Arc<str>),
    /// A token is required, but none is known (bad token file at start): only the sign-in page.
    Locked,
}

impl Access {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Open, Self::Open) | (Self::Locked, Self::Locked) => true,
            (Self::Token(a), Self::Token(b)) => a == b,
            _ => false,
        }
    }
}

/// The token source of a server.
pub(crate) enum Tokens {
    Fixed(Option<Arc<str>>),
    File { file: TokenFile, state: Mutex<FileState> },
}

/// What identifies one version of the file: a `rename` gives a new inode, an edit in place a
/// new size or time. Two writes in one recheck interval: the next look reads the last one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    ino: u64,
    len: u64,
    mtime: Option<std::time::SystemTime>,
    ctime_ns: i128,
}

pub(crate) struct FileState {
    checked: Option<Instant>,
    /// None: no file (or no `stat`); compared only after the first read.
    stamp: Option<Stamp>,
    read_once: bool,
    access: Access,
}

impl Tokens {
    /// The config token wins; without it, the token file when one is given.
    pub(crate) fn new(config: Option<String>, file: Option<TokenFile>) -> Self {
        match (config, file) {
            (Some(t), _) => Self::Fixed(Some(Arc::from(t))),
            (None, None) => Self::Fixed(None),
            (None, Some(file)) => {
                let access = if file.open_if_missing { Access::Open } else { Access::Locked };
                let mut state = FileState { checked: None, stamp: None, read_once: false, access };
                state.refresh(&file);
                Self::File { file, state: Mutex::new(state) }
            }
        }
    }

    /// Completes when the rule changes: a new token, or the first token of an open server. A live
    /// stream ends then, so a captured old token stops within 2 s (spec §6). A fixed token never
    /// changes. One forced look per [`LIVE_TOKEN_CHECK`](crate::limits::LIVE_TOKEN_CHECK).
    pub(crate) async fn changed(self: Arc<Self>) {
        let Self::File { file, state } = &*self else { return std::future::pending().await };
        let now = || {
            let mut s = state.lock().unwrap_or_else(PoisonError::into_inner);
            s.refresh(file);
            s.access.clone()
        };
        let start = now();
        loop {
            tokio::time::sleep(crate::limits::LIVE_TOKEN_CHECK).await;
            if !now().same(&start) {
                return;
            }
        }
    }

    /// The rule for a request now; looks at the file at most once per recheck interval.
    pub(crate) fn access(&self) -> Access {
        match self {
            Self::Fixed(Some(t)) => Access::Token(t.clone()),
            Self::Fixed(None) => Access::Open,
            Self::File { file, state } => {
                let mut s = state.lock().unwrap_or_else(PoisonError::into_inner);
                if s.checked.is_none_or(|t| t.elapsed() >= file.recheck) {
                    s.refresh(file);
                }
                s.access.clone()
            }
        }
    }
}

impl FileState {
    /// Reads the file when it changed. One log line per change; the secret is never logged.
    fn refresh(&mut self, file: &TokenFile) {
        self.checked = Some(Instant::now());
        let stamp = stamp(&file.path);
        if self.read_once && stamp == self.stamp {
            return;
        }
        self.read_once = true;
        self.stamp = stamp;
        let path = file.path.display();
        match (file.read)(&file.path) {
            TokenRead::Good(t) => {
                if !matches!(&self.access, Access::Token(old) if **old == *t) {
                    tracing::info!("web: token from {path} is in use");
                }
                self.access = Access::Token(Arc::from(t));
            }
            TokenRead::Missing => match self.access {
                Access::Token(_) => tracing::warn!(
                    "web: {path} was removed; the last token stays in use until a restart; after a restart the UI has no token \
                     (make one: sudo linkwatch web token --new)"
                ),
                Access::Locked => tracing::warn!("web: {path} does not exist; the UI shows only the sign-in page"),
                Access::Open => {}
            },
            TokenRead::Bad(why) => {
                if matches!(self.access, Access::Token(_)) {
                    tracing::warn!(
                        "web: token file not valid ({why}); the last good token stays in use until a restart, then the UI \
                         shows only the sign-in page; run `linkwatch check`"
                    );
                } else {
                    tracing::warn!("web: token file not valid ({why}); the UI shows only the sign-in page; run `linkwatch check`");
                    self.access = Access::Locked;
                }
            }
        }
    }
}

pub(crate) fn stamp(path: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(path).ok()?;
    #[cfg(unix)]
    let (ino, ctime_ns) = {
        use std::os::unix::fs::MetadataExt;
        (m.ino(), i128::from(m.ctime()) * 1_000_000_000 + i128::from(m.ctime_nsec()))
    };
    #[cfg(not(unix))]
    let (ino, ctime_ns) = (0, 0);
    Some(Stamp { ino, len: m.len(), mtime: m.modified().ok(), ctime_ns })
}
