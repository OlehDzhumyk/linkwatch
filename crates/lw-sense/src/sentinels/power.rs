//! The power supplies of `/sys/class/power_supply`.

use super::{flag, text};
use crate::model::PowerSupply;
use std::path::Path;

/// The supplies of the host, in the order of their names (not stored: a name can hold an address).
/// None: no directory. The flag says that a supply did not give its type.
pub(super) fn supplies(root: &Path) -> Option<(Vec<PowerSupply>, bool)> {
    let mut dirs: Vec<_> = std::fs::read_dir(root.join("sys/class/power_supply")).ok()?.filter_map(|e| Some(e.ok()?.path())).collect();
    dirs.sort();
    // The battery of a mouse or a headset says nothing about the power of this host.
    dirs.retain(|d| text(d, "scope").as_deref() != Some("Device"));
    let supply =
        |d: &std::path::PathBuf| Some(PowerSupply { kind: text(d, "type")?, online: flag(d, "online"), status: text(d, "status") });
    let found: Vec<PowerSupply> = dirs.iter().filter_map(supply).collect();
    let unread = found.len() != dirs.len();
    Some((found, unread))
}
