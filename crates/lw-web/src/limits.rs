//! Limits of the web surface that the binary also uses.

/// Least seconds between two looks at the token file (docs/design/web-token.md §2.8). A person
/// who ran `sudo linkwatch web token --new` waits less than one page reload, and one `stat`
/// per 2 s costs nothing.
pub const TOKEN_FILE_RECHECK_S: u64 = 2;

/// How often an open live stream (`/api/live`) looks at the token file. An open stream ends within
/// 2 s of a token change (docs/design/web-token.md §6); one `stat` per second per stream, and at
/// most 16 streams, costs nothing.
pub(crate) const LIVE_TOKEN_CHECK: std::time::Duration = std::time::Duration::from_secs(1);

/// Live slots that only the owner may use (release security review should 6): a guest, or anyone
/// with `view = "open"`, can hold at most `crate::MAX_SSE - 4` streams, so the owner's Live tab still opens.
pub(crate) const LIVE_OWNER_SLOTS: usize = 4;

/// Life of a pairing code (docs/design/web-pairing.md §3): owner rule, 5 minutes.
pub(crate) const PAIR_CODE_LIFE_S: u64 = 300;

/// How long an approval waits for its claim. The waiting page polls every [`PAIR_POLL_S`]; a closed
/// tab must not keep a live approval.
pub(crate) const PAIR_CLAIM_WINDOW_S: u64 = 60;

/// Most live waiting entries: the table stays small, and a 9th is refused (an open code of the
/// owner is never dropped for a stranger's).
pub(crate) const PAIR_MAX_WAITING: usize = 8;

/// Most live entries of one source IP: one device cannot fill the table; its 3rd drops its 1st.
pub(crate) const PAIR_MAX_PER_IP: usize = 2;

/// Seconds between two polls of the waiting page: a person waits at most 2 s after "Allow", and
/// one GET per 2 s per visible tab costs nothing.
pub(crate) const PAIR_POLL_S: u64 = 2;

/// Longest run of the start check (docs/design/first-run.md §2.1). `check` has its own timeout per
/// probe and ends in about 10 s on the lab host; 60 s covers a slow router port probe.
pub const START_CHECK_TIMEOUT_S: u64 = 60;

/// Least seconds between two starts of "Check again": a check sends pings and port probes from the
/// measuring host, and a person needs one run per fix.
pub(crate) const START_CHECK_MIN_GAP_S: u64 = 30;

/// Seconds after the service start when the card shows a summary per path: 15 minutes (task 0419),
/// so that the summary does not rest on a few ticks.
pub(crate) const FIRST_RUN_BASELINE_S: u64 = 900;

/// Seconds after the service start that the card stays (docs/design/first-run.md §2.4): the summary
/// is visible for 45 minutes after it comes. A NO-GO card stays longer.
pub(crate) const FIRST_RUN_CARD_S: u64 = 3600;

/// A wall clock that differs by more than this from the start time of the service was set meanwhile
/// (a host without a clock battery, before NTP). Smaller differences are the drift of a slow sync.
pub(crate) const CLOCK_SET_S: i64 = 5;

/// Most wrong tokens of one peer in [`WRONG_TOKEN_WINDOW_S`] (release security review should 1).
/// A person who mistypes the token needs a few tries; 10 per minute makes a guess loop of a weak
/// config token (16 characters) take far longer than its life.
pub(crate) const WRONG_TOKEN_MAX: u32 = 10;

/// Length of the window of [`WRONG_TOKEN_MAX`]: one minute, so an owner who typed it wrong 10 times
/// waits at most one minute.
pub(crate) const WRONG_TOKEN_WINDOW_S: u64 = 60;

/// Most peers in the wrong-token table: the table stays small when many addresses try. A LAN has
/// fewer devices; when it is full, the oldest entry that is not waiting goes. A waiting entry never
/// goes (task 0493 r1 f4): a new address with a wrong token then waits too.
pub(crate) const WRONG_TOKEN_PEERS: usize = 256;
