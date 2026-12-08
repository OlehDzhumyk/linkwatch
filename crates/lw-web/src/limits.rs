//! Limits of the web surface that the binary also uses.

/// Least seconds between two looks at the token file (docs/design/web-token.md §2.8). A person
/// who ran `sudo linkwatch web token --new` waits less than one page reload, and one `stat`
/// per 2 s costs nothing.
pub const TOKEN_FILE_RECHECK_S: u64 = 2;
