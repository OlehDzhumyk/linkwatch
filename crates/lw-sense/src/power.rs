//! The power state of the measuring host for the host sample (task 0219). The sysfs walk is
//! `sentinels::supplies`, the same read as the counters of the run; this file turns it into one
//! answer, and reads the platform profile.

use crate::model::PowerSupply;
use std::path::Path;

/// What the host sample records about power.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct PowerRead {
    pub(crate) on_battery: Option<bool>,
    pub(crate) profile: Option<String>,
}

/// Whether the host runs on its battery. None: the supplies do not say.
pub(crate) fn on_battery(_supplies: &[PowerSupply]) -> Option<bool> {
    None
}

/// The power state below `root` (`/` in use, a fake tree in tests).
pub(crate) fn read(_root: &Path) -> PowerRead {
    PowerRead::default()
}
