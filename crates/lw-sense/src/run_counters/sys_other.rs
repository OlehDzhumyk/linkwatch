//! The pair of `sys.rs` for a system without `/proc` and `/sys`: no source is there, so each
//! counter is unknown and in `not_seen`.

use std::path::Path;

pub(super) fn text(_file: &Path) -> Option<String> {
    None
}

pub(super) fn read(_file: &Path) -> std::io::Result<String> {
    Err(std::io::ErrorKind::Unsupported.into())
}

pub(super) fn exists(_file: &Path) -> bool {
    false
}

pub(super) fn is_dir(_dir: &Path) -> bool {
    false
}
