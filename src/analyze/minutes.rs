//! Per-minute RTT medians of one interface, for the anomaly detection (`stages::iface_report`).
//!
//! Only the newest minute keeps its raw RTTs. When a sample of a later minute arrives, the open
//! minute closes and keeps only its two medians, so a long session holds two numbers per minute
//! instead of every RTT a second time (the per-hour lists hold them once).
//!
//! Samples of one interface arrive in time order. A sample of an earlier minute (the wall clock
//! stepped back) closes the open minute and opens the earlier one again. If that minute was
//! closed before, each old median comes back once for every value it was made of (a closed minute
//! keeps its value counts too). The raw RTTs are gone, so the new median is an estimate, but the
//! old values keep their weight against the new ones. The copies are bounded by the number of
//! ticks in one minute. In-order data never takes this path.

use crate::classify::median;
use chrono::{DateTime, Utc};
use std::collections::BTreeMap;

/// RTT medians of one closed minute.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Medians {
    gw: Option<f64>,
    net: Option<f64>,
}

/// One closed minute: its medians and how many values each is made of.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Closed {
    m: Medians,
    gw_n: usize,
    net_n: usize,
}

/// `n` copies of a closed median: the values of a re-opened minute, weighted by their count.
fn weighted(median: Option<f64>, n: usize) -> Vec<f64> {
    median.map(|v| vec![v; n]).unwrap_or_default()
}

/// The raw RTTs of the open minute.
#[derive(Debug)]
struct Open {
    at: DateTime<Utc>,
    gw: Vec<f64>,
    net: Vec<f64>,
}

impl Open {
    fn medians(&self) -> Medians {
        Medians { gw: median(self.gw.iter().copied()), net: median(self.net.iter().copied()) }
    }
}

/// A time series of per-minute medians.
pub(super) type Series = Vec<(DateTime<Utc>, f64)>;

#[derive(Debug, Default)]
pub(super) struct MinuteRtts {
    closed: BTreeMap<DateTime<Utc>, Closed>,
    open: Option<Open>,
}

impl MinuteRtts {
    /// Adds the RTTs of one tick in the minute `at` (start of the minute).
    pub(super) fn push(&mut self, at: DateTime<Utc>, gw: Option<f64>, net: Option<f64>) {
        if gw.is_none() && net.is_none() {
            return;
        }
        if self.open.as_ref().is_none_or(|o| o.at != at) {
            self.close_open();
            let was = self.closed.remove(&at).unwrap_or_default();
            self.open = Some(Open { at, gw: weighted(was.m.gw, was.gw_n), net: weighted(was.m.net, was.net_n) });
        }
        if let Some(o) = &mut self.open {
            // A non-finite RTT does not count (`median` drops it): it must not add to the count.
            o.gw.extend(gw.filter(|v| v.is_finite()));
            o.net.extend(net.filter(|v| v.is_finite()));
        }
    }

    /// Closes the open minute: it keeps only its medians.
    fn close_open(&mut self) {
        if let Some(o) = self.open.take() {
            self.closed.insert(o.at, Closed { m: o.medians(), gw_n: o.gw.len(), net_n: o.net.len() });
        }
    }

    /// The per-minute medians of the router and the internet RTT, in time order. Minutes without
    /// a value of that kind are left out.
    pub(super) fn series(&self) -> (Series, Series) {
        let open = self.open.as_ref().map(|o| (o.at, o.medians()));
        let mut all: Vec<(DateTime<Utc>, Medians)> = self.closed.iter().map(|(t, c)| (*t, c.m)).chain(open).collect();
        // The open minute is the newest, unless the clock stepped back. The data is nearly sorted.
        all.sort_by_key(|(t, _)| *t);
        let pick = |f: fn(&Medians) -> Option<f64>| all.iter().filter_map(|(t, m)| f(m).map(|v| (*t, v))).collect();
        (pick(|m| m.gw), pick(|m| m.net))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(min: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + 60 * min, 0).unwrap()
    }

    #[test]
    fn closed_minutes_keep_the_median_of_their_values() {
        let mut m = MinuteRtts::default();
        // A NaN RTT (a broken sample) does not count: with it, minute 0 would give 2.5.
        let ticks = [(Some(1.0), Some(10.0)), (Some(3.0), None), (Some(f64::NAN), None), (Some(2.0), Some(30.0)), (None, Some(20.0))];
        for (gw, net) in ticks {
            m.push(at(0), gw, net);
        }
        m.push(at(1), Some(5.0), None);
        m.push(at(1), Some(7.0), None);
        let (gw, net) = m.series();
        assert_eq!(gw, vec![(at(0), 2.0), (at(1), 6.0)]);
        assert_eq!(net, vec![(at(0), 20.0)], "a minute without internet RTT is left out");
        // The open minute stays open: a later value still counts.
        m.push(at(1), Some(9.0), None);
        assert_eq!(m.series().0, vec![(at(0), 2.0), (at(1), 7.0)]);
        assert_eq!(m.closed.len(), 1);
    }

    #[test]
    fn a_tick_without_rtt_opens_nothing() {
        let mut m = MinuteRtts::default();
        m.push(at(0), None, None);
        assert!(m.open.is_none());
        m.push(at(0), None, Some(1.0));
        assert!(m.open.is_some());
    }

    #[test]
    fn samples_of_an_earlier_minute_after_a_clock_step_back_are_merged() {
        let mut m = MinuteRtts::default();
        // Minute 1 closes with three values (median 2); a NaN does not count.
        for v in [1.0, 2.0, 3.0, f64::NAN] {
            m.push(at(1), Some(v), None);
        }
        m.push(at(2), Some(10.0), None);
        // The wall clock stepped back by two minutes.
        m.push(at(0), Some(4.0), Some(8.0));
        m.push(at(1), Some(5.0), None);
        let (gw, net) = m.series();
        // Its old median counts three times against the one new value: median of [2, 2, 2, 5]. As
        // one value, the old median would give 3.5.
        assert_eq!(gw, vec![(at(0), 4.0), (at(1), 2.0), (at(2), 10.0)], "minute 1: its old median, weighted, and the new value");
        assert_eq!(net, vec![(at(0), 8.0)]);
        // The clock goes on: minute 2 still holds its value.
        m.push(at(2), Some(20.0), None);
        assert_eq!(m.series().0, vec![(at(0), 4.0), (at(1), 2.0), (at(2), 15.0)]);
    }
}
