//! Limits of the web surface that the binary also uses.

/// Least seconds between two looks at the token file (docs/design/web-token.md §2.8). A person
/// who ran `sudo linkwatch web token --new` waits less than one page reload, and one `stat`
/// per 2 s costs nothing.
pub const TOKEN_FILE_RECHECK_S: u64 = 2;

/// How often an open live stream (`/api/live`) looks at the token file. An open stream ends within
/// 2 s of a token change (docs/design/web-token.md §6); one `stat` per second per stream, and at
/// most 16 streams, costs nothing.
pub(crate) const LIVE_TOKEN_CHECK: std::time::Duration = std::time::Duration::from_secs(1);

/// How often an open live stream without a key asks the rules of "everyone" again (`everyone::ended`).
/// With [`ROUTE_WAIT`] for a slow kernel, it ends within 1 s after the choice or the network no longer
/// holds. One look costs one question to the kernel; there are at most 16 streams.
pub(crate) const EVERYONE_LOOK: std::time::Duration = std::time::Duration::from_millis(400);

/// Longest wait of a request for the route back to its peer (rule E5 of home-mode.md §6), with the wait
/// for a free place of [`ROUTE_LOOKUPS`]. A late answer is no access. The kernel answers in less than 1 ms;
/// `lw_sense::peer_route` stops its own read after the same time, so the place gets free.
pub(crate) const ROUTE_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

/// Most questions for a route at the same time. They share the blocking threads with the writer of the
/// measurement, which must never starve; at less than 1 ms each, 4 are enough for the
/// [`MAX_CONNECTIONS`] of the server.
pub(crate) const ROUTE_LOOKUPS: usize = 4;

/// How often the service looks at the choice "everyone" and at the owner token without a request
/// (`everyone::keep`): `security_loop` needs the flag for its 5 s pass, and a new token must end the
/// choice in the file before the old token can come back. One `stat` of two files per look, at most.
pub(crate) const EVERYONE_KEEP: std::time::Duration = std::time::Duration::from_secs(1);

/// How often the service looks for a missing end date of a key (`keys::keep_dates`). The dates wait
/// for a synced clock; a life of 90 days does not need a faster start, and one look costs a `stat`.
pub(crate) const KEY_DATE_LOOK: std::time::Duration = std::time::Duration::from_secs(30);

/// Live slots that only the owner may use (release security review should 6): a guest, or anyone
/// with `view = "open"`, can hold at most `crate::MAX_SSE - 4` streams, so the owner's Live tab still opens.
pub(crate) const LIVE_OWNER_SLOTS: usize = 4;

/// How long a new measurement at home waits for a cancel (docs/design/home-mode.md §8, the table of limits): time
/// to read one line and press; short next to a measurement of hours.
pub(crate) const UNDO_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// How long the end of such a switch stays in `GET /api/control`. The person who asked can close the page before
/// the start: a start that failed must still be there when they look at the point again. After 1 h the running
/// measurement says more. Until the next switch, at most.
pub(crate) const UNDO_RESULT_KEEP: std::time::Duration = std::time::Duration::from_secs(3600);

/// Life of a pairing code (docs/design/web-pairing.md §3): owner rule, 5 minutes.
pub(crate) const PAIR_CODE_LIFE_S: u64 = 300;

/// Life of the sign-in link of `web open` (docs/design/home-mode.md §8): time to go from the
/// terminal to the browser. A link that stays in the scrollback of the terminal is then useless.
pub(crate) const HOST_LINK_LIFE_S: u64 = 60;

/// Most `host` keys: a computer has a few browsers and users. The key file refuses more
/// (`lw_config::guests::MAX_HOST_KEYS`), so a 5th one replaces the one with the oldest use.
pub(crate) const HOST_KEYS_MAX: usize = 4;

/// Most keys that came from old cookies. A client that keeps no cookie (a script, a private window)
/// would else get a new key at each page load and fill the list of 36. A home has fewer browsers
/// from before the update than 12; 24 places stay for the other ways. Above it an old cookie works
/// on without a key of its own, until its end date.
pub(crate) const OLD_COOKIE_KEYS_MAX: usize = 12;

/// How long an approval waits for its claim. The waiting page polls every [`PAIR_POLL_S`]; a closed
/// tab must not keep a live approval.
pub(crate) const PAIR_CLAIM_WINDOW_S: u64 = 60;

/// Most live waiting entries: the table stays small, and a 9th is refused (an open code of the
/// owner is never dropped for a stranger's).
pub(crate) const PAIR_MAX_WAITING: usize = 8;

/// Most live entries of one source IP: one device cannot fill the table; its 3rd drops its 1st.
pub(crate) const PAIR_MAX_PER_IP: usize = 2;

/// How long an address gets no new code after a "Reject" (docs/design/home-mode.md §5): a person who
/// presses "Reject" is not asked again by the same device while they look at the page. Two lives of a
/// code: a wrong "Reject" costs a short wait, and the token form still works.
pub(crate) const PAIR_BLOCK_S: u64 = 600;

/// Most blocked addresses. A block needs a press of the owner, and at most [`PAIR_MAX_WAITING`]
/// entries wait at one time, so 64 is more than a person rejects in [`PAIR_BLOCK_S`].
pub(crate) const PAIR_BLOCKS_MAX: usize = 64;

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

/// Most open connections of the web listener (release arch review C f3). Each one holds a file
/// descriptor of the measuring process. Without a cap, a LAN peer with no credential can take all
/// of them, and the probes then fail with EMFILE. Over the cap, a new connection closes at once.
/// One browser opens at most 6 connections to one host: 16 live streams ([`crate::MAX_SSE`]) and
/// one owner browser need 22, so 64 leaves room for 7 more browsers.
pub(crate) const MAX_CONNECTIONS: usize = 64;

/// Time a client gets to send a full request header, and the longest idle time of a kept-alive
/// connection (hyper `header_read_timeout`). A slow-header client (slowloris) frees its slot after
/// this time. A LAN browser sends a header in milliseconds and opens a new connection when an idle
/// one closes; 10 s also covers a phone that wakes its radio.
pub(crate) const HEADER_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Most open connections of one peer IP (review 0499 f1). Without it, one LAN peer with no
/// credential can hold all [`MAX_CONNECTIONS`] slots, and the owner gets no UI. Half of
/// [`MAX_CONNECTIONS`]: another address always has 32. One address can still hold every live stream
/// ([`crate::MAX_SSE`]) and load pages, and gets the 503 of the live limit, not a closed
/// connection. One browser opens at most 6 connections to one host. Over the share, a new
/// connection closes at once.
pub(crate) const MAX_CONNECTIONS_PER_IP: usize = 32;
/// A native IPv6 peer counts by its network of this many bits for [`MAX_CONNECTIONS_PER_IP`]
/// (review 0501 f1). A host takes any number of addresses of its /64 (SLAAC temporary addresses,
/// `ip addr add`), so a count per address gave it many shares. Accepted cost: devices of one /64
/// share 32; two owner browsers with every live stream need 6 + 6 + 16 = 28. The wrong-token count
/// stays per address (`token_guard::peer_key`): there a count per /64 would let one device make
/// every other device of the LAN wait. All link-local peers (fe80::) of all interfaces are in one
/// /64 (the count does not see the interface), so together they share 32.
pub(crate) const PEER_V6_PREFIX: u32 = 64;

/// The first Wi-Fi scan of the service comes this long after its start (`lw-run`: `wifi_scan_blocking`).
/// Until then the security of a Wi-Fi is not known, and `GET /api/home` says when it comes.
pub(crate) const FIRST_SCAN_S: u64 = 30;

/// Time a client gets to send the whole request body after the header (review 0499 f1: hyper http1
/// has no body timeout, so a slow body holds its slot for ever). The largest body that a route
/// takes is 4 KiB ([`crate::api::CONTROL_BODY_LIMIT`]): at 10 kbit/s it arrives in 3.3 s. A slow
/// body gets 400 and its connection closes. The response (a live stream) has no such limit.
pub(crate) const BODY_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Least time between two journal lines with the same route and the same cause of a 500 (owner decision
/// D1 of task 0843). A person who reads the journal needs the cause and a count, not a line per request.
pub(crate) const CAUSE_WINDOW: std::time::Duration = std::time::Duration::from_secs(600);

/// Most causes that [`CAUSE_WINDOW`] knows at the same time. A damaged disk gives a cause for each
/// session and route, and a host has some hundred sessions; 1024 entries take less than 100 kB.
pub(crate) const CAUSE_LINES_MAX: usize = 1024;

/// Most resident memory (VmRSS, kB) of the test service after 24 whole-session web builds of the
/// synthetic 5-day session (task 0508, `build_rss_after_24_whole_session_builds_stays_under_the_bound`).
/// One build of that session adds about 7 MB to a 15 MB process. With one build thread the test
/// ends at 17 to 18 MB; with one malloc arena per pool thread (before the fix) at 48 to 89 MB.
/// 32 MB is room for two more builds and the runtime, and stays below every run of the defect. A
/// real 5-day lab session costs more per build (about 40 MB, task 0244); there `MemoryMax=256M` of
/// the unit file is the limit.
#[cfg(test)]
pub(crate) const BUILD_RSS_BOUND_KB: u64 = 32 * 1024;
