//! The "Best vs worst point" finding. It reads measured points only: a point with no measured
//! time has availability 0.0 that nobody measured, so it is never best and never worst. A point
//! with a polluted observer is never ranked (rule M15, `super::trust`).

use super::SessionRow;
use crate::model::Msg;
use std::collections::BTreeSet;

/// Text of an unmeasured cell in the Markdown tables.
pub(super) const NO_DATA: &str = "no data";

/// An availability gap below this many percentage points is not worth a finding.
const MIN_AVAIL_GAP_PCT: f64 = 0.05;
/// An outage-rate gap below this many outages per hour is not worth a finding.
const MIN_OUTAGE_RATE_GAP: f64 = 0.1;

/// The finding for the best and the worst measured point, or `None` when they do not differ.
/// `polluted` holds the indexes of the rows that are not ranked.
pub(super) fn finding(rows: &[SessionRow], polluted: &BTreeSet<usize>) -> Option<Msg> {
    let measured: Vec<&SessionRow> = rows.iter().enumerate().filter(|(i, r)| r.measured && !polluted.contains(i)).map(|(_, r)| r).collect();
    if measured.len() < 2 {
        return None;
    }
    let top = measured.iter().max_by(|a, b| a.availability_pct.total_cmp(&b.availability_pct))?;
    let low = measured.iter().min_by(|a, b| a.availability_pct.total_cmp(&b.availability_pct))?;
    let differs =
        top.availability_pct - low.availability_pct > MIN_AVAIL_GAP_PCT || low.outages_per_h > top.outages_per_h + MIN_OUTAGE_RATE_GAP;
    if top.id == low.id || !differs {
        return None;
    }
    Some(crate::msg!(
        "cf_best_worst",
        "Best vs worst point: {best} ({ba}% avail, {bo} outages/h) vs {worst} ({wa}% avail, {wo} outages/h).",
        best = top.label,
        ba = format!("{:.2}", top.availability_pct),
        bo = format!("{:.2}", top.outages_per_h),
        worst = low.label,
        wa = format!("{:.2}", low.availability_pct),
        wo = format!("{:.2}", low.outages_per_h)
    ))
}
