//! Per-minute RTT medians of one interface, for the anomaly detection (`stages::iface_report`).
//!
//! Only the newest minute keeps its raw RTTs. When a sample of a later minute arrives, the open
//! minute closes and keeps only its two medians, so a long session holds two numbers per minute
//! instead of every RTT a second time (the per-hour lists hold them once).
//!
//! Samples of one interface arrive in time order. A sample of an earlier minute (the wall clock
//! stepped back) is not added: the minute it belongs to is already closed or was skipped.

use crate::classify::median_of;
use chrono::{DateTime, Utc};
use std::collections::BTreeMap;

/// RTT medians of one closed minute.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Medians {
    gw: Option<f64>,
    net: Option<f64>,
}

/// The raw RTTs of the open minute.
#[derive(Debug)]
struct Open {
    at: DateTime<Utc>,
    gw: Vec<f64>,
    net: Vec<f64>,
}

/// A time series of per-minute medians.
pub(super) type Series = Vec<(DateTime<Utc>, f64)>;

#[derive(Debug, Default)]
pub(super) struct MinuteRtts {
    closed: BTreeMap<DateTime<Utc>, Medians>,
    open: Option<Open>,
}

impl MinuteRtts {
    /// Adds the RTTs of one tick in the minute `at` (start of the minute).
    pub(super) fn push(&mut self, at: DateTime<Utc>, gw: Option<f64>, net: Option<f64>) {
        if gw.is_none() && net.is_none() {
            return;
        }
        match &mut self.open {
            Some(o) if o.at == at => {}
            Some(o) if o.at > at => return,
            _ => {
                if let Some(mut o) = self.open.take() {
                    self.closed.insert(o.at, Medians { gw: median_of(&mut o.gw), net: median_of(&mut o.net) });
                }
                self.open = Some(Open { at, gw: Vec::new(), net: Vec::new() });
            }
        }
        if let Some(o) = &mut self.open {
            o.gw.extend(gw);
            o.net.extend(net);
        }
    }

    /// The per-minute medians of the router and the internet RTT, in time order. Minutes without
    /// a value of that kind are left out. Sorts the open minute's values in place.
    pub(super) fn series(&mut self) -> (Series, Series) {
        let open = self.open.as_mut().map(|o| (o.at, Medians { gw: median_of(&mut o.gw), net: median_of(&mut o.net) }));
        let all: Vec<(DateTime<Utc>, Medians)> = self.closed.iter().map(|(t, m)| (*t, *m)).chain(open).collect();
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
        for (gw, net) in [(Some(1.0), Some(10.0)), (Some(3.0), None), (Some(2.0), Some(30.0)), (None, Some(20.0))] {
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
    fn a_tick_without_rtt_opens_nothing_and_an_earlier_minute_is_not_reopened() {
        let mut m = MinuteRtts::default();
        m.push(at(0), None, None);
        assert!(m.open.is_none());
        m.push(at(2), Some(1.0), None);
        m.push(at(1), Some(100.0), None);
        assert_eq!(m.series().0, vec![(at(2), 1.0)]);
    }
}
