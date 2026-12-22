//! The load of this host on the air: a survey reading in its time says nothing about other senders.

use super::limits::{OWN_LOAD_BPS, OWN_LOAD_BUCKET_S};
use chrono::{DateTime, Utc};

/// The load in one bucket of [`OWN_LOAD_BUCKET_S`].
#[derive(Clone, Copy)]
struct Bucket {
    index: i64,
    /// Bytes per second over the bucket.
    rate: f64,
    /// Our own speed test, scan or scan tail ran in it.
    active: bool,
}

/// The buckets with own load of one path. It keeps only those, so a quiet session keeps nothing.
#[derive(Default)]
pub(in crate::analyze) struct OwnLoad {
    open: Option<Bucket>,
    loud: Vec<i64>,
}

impl OwnLoad {
    /// Counts one tick at `ts`: `bytes` in `interval_s`, and whether our own test or scan ran.
    pub(in crate::analyze) fn feed(&mut self, ts: DateTime<Utc>, bytes: u64, interval_s: f64, active: bool) {
        let index = ts.timestamp().div_euclid(OWN_LOAD_BUCKET_S);
        if self.open.is_none_or(|b| b.index != index) {
            self.loud.extend(self.open_loud());
            self.open = Some(Bucket { index, rate: 0.0, active: false });
        }
        if let Some(b) = &mut self.open {
            b.rate += bytes as f64 / interval_s.max(OWN_LOAD_BUCKET_S as f64);
            b.active |= active;
        }
    }

    fn open_loud(&self) -> Option<i64> {
        self.open.filter(|b| b.active || b.rate >= OWN_LOAD_BPS).map(|b| b.index)
    }

    /// The loud buckets up to now, also the open one, in no order.
    pub(super) fn buckets(&self) -> impl Iterator<Item = i64> + '_ {
        self.loud.iter().copied().chain(self.open_loud())
    }
}

/// Whether one of the sorted `loud` buckets touches the reading of `interval_ms` that ends at `ts`.
pub(super) fn covers(loud: &[i64], ts: DateTime<Utc>, interval_ms: u32) -> bool {
    let (end, len) = (ts.timestamp_millis(), OWN_LOAD_BUCKET_S * 1000);
    let first = (end - i64::from(interval_ms)).div_euclid(len);
    let last = (end - 1).div_euclid(len);
    loud.get(loud.partition_point(|b| *b < first)).is_some_and(|b| *b <= last)
}
