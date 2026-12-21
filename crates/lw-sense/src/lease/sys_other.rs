//! The pair of `sys.rs` for a system whose DHCP leases linkwatch does not read yet: each read is
//! an error, so no lease is seen (`not_seen`).

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub(super) fn entries(_dir: &Path, _max: usize, _wanted: impl Fn(&str) -> bool) -> io::Result<Vec<PathBuf>> {
    Err(io::ErrorKind::Unsupported.into())
}

pub(super) fn state(_path: &Path) -> io::Result<(SystemTime, u64)> {
    Err(io::ErrorKind::Unsupported.into())
}

pub(super) fn tail(_path: &Path, _len: u64, _max: u64) -> io::Result<Vec<u8>> {
    Err(io::ErrorKind::Unsupported.into())
}
