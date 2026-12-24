//! Thresholds of the store, each with its reason.

use std::time::Duration;

/// How long `close` waits for the compression that runs now. The waiting ones are cancelled at
/// once, so this covers one day file only. The service has `TimeoutStopSec=20`
/// (`deploy/linkwatch.service`): at most this wait, so half of the 20 s stays for the rest. The
/// data and `summary.json` are on the disk before this wait. The writer does not wait for a day
/// file under gzip in a stop (task 0598, `Writer::begin_close`): the records of that file are
/// counted lost, in `summary.json` and in the close log line. Worst stop: the stop comes while a
/// writer step already waits [`OPEN_COMPRESS_WAIT`], so `summary.json` comes up to 10 s later. If
/// systemd kills the process in this wait, no written line is lost, and the next open removes the
/// `.gz.tmp` of the killed compression.
pub(crate) const CLOSE_COMPRESS_WAIT: Duration = Duration::from_secs(10);
/// How long the writer waits, before it opens a day file, for a compression that runs on that
/// file (review 0497 r2 f1). The longest day file (~120 MB plain, `GZ_RATIO_EST`) gzips in some
/// seconds on a small host, and the record queue (4096 by default, some records per second) holds
/// far more than this. After it, the records of that file are counted lost and the open is
/// tried again (the backoff of a failed open), so the writer never blocks longer than this. A
/// stop does not wait at all.
pub(crate) const OPEN_COMPRESS_WAIT: Duration = Duration::from_secs(10);
/// The poll step of that wait: short against the wait, long enough to cost no CPU.
pub(crate) const CLAIM_POLL: Duration = Duration::from_millis(20);

/// The wall clock moved this much more or less than the boot clock over a restart: a step (task
/// 0827). A restart takes seconds and an NTP slew moves both clocks, so the readings of one host
/// differ by milliseconds. The same value as `CLOCK_STEP_S` of the tick loop (`lw-run`).
pub(crate) const GAP_STEP_MIN: Duration = Duration::from_secs(2);

// Retention (task 0326, ADR 0013). `RETENTION_MIN_BYTES` lives in lw-model (`retention_cfg`):
// `lw-config` and `linkwatch check` refuse a smaller `max_bytes` with it.

/// How often the retention pass runs besides open and low free space (ADR 0013 D3 rule 1). The
/// pass reads directory entries and lengths only; days are the unit, so an hour is fine enough.
pub(crate) const RETENTION_EVERY: Duration = Duration::from_secs(3600);
/// The least time between two passes started by low free space: a pass that cannot free enough
/// (only protected data is left) must not list the data dir every second.
pub(crate) const RETENTION_LOW_SPACE_EVERY: Duration = Duration::from_secs(60);
/// A wall clock that moved this much further than CLOCK_BOOTTIME between two readings is a step.
/// NTP slews small errors; a real step (bad RTC, manual set) is far larger.
pub(crate) const STEP_MIN: Duration = Duration::from_secs(3600);
/// No age deletion for this long (CLOCK_BOOTTIME) after a forward step while synced: a wrong
/// step is usually corrected within a day (ADR 0013 D3 guard 2).
pub(crate) const RETENTION_JUMP_HOLD: Duration = Duration::from_secs(24 * 3600);
/// Synced this long with no step: the clock is `stable` (ADR 0013 D3 guard 2).
pub(crate) const STABLE_SYNC: Duration = Duration::from_secs(24 * 3600);
/// Age days per 24 h in `suspect` and while `ahead`: a wrong clock costs at most 2 days.
pub(crate) const AGE_DAYS_PER_DAY: u32 = 2;
/// The window of the cap: a capped age day counts for this long (CLOCK_BOOTTIME) after its
/// reservation, so any 24 h hold at most `AGE_DAYS_PER_DAY` capped deletions (review 0448 f1).
pub(crate) const CAP_WINDOW: Duration = Duration::from_secs(24 * 3600);
/// Age days per pass in `stable` (ADR 0013 D3 guard 4): 200 old days are clean in about 17 h.
pub(crate) const AGE_BATCH_DAYS: u32 = 10;
/// Seconds of `stable` before D0 may go by age while `ahead` (ADR 0013 D3 guard 6): a week of a
/// good clock proves that the data really is that old.
pub(crate) const AHEAD_PROTECT: Duration = Duration::from_secs(7 * 24 * 3600);
/// Days of an open incident kept from its onset (ADR 0013 D3 rule 2): the bundle copies them.
pub(crate) const PROTECT_OPEN_MAX_DAYS: u32 = 3;
/// The kept part of an open incident starts this long before its onset (design 0417 2.1).
pub(crate) const PROTECT_BEFORE_ONSET: Duration = Duration::from_secs(120);
/// The free-space rule stops at `min_free_bytes` plus this (ADR 0013 D3 step 4.5), so the next
/// disk check does not start it again at once.
pub(crate) const FREE_MARGIN_BYTES: u64 = 100 * 1024 * 1024;
/// Plain JSON Lines over gzip, rounded down (ADR 0013 D2 rule 5): a plain day counts for the budget
/// at its length divided by this, the size it has after the gzip at midnight. Measured (round 2a,
/// 2026-12-08) on one synthetic day of every stream: 120,576,000 / 10,322,254 = 11.68; a recorded
/// 20 min session gives 10.8 (samples 11.3). 11: a larger value deletes less, never more.
pub(crate) const GZ_RATIO_EST: u64 = 11;
/// Guard 1 uses the file list taken at open until the writer has written this long (ADR 0013 D3).
pub(crate) const OPEN_LIST_FOR: Duration = Duration::from_secs(3600);
/// A day file at most this many days after the day of a record (or of the clock) is a day that
/// ended a moment ago: a 2 s step back across midnight (fs_d07), or a record stamped before
/// midnight and written after. A file further ahead is from a clock step forward (task 0497 f2).
/// Accepted cost (review 0497 r1 f4): a step of exactly 1 day forward and back is no step. The
/// file of day D is compressed at the step, and the rest of day D goes to the file of D+1. No line
/// is lost, and a reader orders the lines by their time; only the daily summary of D misses them.
/// A rule that told this step from a real midnight would need a second clock (CLOCK_BOOTTIME) here.
pub(crate) const STEP_DAYS: u64 = 1;
/// A day file that a clock step left (closed plain) is compressed once the clock has stood this
/// long (by the clock itself) on a day more than [`STEP_DAYS`] away from it (review 0497 r1 f2).
/// A wrong step (a typo in `date -s`, the first NTP sync) is usually put right within minutes, and
/// a return to the day then needs the file plain; a step that stays this long is the real date.
pub(crate) const STEP_SETTLE: Duration = Duration::from_secs(3600);
