//! The sysfs reads of the transmit watchdog on Linux. The pair for the other systems is `sys_other.rs`.

use super::Reading;
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

/// One read below `base`, the sysfs directory of an interface. One failed file fails the whole read: a part of
/// the queues would give a sum that is false.
///
/// `NotFound`: no interface, no transmit queue, or a kernel without the file.
pub(super) fn reading(base: &Path) -> Result<Reading> {
    reading_with(base, |file| std::fs::read_to_string(file))
}

/// [`reading`] with the read of one file as a parameter, for the errors that a fake tree cannot give.
pub(super) fn reading_with(base: &Path, mut read: impl FnMut(&Path) -> Result<String>) -> Result<Reading> {
    let first = index(base, &mut read)?;
    let mut queues = BTreeMap::new();
    for entry in std::fs::read_dir(base.join("queues")).map_err(gone)? {
        let entry = entry.map_err(gone)?;
        // The directory has the receive queues (`rx-<n>`) too.
        let Some(n) = entry.file_name().to_str().and_then(|name| name.strip_prefix("tx-")?.parse().ok()) else { continue };
        queues.insert(n, number(&read(&entry.path().join("tx_timeout")).map_err(gone)?)?);
    }
    if queues.is_empty() {
        return Err(Error::new(ErrorKind::NotFound, "no transmit queue"));
    }
    // The name can go to another adapter while the files are read: then the values have no owner.
    if index(base, &mut read)? != first {
        return Err(Error::new(ErrorKind::InvalidData, "another interface took the name"));
    }
    Ok(Reading { ifindex: first, queues })
}

fn index(base: &Path, read: &mut impl FnMut(&Path) -> Result<String>) -> Result<u64> {
    number(&read(&base.join("ifindex")).map_err(no_index)?)
}

fn number(text: &str) -> Result<u64> {
    text.trim().parse().map_err(|_| Error::new(ErrorKind::InvalidData, "no number"))
}

/// A file of an interface that went away after the open gives ENODEV: the source is not there.
fn gone(e: Error) -> Error {
    /// `ENODEV`, for which `ErrorKind` has no stable name.
    const NO_DEVICE: i32 = 19;
    if e.raw_os_error() == Some(NO_DEVICE) { Error::from(ErrorKind::NotFound) } else { e }
}

/// `ifindex` of an interface that goes away gives EINVAL too (`netdev_show` in `net/core/net-sysfs.c`, when the
/// device is not alive). The file of a queue has no such check, so there EINVAL stays a failed read.
fn no_index(e: Error) -> Error {
    const INVALID: i32 = 22;
    if e.raw_os_error() == Some(INVALID) { Error::from(ErrorKind::NotFound) } else { gone(e) }
}
