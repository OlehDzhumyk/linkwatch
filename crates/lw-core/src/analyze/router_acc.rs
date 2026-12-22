//! What the analysis keeps of the router polls (task 0615): counts, rates as counts per value, and
//! the changes of state. The memory does not grow with the number of polls.
//!
//! The result is that of all polls in time order, also when they arrive in another order (a clock
//! step back) and when a report is made between them. Limit: see [`ORDER_WINDOW_H`].

use super::rtt_counts::RttCounts;
use super::stages::windows::{ROUTER_WAN_DOWN_WINDOW_S, Span};
use super::*;
use std::collections::VecDeque;

/// A router uptime that goes back by more than this is a reboot (uptime is polled slowly, so a
/// small step back is a counter wobble).
/// Engineering estimate: the router poll interval is about 10 s.
const UPTIME_RESET_SLACK_S: u64 = 30;
/// Two WAN-down polls at most this far apart are one span. Each window that asks for a WAN-down
/// poll is at least this long ([`ROUTER_WAN_DOWN_WINDOW_S`] before the episode and after it). So a
/// window that touches a span holds one of its polls, and the span gives the answer of the polls.
const WAN_DOWN_JOIN_S: i64 = 2 * ROUTER_WAN_DOWN_WINDOW_S;
/// The uptimes of this many hours before the newest one stay as polled, because a poll with an
/// earlier time can still come between them. The store reads a stream day by day, and a day file
/// holds times of its own day and, after a clock step back, of the day before: less than 48 h.
/// An uptime that comes even later than this (the clock was days wrong) and is older than one
/// that is already compared is not compared.
const ORDER_WINDOW_H: i64 = 48;

/// The router polls of a session.
#[derive(Default)]
pub(super) struct RouterAcc {
    pub(super) samples: u64,
    pub(super) model: Latest<String>,
    pub(super) link_down_mbps: Latest<f64>,
    pub(super) bytes_saturated: bool,
    pub(super) wan_rx_mbps: RttCounts,
    pub(super) wan_rx_pps: RttCounts,
    pub(super) wan_tx_pps: RttCounts,
    /// Polls at which the router said its WAN was not up.
    pub(super) wan_down_samples: u64,
    /// The same polls as spans (first, last), sorted; see [`WAN_DOWN_JOIN_S`].
    pub(super) wan_down: Vec<Span>,
    uptimes: Uptimes,
}

/// The value with the newest time; of two at the same time, the one that came last.
#[derive(Default)]
pub(super) struct Latest<T>(Option<(DateTime<Utc>, T)>);

impl<T: Clone> Latest<T> {
    /// Takes the value of the poll at `at`; `None` (not known) replaces nothing.
    fn take(&mut self, at: DateTime<Utc>, v: Option<&T>) {
        if let Some(v) = v
            && self.0.as_ref().is_none_or(|(t, _)| *t <= at)
        {
            self.0 = Some((at, v.clone()));
        }
    }

    pub(super) fn get(&self) -> Option<T> {
        self.0.as_ref().map(|(_, v)| v.clone())
    }
}

impl RouterAcc {
    /// Takes the poll at `at`. A value that the router did not report changes nothing.
    pub(super) fn push(&mut self, at: DateTime<Utc>, r: &RouterSample) {
        self.samples += 1;
        self.model.take(at, r.model.as_ref());
        self.link_down_mbps.take(at, r.link_down_mbps.as_ref());
        self.bytes_saturated |= r.bytes_saturated;
        for (list, rate) in
            [(&mut self.wan_rx_mbps, r.wan_rx_mbps), (&mut self.wan_rx_pps, r.wan_rx_pps), (&mut self.wan_tx_pps, r.wan_tx_pps)]
        {
            if let Some(v) = rate {
                list.push(v);
            }
        }
        if r.wan_down() {
            self.wan_down_samples += 1;
            add_to_spans(&mut self.wan_down, at);
        }
        if let Some(u) = r.uptime_s {
            self.uptimes.push(at, u);
        }
    }

    /// Estimated boot times of the router reboots (uptime went back), sorted.
    pub(super) fn reboots(&self) -> Vec<DateTime<Utc>> {
        self.uptimes.reboots()
    }

    /// The entries that the lists hold: the uptimes in the order window, the reboots, the WAN-down
    /// spans, and the room of the three rate lists. No `..`: a new field must be sorted in here.
    #[cfg(test)]
    pub(super) fn entries(&self) -> [usize; 4] {
        // One value each: the counts, the flag and the latest values.
        let Self {
            samples: _,
            model: _,
            link_down_mbps: _,
            bytes_saturated: _,
            wan_down_samples: _,
            wan_rx_mbps,
            wan_rx_pps,
            wan_tx_pps,
            wan_down,
            uptimes,
        } = self;
        let Uptimes { recent, compared: Compared { last: _, reboots } } = uptimes;
        let rates = [wan_rx_mbps, wan_rx_pps, wan_tx_pps].map(RttCounts::entries);
        [recent.len(), reboots.len(), wan_down.len(), rates.iter().map(|(counts, buffer)| counts + buffer).sum()]
    }
}

/// Adds the time `at` to the sorted `spans`: it joins every span at most [`WAN_DOWN_JOIN_S`] away.
fn add_to_spans(spans: &mut Vec<Span>, at: DateTime<Utc>) {
    let join = Duration::seconds(WAN_DOWN_JOIN_S);
    let from = spans.partition_point(|s| s.1 < at - join);
    let to = from + spans[from..].partition_point(|s| s.0 <= at + join);
    let joined = spans[from..to].iter().fold((at, at), |all, s| (all.0.min(s.0), all.1.max(s.1)));
    spans.splice(from..to, [joined]);
}

/// The uptimes in time order: the newest ones as polled, the older ones as the reboots they show.
#[derive(Default)]
struct Uptimes {
    /// Sorted by time; equal times in the order they came.
    recent: VecDeque<(DateTime<Utc>, u64)>,
    compared: Compared,
}

/// Uptimes that were compared, each with the one before it.
#[derive(Default, Clone)]
struct Compared {
    last: Option<(DateTime<Utc>, u64)>,
    /// Boot time of each reboot: the time of the first poll after it minus its uptime.
    reboots: Vec<DateTime<Utc>>,
}

impl Compared {
    fn add(&mut self, (at, uptime): (DateTime<Utc>, u64)) {
        if self.last.is_some_and(|(t, _)| at < t) {
            return;
        }
        if self.last.is_some_and(|(_, before)| uptime + UPTIME_RESET_SLACK_S < before) {
            self.reboots.push(at - Duration::seconds(uptime as i64));
        }
        self.last = Some((at, uptime));
    }
}

impl Uptimes {
    fn push(&mut self, at: DateTime<Utc>, uptime: u64) {
        let i = self.recent.partition_point(|(t, _)| *t <= at);
        self.recent.insert(i, (at, uptime));
        let Some(&(newest, _)) = self.recent.back() else { return };
        let order_window = Duration::hours(ORDER_WINDOW_H);
        while let Some(old) = self.recent.pop_front_if(|(t, _)| newest - *t > order_window) {
            self.compared.add(old);
        }
    }

    fn reboots(&self) -> Vec<DateTime<Utc>> {
        let mut all = self.compared.clone();
        self.recent.iter().for_each(|u| all.add(*u));
        all.reboots.sort_unstable();
        all.reboots
    }
}

#[cfg(test)]
#[path = "router_acc_tests.rs"]
mod tests;
