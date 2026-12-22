//! Numbers of the evidence bundle (ADR 0018), each with its reason.

use std::time::Duration;

/// The shortest live outage that makes a bundle (ADR 0018 D2, owner answer 1a): short drops are
/// the hard cases, and the per-day limit bounds the cost.
pub const BUNDLE_MIN_OUTAGE_S: i64 = 5;

/// The window starts this long before the onset and ends this long after the end (design 0417
/// 2.1): the lead-up and the recovery.
pub(crate) const BEFORE_ONSET_S: i64 = 120;
pub(crate) const AFTER_END_S: i64 = 60;

/// A long window keeps the first 10 min after the onset and the last 2 min at full rate (ADR 0018
/// D3 rule 2): the start and the recovery hold the facts; the middle becomes aggregates.
pub(crate) const FULL_AFTER_ONSET_S: i64 = 600;
pub(crate) const FULL_BEFORE_TO_S: i64 = 120;

/// The middle of a long window has at most about this many aggregate steps per path.
pub(crate) const BUNDLE_MIDDLE_ROWS: i64 = 720;

/// The smallest aggregate step: one minute.
pub(crate) const STEP_MIN_S: u64 = 60;

/// The target size of one gzipped bundle (ADR 0013 D7). Over it the step doubles, at most
/// [`STEP_DOUBLINGS`] times; then the bundle is written with `over_target`.
pub(crate) const BUNDLE_TARGET_BYTES: usize = 64 * 1024;
pub(crate) const STEP_DOUBLINGS: u32 = 4;

/// A `pending` entry older than this becomes `not_written`/`failed` and protects nothing (ADR
/// 0018 D4 rule 2): a write that fails for an hour does not come back by itself.
pub(crate) const PENDING_MAX: chrono::TimeDelta = chrono::TimeDelta::hours(1);

/// Bundles of one onset day (ADR 0013 D7): after this, only network-caused incidents and marks.
pub(crate) const DAY_LIMIT_BYTES: u64 = 5 * 1024 * 1024;

/// The head part of an open incident is written this long after the onset (ADR 0018 D4 rule 3):
/// the 10 min after the onset are then on disk, also if the day files go before the end.
pub(crate) const HEAD_AT: chrono::TimeDelta = chrono::TimeDelta::minutes(12);

/// Mode of `evidence/` and `evidence/read/` (ADR 0018 D1 rule 3): the service user and its group.
pub(crate) const DIR_MODE: u32 = 0o750;

/// How long the driver waits between two checks of old `pending` entries, and between two passes over
/// the closed sessions: several tries within [`PENDING_MAX`], and next to no work.
pub(crate) const EXPIRE_EVERY: Duration = Duration::from_secs(600);

/// One pass of the recovery reads the index of this many sessions, the newest first (task 0610). A
/// data dir with years of sessions costs the start no more than this. The next passes read the older
/// ones.
pub(crate) const CLOSED_SESSIONS_PER_PASS: usize = 50;

/// Each pass reads this many of the newest sessions again, so a build that failed gets its next try
/// before [`PENDING_MAX`]. More than 10 splits in one hour are rare.
pub(crate) const NEWEST_PER_PASS: usize = 10;

/// Mark bundles of one onset day (canary-mark-and-stats.md 1.1 rule 4): marks are kept first in
/// the day limit, so a held key or a script must not fill the disk with them.
pub const MARK_BUNDLES_PER_DAY: usize = 50;
