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
    let ifindex = number(&base.join("ifindex"))?;
    let mut queues = BTreeMap::new();
    for entry in std::fs::read_dir(base.join("queues")).map_err(gone)? {
        let entry = entry.map_err(gone)?;
        // The directory has the receive queues (`rx-<n>`) too.
        let Some(n) = entry.file_name().to_str().and_then(|name| name.strip_prefix("tx-")?.parse().ok()) else { continue };
        queues.insert(n, number(&entry.path().join("tx_timeout"))?);
    }
    if queues.is_empty() {
        return Err(Error::new(ErrorKind::NotFound, "no transmit queue"));
    }
    of_one_adapter(ifindex, queues, number(&base.join("ifindex"))?)
}

/// The name can go to another adapter while the files are read: then the values have no owner. `first` and `last`
/// are the interface index before and after the queues.
pub(super) fn of_one_adapter(first: u64, queues: BTreeMap<u32, u64>, last: u64) -> Result<Reading> {
    if first != last {
        return Err(Error::new(ErrorKind::InvalidData, "another interface took the name"));
    }
    Ok(Reading { ifindex: first, queues })
}

fn number(file: &Path) -> Result<u64> {
    let text = std::fs::read_to_string(file).map_err(gone)?;
    text.trim().parse().map_err(|_| Error::new(ErrorKind::InvalidData, "no number"))
}

/// A file of an interface that went away after the open gives ENODEV: the source is not there.
pub(super) fn gone(e: Error) -> Error {
    /// `ENODEV`, for which `ErrorKind` has no stable name.
    const NO_DEVICE: i32 = 19;
    if e.raw_os_error() == Some(NO_DEVICE) { Error::from(ErrorKind::NotFound) } else { e }
}
