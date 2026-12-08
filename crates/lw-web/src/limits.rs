//! Limits of the web surface that the binary also uses.

/// Least seconds between two looks at the token file (docs/design/web-token.md §2.8). A person
/// who ran `sudo linkwatch web token --new` waits less than one page reload, and one `stat`
/// per 2 s costs nothing.
pub const TOKEN_FILE_RECHECK_S: u64 = 2;

/// How often an open live stream (`/api/live`) looks at the token file. An open stream ends within
/// 2 s of a token change (docs/design/web-token.md §6); one `stat` per second per stream, and at
/// most 16 streams, costs nothing.
pub(crate) const LIVE_TOKEN_CHECK: std::time::Duration = std::time::Duration::from_secs(1);
