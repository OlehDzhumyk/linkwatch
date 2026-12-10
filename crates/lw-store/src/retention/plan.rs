//! The deletions of one retention pass, decided from a file list (ADR 0013 D2, D3 rule 4). Pure:
//! no IO and no clock; `super::pass` lists the files and unlinks what this returns.
//!
//! Order: age (from the reference day of guard 1, by the clock allowance of guard 2), the bundle
//! age and share ([`super::bundles`]), then the budget, then free space. Unit: one UTC day of one session, all its stream files. Oldest day
//! first over all sessions; for the same day the session that stopped first.

use super::bundles::{self, Bundle};
use super::protect::Protect;
use crate::limits::FREE_MARGIN_BYTES;
use crate::model::{Retention, RetentionRule};
use chrono::{Days, NaiveDate};

/// All stream files of one UTC day of one session.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Day {
    pub session: String,
    pub day: NaiveDate,
    /// File lengths on disk.
    pub disk: u64,
    /// Bytes for the budget: a `.jsonl.gz` at its length, a plain `.jsonl` at its length divided
    /// by `GZ_RATIO_EST` (ADR 0013 D2 rule 5).
    pub budget: u64,
    /// A file of the day is claimed by a compression: skipped in this pass.
    pub claimed: bool,
    /// The newest day of the session (order: the session that stopped first goes first).
    pub session_last: NaiveDate,
}

/// The age days this pass may delete (`clock_state::allowance`), and D0 of the `ahead` flag
/// (ADR 0013 D3 guard 6): `keep` it by age while the 7 stable days run.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AgeLimit {
    pub days: u32,
    pub d0: Option<NaiveDate>,
    pub keep_d0: bool,
    /// The bundle age rule may run: clock state `stable`, not capped (round 2d).
    pub bundles: bool,
}

pub(crate) struct Input<'a> {
    pub cfg: &'a Retention,
    pub min_free_bytes: u64,
    pub days: &'a [Day],
    /// The written bundles of the data dir (round 2d).
    pub bundles: &'a [Bundle],
    /// The other files of the data dir (meta, summary, heartbeat, state file), for the budget.
    pub other_bytes: u64,
    pub protect: Protect<'a>,
    /// The newest day file of guard 1 (the list taken at open, or the current one after an hour).
    pub newest: Option<NaiveDate>,
    pub age: AgeLimit,
    pub free: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Plan {
    /// Indexes into `Input::days`, in deletion order.
    pub delete: Vec<(usize, RetentionRule)>,
    /// Unprotected days older than the age limit that stay after this pass.
    pub age_backlog_days: u32,
    /// Of them, days older than `AgeLimit::d0` (the `ahead` flag ends at 0).
    pub backlog_before_d0: u32,
    /// Budget bytes after the pass when they stay above `max_bytes`.
    pub over_budget_bytes: Option<u64>,
    /// Indexes into `Input::bundles`, in deletion order.
    pub bundles: Vec<(usize, RetentionRule)>,
    /// A bundle is over its age limit, and the clock state allows no age deletion now.
    pub bundle_age_waits: bool,
}

/// The reference day of the age rule: the earlier of the clock's today and the newest day file
/// plus one (ADR 0013 D3 guard 1). A clock wrong forward then makes nothing more old.
pub(crate) fn reference_day(today: NaiveDate, newest: Option<NaiveDate>) -> NaiveDate {
    newest.and_then(|d| d.succ_opt()).map_or(today, |d| d.min(today))
}

pub(crate) fn plan(i: &Input) -> Plan {
    let mut out = Plan::default();
    if !i.cfg.is_on() {
        return out;
    }
    let mut order: Vec<usize> = (0..i.days.len()).filter(|&k| !i.protect.protects(&i.days[k])).collect();
    order.sort_by(|&a, &b| {
        let (x, y) = (&i.days[a], &i.days[b]);
        (x.day, x.session_last, &x.session).cmp(&(y.day, y.session_last, &y.session))
    });
    let mut gone = vec![false; i.days.len()];
    let mut bundles_gone = vec![false; i.bundles.len()];
    let old = age(i, &order, &mut gone, &mut out);
    bundles::age(i, &mut bundles_gone, &mut out);
    bundles::share(i, &mut bundles_gone, &mut out);
    let mut total = i.other_bytes + i.days.iter().map(|d| d.budget).sum::<u64>() + bundles::left(i, &bundles_gone);
    total -= out.delete.iter().map(|&(k, _)| i.days[k].budget).sum::<u64>();
    if i.cfg.max_bytes > 0 {
        for &k in &order {
            if total <= i.cfg.max_bytes {
                break;
            }
            if !gone[k] {
                (gone[k], total) = (true, total - i.days[k].budget);
                out.delete.push((k, RetentionRule::Budget));
            }
        }
        total = bundles::budget(i, &mut bundles_gone, &mut out, total);
        out.over_budget_bytes = (total > i.cfg.max_bytes).then_some(total);
    }
    free_space(i, &order, (&mut gone, &mut bundles_gone), &mut out);
    for k in old.into_iter().filter(|&k| !gone[k]) {
        out.age_backlog_days += 1;
        out.backlog_before_d0 += u32::from(i.age.d0.is_some_and(|d0| i.days[k].day < d0));
    }
    out
}

/// Age: unprotected days before `reference - max_age_days`, oldest first, at most the allowance.
/// Returns the old days that it keeps (the backlog before the other rules).
fn age(i: &Input, order: &[usize], gone: &mut [bool], out: &mut Plan) -> Vec<usize> {
    let reference = reference_day(i.protect.today, i.newest);
    let cutoff = reference.checked_sub_days(Days::new(u64::from(i.cfg.max_age_days)));
    let (Some(cutoff), true) = (cutoff, i.cfg.max_age_days > 0) else {
        return Vec::new();
    };
    let mut left = i.age.days;
    let mut kept = Vec::new();
    for &k in order.iter().filter(|&&k| i.days[k].day < cutoff) {
        if left > 0 && !(i.age.keep_d0 && Some(i.days[k].day) == i.age.d0) {
            left -= 1;
            gone[k] = true;
            out.delete.push((k, RetentionRule::Age));
        } else {
            kept.push(k);
        }
    }
    kept
}

/// Free space below `min_free_bytes`: oldest unprotected days, then read bundles, until
/// `min_free_bytes` plus the margin is free. The bytes of the earlier deletions count.
fn free_space(i: &Input, order: &[usize], (gone, bundles_gone): (&mut [bool], &mut [bool]), out: &mut Plan) {
    let Some(free) = i.free.filter(|&f| f < i.min_free_bytes) else {
        return;
    };
    let need = i.min_free_bytes + FREE_MARGIN_BYTES - free;
    let mut freed: u64 = out.delete.iter().map(|&(k, _)| i.days[k].disk).sum();
    freed += out.bundles.iter().map(|&(k, _)| i.bundles[k].bytes).sum::<u64>();
    for &k in order {
        if freed >= need {
            break;
        }
        if !gone[k] {
            (gone[k], freed) = (true, freed + i.days[k].disk);
            out.delete.push((k, RetentionRule::FreeSpace));
        }
    }
    bundles::free_space(i, bundles_gone, out, need, freed);
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
