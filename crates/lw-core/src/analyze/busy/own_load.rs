//! The load of this host on the air: a survey reading in its time says nothing about other senders.
//! A reading in a time without traffic counters says that neither: "not read" is not "no traffic".

use super::limits::{OWN_LOAD_BPS, OWN_LOAD_BUCKET_S};
use crate::classify::carrier_of;
use crate::model::Sample;
use chrono::{DateTime, Utc};

/// The load in one bucket of [`OWN_LOAD_BUCKET_S`].
#[derive(Clone, Copy)]
struct Bucket {
    index: i64,
    /// Bytes per second over the bucket, of the counters that were read: the load is at least this.
    rate: f64,
    /// Our own speed test, scan or scan tail ran in it.
    active: bool,
    /// A tick of it has no traffic counters.
    unread: bool,
}

/// The buckets with own load of one path, and the ones that cannot tell. It keeps only those, so a
/// quiet session keeps nothing.
#[derive(Default)]
pub(in crate::analyze) struct OwnLoad {
    open: Option<Bucket>,
    loud: Vec<i64>,
    unknown: Vec<i64>,
}

impl OwnLoad {
    /// Counts one tick at `ts` of `interval_s`, and whether our own test or scan ran.
    pub(in crate::analyze) fn feed(&mut self, ts: DateTime<Utc>, s: &Sample, interval_s: f64, active: bool) {
        let index = ts.timestamp().div_euclid(OWN_LOAD_BUCKET_S);
        if self.open.is_none_or(|b| b.index != index) {
            self.loud.extend(self.open_loud());
            self.unknown.extend(self.open_unknown());
            self.open = Some(Bucket { index, rate: 0.0, active: false, unread: false });
        }
        if let Some(b) = &mut self.open {
            // A counter that nobody read adds nothing here, and `is_unread` marks the bucket.
            let read = [s.rx_delta, s.tx_delta].into_iter().flatten().fold(0, u64::saturating_add);
            b.rate += read as f64 / interval_s.max(OWN_LOAD_BUCKET_S as f64);
            b.active |= active;
            b.unread |= is_unread(s);
        }
    }

    fn open_loud(&self) -> Option<i64> {
        self.open.filter(|b| b.active || b.rate >= OWN_LOAD_BPS).map(|b| b.index)
    }

    fn open_unknown(&self) -> Option<i64> {
        self.open.filter(|b| b.unread).map(|b| b.index)
    }

    /// The loud buckets up to now, also the open one, in no order.
    pub(super) fn loud(&self) -> impl Iterator<Item = i64> + '_ {
        self.loud.iter().copied().chain(self.open_loud())
    }

    /// The buckets up to now with a tick without traffic counters, in no order.
    pub(super) fn unknown(&self) -> impl Iterator<Item = i64> + '_ {
        self.unknown.iter().copied().chain(self.open_unknown())
    }
}

/// Nobody read the traffic counters of this tick: a direction has no byte count. A line of a Linux
/// session can have 0 bytes then, but no packet count: our own probes send bytes in each tick of a
/// path with link, so 0 bytes without a packet count is "not read" too. A path that is known to have
/// no link sends nothing.
fn is_unread(s: &Sample) -> bool {
    let missing = s.rx_delta.is_none() || s.tx_delta.is_none();
    let zero = s.pkt_delta.is_none() && s.rx_delta == Some(0) && s.tx_delta == Some(0);
    carrier_of(s) != Some(false) && (missing || zero)
}

/// Whether one of the sorted buckets `held` touches the reading of `interval_ms` that ends at `ts`.
pub(super) fn covers(held: &[i64], ts: DateTime<Utc>, interval_ms: u32) -> bool {
    let (end, len) = (ts.timestamp_millis(), OWN_LOAD_BUCKET_S * 1000);
    let first = (end - i64::from(interval_ms)).div_euclid(len);
    let last = (end - 1).div_euclid(len);
    held.get(held.partition_point(|b| *b < first)).is_some_and(|b| *b <= last)
}
