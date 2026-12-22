//! RTTs of one list of the report (one hour of the day, one band, or under load) as counts per
//! value, for a median or a percentile. The memory has a bound that does not depend on the number
//! of ticks (task 0238).
//!
//! Up to [`MAX_VALUES`] different values the list is exact: it keeps each value as it came (`f32`)
//! and how often. Above that it joins neighbour values: it drops the lowest bit of all values, as
//! often as needed. How many bits it drops depends only on the values and not on their order or on
//! the reads between them, so a live report and a full analysis give the same result.
//!
//! The rates of the router polls (Mbit/s, packets per second) use the same lists (task 0615,
//! `router_acc`). The error is a part of the value, so it holds for them too; the bound of the size
//! holds for any list whose values are within 31 doublings.
//!
//! [`quantile`] reads one or more lists as one, for example all hours of the evening. It adds
//! counts, so it takes no median of medians.

use super::engine::rank;

/// The most different values (entries of 8 bytes) that one list keeps: 32 KiB. A list of one hour
/// of the day holds 3600 ticks of 1 s for each day, so a session of one day stays exact. With 48
/// such lists, a path needs at most about 1.7 MB for its hours, for any session length.
/// Only values outside 0.001 ms to 65 s can need more entries, see [`MAX_DROPPED_BITS`].
const MAX_VALUES: usize = 4096;
/// The most low bits of the 23-bit `f32` mantissa that a list drops. 7 bits stay: 128 steps per
/// doubling. The 26 doublings from 0.001 ms to 65 s then need 3328 values, less than
/// [`MAX_VALUES`]. No probe waits 65 s, so real RTTs never need a coarser step.
const MAX_DROPPED_BITS: u32 = 16;
/// The stated error: a median or a percentile is at most this part (0.4 %) away from the exact one
/// (0.06 ms at 15 ms). Reason: a joined value is read as the middle of its step, and a step is at
/// most 1/128 of the value. It is the limit for RTTs over all 26 doublings; a list whose values
/// are within a factor of 8 has an error of at most 0.05 %, and a list with at most
/// [`MAX_VALUES`] different values has none.
#[cfg(test)]
const MAX_RELATIVE_ERROR: f64 = 1.0 / 256.0;
/// New values wait in a buffer of this many, so the sorted list is rebuilt once per buffer and not
/// once per tick. 4 KiB.
const BUFFER: usize = 1024;

const SIGN: u32 = 1 << 31;

/// The RTTs (ms) of one list. See the module text.
#[derive(Debug, Default)]
pub(super) struct RttCounts {
    /// (value as [`key`], how often), sorted by value, each value once.
    counts: Vec<(u32, u32)>,
    /// Values not in `counts` yet.
    buffer: Vec<u32>,
    /// The low bits that the values in `counts` have lost.
    dropped_bits: u32,
    len: usize,
}

/// The bits of `v` as a number with the order of `f32::total_cmp`.
fn key(v: f32) -> u32 {
    let bits = v.to_bits();
    if bits & SIGN == 0 { bits | SIGN } else { !bits }
}

/// `k` without the `bits` low bits of its value: the value moves toward zero, so the order stays.
fn drop_bits(k: u32, bits: u32) -> u32 {
    let low = (1u32 << bits) - 1;
    if k & SIGN == 0 { k | low } else { k & !low }
}

/// The value that stands for `k`: the middle of its step, or the value itself when no bit is lost.
/// Infinities and NaN have no middle. Zero stays zero: an idle router reports a rate of 0.
fn value(k: u32, dropped_bits: u32) -> f32 {
    let bits = if k & SIGN == 0 { !k } else { k & !SIGN };
    let v = f32::from_bits(bits);
    if dropped_bits == 0 || !v.is_finite() || v == 0.0 {
        return v;
    }
    f32::from_bits(bits | 1 << (dropped_bits - 1))
}

/// Joins equal neighbours of a sorted list and adds their counts.
fn join_equal(counts: &mut Vec<(u32, u32)>) {
    counts.dedup_by(|next, kept| {
        let same = next.0 == kept.0;
        if same {
            kept.1 += next.1;
        }
        same
    });
}

impl RttCounts {
    pub(super) fn push(&mut self, rtt_ms: f64) {
        self.buffer.push(key(rtt_ms as f32));
        self.len += 1;
        if self.buffer.len() >= BUFFER {
            self.settle();
        }
    }

    /// How many RTTs the list holds.
    pub(super) fn len(&self) -> usize {
        self.len
    }

    /// Moves the buffer into the sorted counts, and drops bits while there are too many values.
    fn settle(&mut self) {
        if self.buffer.is_empty() {
            return;
        }
        for k in &mut self.buffer {
            *k = drop_bits(*k, self.dropped_bits);
        }
        self.buffer.sort_unstable();
        let mut all = Vec::with_capacity(self.counts.len() + self.buffer.len());
        let mut old = self.counts.iter().copied().peekable();
        for k in self.buffer.drain(..) {
            while let Some(o) = old.next_if(|o| o.0 <= k) {
                all.push(o);
            }
            all.push((k, 1));
        }
        all.extend(old);
        join_equal(&mut all);
        while all.len() > MAX_VALUES && self.dropped_bits < MAX_DROPPED_BITS {
            self.dropped_bits += 1;
            for c in &mut all {
                c.0 = drop_bits(c.0, self.dropped_bits);
            }
            join_equal(&mut all);
        }
        // A list grows to a power of two, at most MAX_VALUES for real RTTs, and stays there.
        if all.len() > self.counts.capacity() {
            self.counts = Vec::with_capacity(all.len().next_power_of_two());
        }
        self.counts.clear();
        self.counts.extend_from_slice(&all);
    }
}

/// The value at the part `p` (0 to 1) of all RTTs of `lists` together, by the rule of
/// [`rank`]: a value of the list, no mean of two. `None` without an RTT.
pub(super) fn quantile<'a>(lists: impl IntoIterator<Item = &'a mut RttCounts>, p: f64) -> Option<f64> {
    let (mut all, mut n) = (Vec::new(), 0);
    for l in lists {
        l.settle();
        all.extend(l.counts.iter().map(|&(k, count)| (value(k, l.dropped_bits), count)));
        n += l.len;
    }
    all.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut before = rank(n, p)?;
    for (v, count) in all {
        match before.checked_sub(count as usize) {
            Some(rest) => before = rest,
            None => return Some(f64::from(v)),
        }
    }
    None
}

#[cfg(test)]
impl RttCounts {
    /// A list with the values `v`.
    pub(super) fn of(v: impl IntoIterator<Item = f64>) -> Self {
        let mut l = Self::default();
        v.into_iter().for_each(|x| l.push(x));
        l
    }

    /// `rtt_ms` is in the list (a list that dropped no bits).
    pub(super) fn contains(&self, rtt_ms: f64) -> bool {
        let k = key(rtt_ms as f32);
        self.buffer.contains(&k) || self.counts.iter().any(|c| c.0 == k)
    }

    /// The entries that the list has memory for: (values with a count, buffer).
    pub(super) fn entries(&self) -> (usize, usize) {
        (self.counts.capacity(), self.buffer.capacity())
    }
}

#[cfg(test)]
#[path = "rtt_counts_tests.rs"]
mod tests;
