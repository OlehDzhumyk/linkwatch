//! When a trace or a PMTU probe of a path is due (task 0226, docs/design/path-trace.md §2 and §4).
//! Pure: the tick loop gives the facts of each path and whether `deep` is in force; the requests go
//! to the trace task without a wait ([`crate::trace_task::TraceQueue`]).
//!
//! Two clocks (review 0226 f8, task 0483): every gap (trace, baseline, PMTU, the start of `deep`)
//! runs on the boot clock, so a step of the wall clock never blocks or hurries a trace; the onset
//! and the UTC day of the day cap come from the wall clock, as the spec says.

use super::limits::{TRACE_BASELINE_FIRST_S, TRACE_BASELINE_S, TRACE_MAX_PER_DAY, TRACE_MIN_GAP_S, TRACE_TRIGGER_TICKS};
use crate::live::LiveSnapshot;
use crate::model::{LinkState, PathState, PmtuTrigger, TraceTrigger};
use chrono::{DateTime, NaiveDate, Utc};
use std::collections::HashMap;
use std::time::Duration;

/// A limit of `limits` in seconds as a span of the boot clock.
fn secs(n: i64) -> Duration {
    Duration::from_secs(n.unsigned_abs())
}

/// The time of one tick on both clocks.
#[derive(Debug, Clone, Copy)]
struct Now {
    wall: DateTime<Utc>,
    /// The boot clock: it never steps.
    mono: Duration,
}

impl Now {
    /// At least `gap_s` passed since `last` on the boot clock (or there was none).
    fn after(&self, last: Option<Duration>, gap_s: i64) -> bool {
        last.is_none_or(|l| self.mono.saturating_sub(l) >= secs(gap_s))
    }
}

/// The link facts that a PMTU probe follows: a change of one of them with the link up is a link change.
type LinkKey = (bool, bool, bool, Option<std::net::Ipv4Addr>, Option<u8>, Option<std::net::Ipv4Addr>);

/// The facts of one path in one tick.
#[derive(Debug, Clone)]
pub(crate) struct PathFacts {
    pub iface: String,
    /// The state of this tick alone.
    pub inst: PathState,
    /// The gateway answered in this tick.
    pub gw_ok: bool,
    /// `None`: nobody read the link in this tick.
    pub link: Option<LinkKey>,
}

impl PathFacts {
    pub(crate) fn new(iface: &str, inst: PathState, gw_ok: bool, link: Option<&LinkState>) -> Self {
        Self { iface: iface.to_owned(), inst, gw_ok, link: link.map(super::link_key) }
    }

    /// Bad beyond the router (spec §2.2 item 1): `isp_down`, `wan_down`, or `degraded` with an
    /// answer from the gateway in the same tick.
    fn beyond_router(&self) -> bool {
        matches!(self.inst, PathState::IspDown | PathState::WanDown) || (self.inst == PathState::Degraded && self.gw_ok)
    }

    /// The path can carry a PMTU probe. Not known for an unread link: the probe waits for a read one.
    fn usable(&self) -> bool {
        self.link.is_some_and(|(present, up, carrier, ipv4, _, _)| present && up && carrier && ipv4.is_some())
    }
}

/// What the trace task runs.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TraceJob {
    Trace { trigger: TraceTrigger, onset: Option<DateTime<Utc>>, state: Option<PathState> },
    Pmtu(PmtuTrigger),
}

/// One request of the tick loop to the trace task.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TraceRequest {
    pub iface: String,
    pub job: TraceJob,
}

/// What the trigger keeps per path between ticks.
#[derive(Default)]
struct PathTrack {
    /// Instant ticks in a row beyond the router, and the first of them.
    bad_ticks: u32,
    onset: Option<DateTime<Utc>>,
    /// A trace of this path ran in this outage.
    traced: bool,
    /// Boot-clock times of the last trace, baseline and PMTU probe.
    last_trace: Option<Duration>,
    /// The UTC day of `today` and the traces of the path in it.
    day: Option<NaiveDate>,
    today: u32,
    last_baseline: Option<Duration>,
    /// The last link that was read.
    link: Option<LinkKey>,
    /// The PMTU probe after `deep` started ran (or the path was not usable then and ran later).
    start_pmtu_done: bool,
    link_pmtu: bool,
    last_pmtu: Option<Duration>,
}

impl PathTrack {
    /// The outage state of the path after the tick `f` (spec §2.2 items 1 and 2).
    fn note(&mut self, f: &PathFacts, now: DateTime<Utc>, deep: bool) {
        if f.beyond_router() {
            self.bad_ticks += 1;
            self.onset.get_or_insert(now);
        } else {
            (self.bad_ticks, self.onset, self.traced) = (0, None, false);
        }
        // An unread link is no link change: the next read one is compared with the last read one.
        if f.link.is_some() {
            if self.link.is_some() && self.link != f.link && f.usable() && deep {
                self.link_pmtu = true;
            }
            self.link = f.link;
        }
    }

    /// The gap and the day cap of spec §2.2 items 3 and 4 (any trigger).
    fn trace_allowed(&mut self, now: Now) -> bool {
        let day = now.wall.date_naive();
        if self.day != Some(day) {
            (self.day, self.today) = (Some(day), 0);
        }
        now.after(self.last_trace, TRACE_MIN_GAP_S) && self.today < TRACE_MAX_PER_DAY
    }

    fn mark_trace(&mut self, now: Now) {
        self.last_trace = Some(now.mono);
        self.today += 1;
    }

    /// The one request of this path in this tick, if any: incident, then PMTU, then baseline.
    fn due(&mut self, f: &PathFacts, now: Now, deep_since: Duration) -> Option<TraceJob> {
        let settled = now.after(Some(deep_since), TRACE_BASELINE_FIRST_S);
        if self.bad_ticks >= TRACE_TRIGGER_TICKS && !self.traced && self.trace_allowed(now) {
            self.traced = true;
            self.mark_trace(now);
            return Some(TraceJob::Trace { trigger: TraceTrigger::Incident, onset: self.onset, state: Some(f.inst) });
        }
        let pmtu_gap = now.after(self.last_pmtu, TRACE_MIN_GAP_S);
        let pmtu = if !self.start_pmtu_done && settled {
            Some(PmtuTrigger::DeepStart)
        } else if self.link_pmtu {
            Some(PmtuTrigger::LinkChange)
        } else {
            None
        };
        if let Some(trigger) = pmtu.filter(|_| f.usable() && pmtu_gap) {
            (self.start_pmtu_done, self.link_pmtu, self.last_pmtu) = (true, false, Some(now.mono));
            return Some(TraceJob::Pmtu(trigger));
        }
        let baseline = match self.last_baseline {
            None => settled,
            Some(_) => now.after(self.last_baseline, TRACE_BASELINE_S),
        };
        if f.inst == PathState::Ok && baseline && self.trace_allowed(now) {
            self.last_baseline = Some(now.mono);
            self.mark_trace(now);
            return Some(TraceJob::Trace { trigger: TraceTrigger::Baseline, onset: None, state: None });
        }
        None
    }

    /// `deep` ended: the requests that only `deep` makes start again at the next `deep`. The gap
    /// and the day count stay: they limit the traffic of the path, whatever the level.
    fn deep_off(&mut self) {
        (self.start_pmtu_done, self.link_pmtu, self.last_baseline) = (false, false, None);
    }
}

/// The trace and PMTU triggers of all paths of a run.
#[derive(Default)]
pub(crate) struct TraceTriggers {
    /// When `deep` started, on the boot clock; `None`: `deep` is not in force.
    deep_since: Option<Duration>,
    paths: HashMap<String, PathTrack>,
}

impl TraceTriggers {
    /// One tick: the requests that are due. At `basic` and `diagnose` (`deep` false) none (spec §2.1).
    pub(crate) fn step(&mut self, deep: bool, facts: &[PathFacts], now: DateTime<Utc>) -> Vec<TraceRequest> {
        self.step_at(deep, facts, now, Duration::from_nanos(lw_sense::clock::boot_ns()))
    }

    /// [`TraceTriggers::step`] with the boot-clock time `mono` of the tick.
    pub(crate) fn step_at(&mut self, deep: bool, facts: &[PathFacts], wall: DateTime<Utc>, mono: Duration) -> Vec<TraceRequest> {
        let now = Now { wall, mono };
        if !deep && self.deep_since.take().is_some() {
            self.paths.values_mut().for_each(PathTrack::deep_off);
        }
        let since = if deep { Some(*self.deep_since.get_or_insert(mono)) } else { None };
        let mut out = Vec::new();
        for f in facts {
            let track = self.paths.entry(f.iface.clone()).or_default();
            track.note(f, wall, deep);
            if let Some(job) = since.and_then(|s| track.due(f, now, s)) {
                out.push(TraceRequest { iface: f.iface.clone(), job });
            }
        }
        out
    }
}

/// The facts of the paths that have a sample of the tick at `at` in the live snapshot.
pub(crate) fn facts_of(live: &LiveSnapshot, at: DateTime<Utc>) -> Vec<PathFacts> {
    live.ifaces
        .values()
        .filter_map(|il| il.last.as_ref())
        .filter(|s| s.t == Some(at))
        .map(|s| PathFacts::new(&s.iface, s.state, s.gw.as_ref().is_some_and(|g| g.ok), s.link.as_ref()))
        .collect()
}

#[cfg(test)]
#[path = "trace_trigger_tests.rs"]
mod tests;
