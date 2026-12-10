//! The cut of a long window (ADR 0018 D3 rule 2): the first 10 min after the onset and the last
//! 2 min stay at full rate; the samples of the middle become aggregates per path and step.
//!
//! An aggregate counts facts; it judges nothing (not the outage rule `lw_core::classify::is_bad`):
//! `not_ok_ticks` counts the states other than `ok` and `unknown`, and `top_not_ok` is the most
//! frequent of those states (the first in time on a tie). A path made from a MAC is named by its
//! alias, as in the bundle lines (task 0486, ADR 0018 D5 MAC row).

use super::limits::{BUNDLE_MIDDLE_ROWS, FULL_AFTER_ONSET_S, FULL_BEFORE_TO_S, STEP_MIN_S};
use crate::model::{CutSpan, Envelope, EvidenceAggregate, PathState, Record, Sample, iface_alias};
use chrono::{DateTime, TimeDelta, Utc};
use std::collections::BTreeMap;

/// The middle span of a window, when the window is long enough to have one.
pub(crate) fn middle(from: DateTime<Utc>, to: DateTime<Utc>, onset: DateTime<Utc>) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let a = (onset + TimeDelta::seconds(FULL_AFTER_ONSET_S)).max(from);
    let b = to - TimeDelta::seconds(FULL_BEFORE_TO_S);
    (b > a).then_some((a, b))
}

/// The first step: the larger of 60 s and middle / 720, rounded up to a whole minute.
pub(crate) fn first_step(a: DateTime<Utc>, b: DateTime<Utc>) -> u64 {
    let per_row = ((b - a).num_seconds().max(0) as u64).div_ceil(BUNDLE_MIDDLE_ROWS as u64);
    per_row.div_ceil(STEP_MIN_S).max(1) * STEP_MIN_S
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

#[derive(Default)]
struct Acc {
    ticks: u32,
    states: Vec<PathState>,
    gw: Vec<f64>,
    isp: Vec<f64>,
    net: Vec<f64>,
    dns: Vec<f64>,
}

impl Acc {
    fn add(&mut self, s: &Sample) {
        self.ticks += 1;
        if !matches!(s.state, PathState::Ok | PathState::Unknown) {
            self.states.push(s.state);
        }
        self.gw.extend(s.gw.as_ref().and_then(|p| p.rtt_ms));
        self.isp.extend(s.isp.as_ref().and_then(|p| p.rtt_ms));
        self.net.extend(s.net.rtt_ms);
        self.dns.extend(s.dns.as_ref().and_then(|p| p.rtt_ms));
    }

    fn top_not_ok(&self) -> Option<PathState> {
        let mut count: Vec<(PathState, usize)> = Vec::new();
        for s in &self.states {
            match count.iter_mut().find(|(k, _)| k == s) {
                Some((_, n)) => *n += 1,
                None => count.push((*s, 1)),
            }
        }
        // `max_by_key` keeps the last of equal counts: reverse first so the earliest state wins.
        count.into_iter().rev().max_by_key(|(_, n)| *n).map(|(s, _)| s)
    }

    fn done(self, iface: String, from: DateTime<Utc>, step_s: u64) -> EvidenceAggregate {
        EvidenceAggregate {
            iface,
            from,
            step_s,
            ticks: self.ticks,
            not_ok_ticks: self.states.len() as u32,
            top_not_ok: self.top_not_ok(),
            gw_rtt_ms: median(self.gw),
            isp_rtt_ms: median(self.isp),
            net_rtt_ms: median(self.net),
            dns_rtt_ms: median(self.dns),
        }
    }
}

/// The aggregates of the samples in `a..b` (the middle), per path and step, and the cut span.
pub(crate) fn aggregate(lines: &[Envelope], a: DateTime<Utc>, b: DateTime<Utc>, step_s: u64) -> (Vec<EvidenceAggregate>, CutSpan) {
    let mut acc: BTreeMap<(String, i64), Acc> = BTreeMap::new();
    for e in lines.iter().filter(|e| e.ts > a && e.ts < b) {
        if let Record::Sample(s) = &e.rec {
            let bucket = (e.ts - a).num_seconds() / step_s as i64;
            acc.entry((iface_alias(&s.iface).into_owned(), bucket)).or_default().add(s);
        }
    }
    let rows = acc.into_iter().map(|((iface, k), x)| x.done(iface, a + TimeDelta::seconds(k * step_s as i64), step_s)).collect();
    (rows, CutSpan { from: a, to: b, step_s })
}
