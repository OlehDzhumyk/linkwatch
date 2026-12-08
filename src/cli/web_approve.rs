//! `linkwatch web approve` (task 0443 step 2). STUB: the red test commit.

use lw_config::credentials::FileToken;
use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

pub(crate) struct Host {
    pub(crate) path: PathBuf,
    pub(crate) read: fn(&Path) -> FileToken,
}

pub(crate) fn run(_web: &lw_config::Web, _code: Option<&str>, host: &Host, _out: &mut dyn Write, _err: &mut dyn Write) -> bool {
    let _ = (SocketAddr::from(([127, 0, 0, 1], 0)), &host.path, host.read);
    false
}

#[cfg(test)]
mod tests;
