//! The times of the host alerts that count for the canary mark (task 0753).
//!
//! They have their own list: in the shared event list, 2000 events of another source push an
//! alert out, and the mark then calls the canary healthy.

use chrono::{DateTime, TimeDelta, Utc};
use std::collections::VecDeque;

/// Of three alerts within this time, the middle one is redundant. The shortest window that the
/// mark reads is this long (30 s before a moment to 15 s after it, `lw_core::analyze::HOST_NEAR_*`),
/// so a window with the middle alert also holds the first or the last one. `lw-live` does not
/// import `lw-core`: `lw-run` checks at compile time that the two agree.
pub const HOST_ALERT_THIN_S: i64 = 45;

/// Most times kept: 12 KiB, also for a run of 30 days. Three neighbours are more than
/// [`HOST_ALERT_THIN_S`] apart, so a full list goes back 6 hours or more, however many alerts come.
/// The mark is read about 60 s after the end of an outage. Only a few times are newer than its
/// window, so an outage that loses its oldest times still holds newer ones: never healthy.
pub const HOST_ALERTS_KEPT: usize = 1024;

/// The times, in the order of their arrival. A clock step can put a later alert at an earlier time.
#[derive(Debug, Clone, Default)]
pub struct HostAlertTimes(VecDeque<DateTime<Utc>>);

impl HostAlertTimes {
    /// Adds an alert at `at`. Any window of [`HOST_ALERT_THIN_S`] or longer that holds a left-out
    /// time still holds a kept one.
    pub fn push(&mut self, at: DateTime<Utc>) {
        self.0.push_back(at);
        if let Some(first) = self.0.len().checked_sub(3) {
            let mut last = [first, first + 1, first + 2];
            last.sort_by_key(|i| self.0[*i]);
            let [lo, middle, hi] = last;
            if self.0[hi] - self.0[lo] <= TimeDelta::seconds(HOST_ALERT_THIN_S) {
                self.0.remove(middle);
            }
        }
        while self.0.len() > HOST_ALERTS_KEPT {
            self.0.pop_front();
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = DateTime<Utc>> + '_ {
        self.0.iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
    }

    fn list(times: &[i64]) -> HostAlertTimes {
        let mut l = HostAlertTimes::default();
        times.iter().for_each(|s| l.push(t(*s)));
        l
    }

    /// Every window that the mark can read gives the same answer with the list as with all alerts,
    /// also for alerts at the same second and for clock steps in both directions.
    #[test]
    fn a_window_holds_a_kept_time_exactly_when_it_holds_an_alert() {
        let cases: [&[i64]; 7] = [
            &[10],
            &[0, 45, 90, 135],
            &[0, 0, 0, 1, 2, 3, 44, 45, 46, 47, 100],
            &[0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120],
            &[100, 110, 120, 20, 30, 40, 50, 60],
            &[0, 5, 10, 200, 205, 210, 7, 12, 208],
            &[60, 30, 50, 40, 45, 0, 90, 44],
        ];
        for all in cases {
            let kept = list(all);
            for from in -60..=250 {
                for len in [HOST_ALERT_THIN_S, HOST_ALERT_THIN_S + 1, 100] {
                    let near = |x: DateTime<Utc>| x >= t(from) && x <= t(from + len);
                    let want = all.iter().any(|s| near(t(*s)));
                    assert_eq!(kept.iter().any(near), want, "{all:?}: window {from} s, {len} s long");
                }
            }
        }
    }

    #[test]
    fn a_flood_of_host_alerts_keeps_the_list_bounded_and_its_newest_hours() {
        let day = 24 * 3600;
        let l = list(&(0..=30 * day).step_by(10).collect::<Vec<_>>());
        assert_eq!(l.iter().count(), HOST_ALERTS_KEPT);
        assert_eq!(l.iter().last(), Some(t(30 * day)));
        assert!(l.iter().next().unwrap() <= t(30 * day - 6 * 3600), "a full list goes back 6 h");
    }
}
