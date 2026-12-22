//! What no retention rule deletes, also over the budget (ADR 0013 D3 rule 2).

use super::plan::Day;
use crate::limits::{PROTECT_BEFORE_ONSET, PROTECT_OPEN_MAX_DAYS};
use chrono::{DateTime, Days, NaiveDate, Utc};

/// The protected days of one pass.
pub(crate) struct Protect<'a> {
    /// The clock's today: it, the day before it and every later day are kept.
    pub today: NaiveDate,
    /// The live session: its newest day (the file the writer has open) is kept.
    pub live: &'a str,
    pub live_newest: Option<NaiveDate>,
    /// The onset of an open incident of the live session.
    pub incident: Option<DateTime<Utc>>,
}

impl Protect<'_> {
    /// The first and the last day of the open incident that are kept.
    fn incident_days(&self) -> Option<(NaiveDate, NaiveDate)> {
        let onset = self.incident?;
        let first = (onset - chrono::Duration::from_std(PROTECT_BEFORE_ONSET).ok()?).date_naive();
        Some((first, first.checked_add_days(Days::new(u64::from(PROTECT_OPEN_MAX_DAYS) - 1))?))
    }

    /// True when no rule deletes the day, also over the budget: a day of a held claim, yesterday,
    /// today and every later day. A later day is the day file or `.gz` of a clock step forward
    /// (task 0497); it is never deleted by age. That is bounded: a line goes to it only while the
    /// clock stands on that day. In the same run `open_append` continues the file when the clock
    /// steps to that day again; a new open with the clock before that day does not continue it. So
    /// it holds only the lines of the steps and does not fill the disk. It is deletable again once
    /// the real date has passed it (review 0497 r1).
    pub(crate) fn protects(&self, d: &Day) -> bool {
        if d.claimed || self.today.pred_opt().is_none_or(|y| d.day >= y) {
            return true;
        }
        if d.session != self.live {
            return false;
        }
        Some(d.day) == self.live_newest || self.incident_days().is_some_and(|(a, b)| (a..=b).contains(&d.day))
    }
}

/// Marks the days of the live session that a bundle still needs (ADR 0018 D4 rule 2) as held: no
/// rule of this pass deletes them, as a day whose compression claim is held.
pub(crate) fn pending(days: &mut [Day], live: &str, spans: &[(NaiveDate, NaiveDate)]) {
    for d in days.iter_mut().filter(|d| d.session == live) {
        if spans.iter().any(|(a, b)| (*a..=*b).contains(&d.day)) {
            d.claimed = true;
        }
    }
}
