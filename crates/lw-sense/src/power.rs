//! The power state of the measuring host for the host sample (task 0219). The sysfs walk is
//! `sentinels::supplies`, the same read as the counters of the run; this file turns it into one
//! answer, and reads the platform profile.

use crate::model::PowerSupply;
use crate::sentinels::supplies;
use std::path::Path;

/// The ACPI platform profile (`low-power`, `balanced`, `performance`).
const PLATFORM_PROFILE: &str = "sys/firmware/acpi/platform_profile";
/// The longest profile name that is stored. A longer text is not a profile.
const PROFILE_MAX_LEN: usize = 32;

/// What the host sample records about power.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct PowerRead {
    pub(crate) on_battery: Option<bool>,
    pub(crate) profile: Option<String>,
}

/// Whether the host runs on its battery: a Mains supply is off, or a battery discharges. False
/// only when a Mains supply is on or a battery does not discharge. None: the supplies do not say
/// (none, no `online`, no `status`), and a missing source is never read as "on mains".
pub(crate) fn on_battery(supplies: &[PowerSupply]) -> Option<bool> {
    let mut known = false;
    for s in supplies {
        match (s.kind.as_str(), s.online, s.status.as_deref()) {
            ("Mains", Some(false), _) | ("Battery", _, Some("Discharging")) => return Some(true),
            ("Mains", Some(true), _) | ("Battery", _, Some(_)) => known = true,
            _ => {}
        }
    }
    known.then_some(false)
}

/// The power state below `root` (`/` in use, a fake tree in tests).
pub(crate) fn read(root: &Path) -> PowerRead {
    // A supply that gave no type may be the missing one: "not on battery" is then not certain.
    let on = supplies(root).and_then(|(found, unread)| match on_battery(&found) {
        Some(false) if unread => None,
        known => known,
    });
    let profile = std::fs::read_to_string(root.join(PLATFORM_PROFILE))
        .ok()
        .map(|t| t.trim().to_string())
        .filter(|p| !p.is_empty() && p.len() <= PROFILE_MAX_LEN);
    PowerRead { on_battery: on, profile }
}
