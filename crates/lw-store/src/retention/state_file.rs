//! `<data_dir>/.retention-state.json` (ADR 0013 D3 guard 3): what the age rule must remember
//! across a restart and a reboot. Written with `write_atomic` at each pass, at `close`, and before
//! each age deletion (reserve, then unlink). A missing or unreadable file counts as a new boot.

use super::clock_state::Reading;
use crate::model::RetentionClock;
use crate::write_atomic;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub(crate) const STATE_FILE: &str = ".retention-state.json";
const STATE_VERSION: u32 = 1;

/// The clock moved ahead of the newest data (ADR 0013 D3 guard 6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Ahead {
    /// The clock's today minus D0, at `at`.
    pub days: u32,
    pub at: DateTime<Utc>,
    /// Seconds of `stable` since then, summed over boots.
    pub stable_s: u64,
}

/// The saved state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Saved {
    pub v: u32,
    pub boot_id: String,
    /// The pair (wall time, CLOCK_BOOTTIME) of the last write.
    pub wall: DateTime<Utc>,
    pub boot_s: u64,
    /// The time daemon said "in sync" at the last write.
    pub synced: bool,
    pub clock: RetentionClock,
    /// Since when `clock` holds: CLOCK_BOOTTIME of this boot, and wall time.
    pub since_boot_s: u64,
    pub since_wall: DateTime<Utc>,
    pub hold_left_s: u64,
    /// CLOCK_BOOTTIME (this boot) of each capped age day reserved in the last `CAP_WINDOW`.
    /// A new boot moves them to its start: they count on for a full window (a reboot loop
    /// deletes no more).
    #[serde(default)]
    pub capped_at: Vec<u64>,
    /// The age days reserved before their unlink (`session`, day). Cleared at the next pass.
    #[serde(default)]
    pub reserved: Vec<(String, NaiveDate)>,
    /// D0: the newest day file at open, or before a step.
    pub pre_step_newest_day: Option<NaiveDate>,
    pub ahead: Option<Ahead>,
    /// The newest day file at the last pass (D0 for the next step).
    pub last_newest_day: Option<NaiveDate>,
    /// For `linkwatch check` and the event.
    pub age_backlog_days: u32,
    pub over_budget_bytes: Option<u64>,
}

impl Saved {
    /// The state of a new boot before its first reading.
    pub(crate) fn fresh(r: &Reading) -> Self {
        Saved {
            v: STATE_VERSION,
            boot_id: r.boot_id.clone(),
            wall: r.wall,
            boot_s: r.boot_s,
            synced: false,
            clock: RetentionClock::Unsynced,
            since_boot_s: r.boot_s,
            since_wall: r.wall,
            hold_left_s: 0,
            capped_at: Vec::new(),
            reserved: Vec::new(),
            pre_step_newest_day: None,
            ahead: None,
            last_newest_day: None,
            age_backlog_days: 0,
            over_budget_bytes: None,
        }
    }

    /// Sets the state; a change starts its `since`.
    pub(crate) fn set_clock(&mut self, c: RetentionClock, r: &Reading) {
        if self.clock != c || self.boot_id != r.boot_id {
            (self.clock, self.since_boot_s, self.since_wall) = (c, r.boot_s, r.wall);
        }
    }
}

pub(crate) fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(STATE_FILE)
}

/// The saved state; `None` when the file is missing, unreadable or of a newer version.
pub(crate) fn read(data_dir: &Path) -> Option<Saved> {
    let s: Saved = serde_json::from_slice(&std::fs::read(path(data_dir)).ok()?).ok()?;
    (s.v == STATE_VERSION).then_some(s)
}

pub(crate) fn write(data_dir: &Path, s: &Saved) -> std::io::Result<()> {
    let bytes = serde_json::to_vec_pretty(s).map_err(std::io::Error::other)?;
    write_atomic(&path(data_dir), &bytes)
}
