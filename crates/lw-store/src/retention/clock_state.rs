//! The clock state of the age rule (ADR 0013 D3 guard 2): one of `unsynced`, `hold`, `suspect`,
//! `stable`, decided at each pass from one [`Reading`] and the saved state of the pass before.
//! Pure: the readings come from `Hooks` (the time daemon, CLOCK_BOOTTIME, the boot id).
//!
//! A *step* is a move of the wall clock more than `STEP_MIN` (1 h) further than CLOCK_BOOTTIME
//! between two readings of one boot (two passes, or the last write before a stop and the first
//! pass after it). CLOCK_BOOTTIME counts across a restart of the process and across suspend.
//!
//! | Event | Before | After | Age deletion |
//! |---|---|---|---|
//! | forward step, synced before and after | any synced state | `hold`, 24 h left; D0 = newest day before the step | none |
//! | step at the change unsynced -> synced (first sync after boot) | `unsynced` | `suspect` (a correction, no hold); D0 set | 2 days per 24 h |
//! | restart during a hold (same boot id) | `hold`, n s left | `hold`, n s minus the synced boot time since the saved pair | none |
//! | new boot id | any | `unsynced` until synced; then `hold` while hold time is left, else `suspect`; capped days kept, each counted for 24 h from the new boot | none, then 2 days per 24 h |
//! | missing or unreadable state file | - | as a new boot id | none, then 2 days per 24 h |
//! | step while the process was down (same boot id) | saved pair of the last write | as a step during the run: `hold` if synced before and now, else `suspect` | none / 2 days |
//! | crash before the unlink | capped days noted, days listed | the notes stay (nothing lost, deletion only slower) | - |
//! | crash after the unlink | capped days noted, days gone | the notes stay: no extra age day goes | - |
//! | synced, clock more than 2 days ahead of the newest data (at open or a step) | any | the same state with `ahead` N days: the cap stays in `stable`; D0 kept by age until 7 days of `stable` | at most 2 days per 24 h |
//! | 24 h synced with no step | `suspect` | `stable` | 10 days per pass (no cap unless `ahead`) |
//! | not synced (no time daemon, not Linux) | any | `unsynced` (hold time does not count down) | none |
//!
//! Budget and free-space deletion go on in every state.

use super::state_file::{Ahead, Saved};
use crate::limits::{AGE_BATCH_DAYS, AGE_DAYS_PER_DAY, CAP_WINDOW, RETENTION_JUMP_HOLD, STABLE_SYNC, STEP_MIN};
use crate::model::RetentionClock;
use chrono::{DateTime, NaiveDate, Utc};

/// One reading of the clocks at a pass.
#[derive(Debug, Clone)]
pub(crate) struct Reading {
    /// The time daemon says the clock is in sync.
    pub synced: bool,
    pub wall: DateTime<Utc>,
    /// CLOCK_BOOTTIME in whole seconds.
    pub boot_s: u64,
    pub boot_id: String,
}

/// Seconds that the wall clock moved further than CLOCK_BOOTTIME since `prev` (negative: back).
fn wall_drift_s(prev: &Saved, r: &Reading) -> i64 {
    let wall = (r.wall - prev.wall).num_seconds();
    let boot = r.boot_s as i64 - prev.boot_s as i64;
    wall - boot
}

/// The state after reading `r`. `prev`: the saved state (None: missing file, a new boot).
/// `open_newest`: on the first pass after open, the newest day file before the first record
/// (guard 1); it sets D0 when no `ahead` is running.
pub(crate) fn advance(prev: Option<&Saved>, r: &Reading, open_newest: Option<NaiveDate>) -> Saved {
    let same = prev.filter(|p| p.boot_id == r.boot_id);
    let mut s = prev.cloned().unwrap_or_else(|| Saved::fresh(r));
    let elapsed = same.map_or(0, |p| r.boot_s.saturating_sub(p.boot_s));
    let synced_before = same.is_some_and(|p| p.synced);
    let step = same.is_some_and(|p| wall_drift_s(p, r) > STEP_MIN.as_secs() as i64);
    if same.is_none() {
        // A new boot: the hold time and the capped days carry over, each counted from now.
        s.capped_at.iter_mut().for_each(|t| *t = r.boot_s);
        s.set_clock(RetentionClock::Unsynced, r);
    }
    if synced_before && r.synced {
        s.hold_left_s = s.hold_left_s.saturating_sub(elapsed);
        if let Some(a) = s.ahead.as_mut().filter(|_| s.clock == RetentionClock::Stable) {
            a.stable_s += elapsed;
        }
    }
    s.capped_at.retain(|&t| r.boot_s.saturating_sub(t) < CAP_WINDOW.as_secs());
    if step && s.ahead.is_none() {
        // A running `ahead` keeps its D0 and its stable time (guard 6): the newest day now may
        // be one written at the wrong date (review 0448 f3).
        s.pre_step_newest_day = s.last_newest_day;
        s.ahead = ahead_of(s.pre_step_newest_day, r);
    } else if !step && let Some(d) = open_newest.filter(|_| s.ahead.is_none()) {
        s.pre_step_newest_day = Some(d);
        s.ahead = ahead_of(Some(d), r);
    }
    let next = if !r.synced {
        RetentionClock::Unsynced
    } else if step && synced_before {
        s.hold_left_s = RETENTION_JUMP_HOLD.as_secs();
        RetentionClock::Hold
    } else if s.hold_left_s > 0 {
        RetentionClock::Hold
    } else if matches!(s.clock, RetentionClock::Unsynced | RetentionClock::Hold | RetentionClock::Other) {
        RetentionClock::Suspect
    } else if s.clock == RetentionClock::Suspect && r.boot_s.saturating_sub(s.since_boot_s) >= STABLE_SYNC.as_secs() {
        RetentionClock::Stable
    } else {
        s.clock
    };
    s.set_clock(next, r);
    (s.boot_id, s.wall, s.boot_s, s.synced) = (r.boot_id.clone(), r.wall, r.boot_s, r.synced);
    s
}

/// The `ahead` flag when the clock's today is more than `AGE_DAYS_PER_DAY` days after `d0`.
fn ahead_of(d0: Option<NaiveDate>, r: &Reading) -> Option<Ahead> {
    let days = (r.wall.date_naive() - d0?).num_days();
    (days > i64::from(AGE_DAYS_PER_DAY)).then_some(Ahead { days: days as u32, at: r.wall, stable_s: 0 })
}

/// How many age days this pass may delete, and whether they count in the 24 h cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Allowance {
    pub days: u32,
    pub capped: bool,
}

pub(crate) fn allowance(s: &Saved) -> Allowance {
    let used = u32::try_from(s.capped_at.len()).unwrap_or(u32::MAX);
    let capped = Allowance { days: AGE_DAYS_PER_DAY.saturating_sub(used), capped: true };
    match s.clock {
        RetentionClock::Suspect => capped,
        RetentionClock::Stable if s.ahead.is_some() => capped,
        RetentionClock::Stable => Allowance { days: AGE_BATCH_DAYS, capped: false },
        RetentionClock::Unsynced | RetentionClock::Hold | RetentionClock::Other => Allowance { days: 0, capped: false },
    }
}

/// Counts `n` capped age days reserved now: at the CLOCK_BOOTTIME of the last reading of `s`.
pub(crate) fn note_capped(s: &mut Saved, n: usize) {
    s.capped_at.extend(std::iter::repeat_n(s.boot_s, n));
}

/// The end of a hold on the wall clock.
pub(crate) fn hold_until(s: &Saved) -> Option<DateTime<Utc>> {
    (s.clock == RetentionClock::Hold).then(|| s.wall + chrono::Duration::seconds(s.hold_left_s as i64))
}

#[cfg(test)]
#[path = "clock_state_tests.rs"]
mod tests;
