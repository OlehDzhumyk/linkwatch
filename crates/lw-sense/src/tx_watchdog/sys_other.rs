//! The pair of `sys.rs` for a system without sysfs: there is no such counter.

use super::Reading;
use std::io::{Error, ErrorKind};
use std::path::Path;

pub(super) fn reading(_base: &Path) -> std::io::Result<Reading> {
    Err(Error::from(ErrorKind::Unsupported))
}
