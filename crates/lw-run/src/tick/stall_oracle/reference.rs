//! The reference of the oracle (P2, P4) and the gate rules of the spec: the tick step without the
//! proof gate, over the live hold ([`OverrunHold`]) and the live alert ([`OutageAlert`]). Task
//! 0371 changed only the urgent gate (spec section 1), so this is its base step (task 0392: it
//! replaces a frozen copy of the hold). The urgent gate is a [`GateRule`].

use super::head::{Seen, TickOut, at, sent_of, t0};
use super::shadow::OnTime;
use super::*;

type At = chrono::DateTime<chrono::Utc>;

/// The urgent gate of a step. `Base` is the reference; `Candidate` is the rule of the spec; the
/// others are the simpler rules of the spec, each with an input that breaks the oracle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum GateRule {
    Base,
    /// After a host stall (not `clean`), the urgent alert needs the proof of the on-time ticks.
    Candidate,
    /// The layer from the real debounced states (`of_tick`), not from the shadow.
    OfTickLayer,
    /// The layer from the instant states of the alert tick.
    InstantLayer,
    /// The shadow layer, no count of evidence against late ticks.
    NoMajority,
    /// The count since the shadow started failing only.
    RunOnly,
    /// The count in the last `min_outage_s` ticks only.
    RecentOnly,
}

impl GateRule {
    pub(super) const SIMPLER: [GateRule; 5] =
        [GateRule::OfTickLayer, GateRule::InstantLayer, GateRule::NoMajority, GateRule::RunOnly, GateRule::RecentOnly];

    /// The gate lets the urgent alert for the shown failing verdict `shown` go.
    fn allows(self, f: &OnTime, shown: Verdict) -> bool {
        let count = f.run || f.recent;
        match self {
            GateRule::Base => true,
            _ if f.clean => true,
            GateRule::Candidate => f.proves(shown),
            GateRule::OfTickLayer => f.of_tick == shown && f.long && count,
            GateRule::InstantLayer => f.instant == shown && f.long && count,
            GateRule::NoMajority => f.shadow == shown && f.long,
            GateRule::RunOnly => f.shadow == shown && f.long && f.run,
            GateRule::RecentOnly => f.shadow == shown && f.long && f.recent,
        }
    }
}

/// The events of the hold that the sweep must reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    /// A pin (at the weak cap or at the cap of a settle window).
    Pin,
    /// A late tick set the mark without a pin.
    LateMark,
    /// The mark cleared after on-time ticks.
    Clear,
    /// A pin ended and the mark stayed.
    PinLeave,
}

pub(super) const HITS: [Hit; 4] = [Hit::Pin, Hit::LateMark, Hit::Clear, Hit::PinLeave];

/// What the hold lets a caller see, to find the events of a tick.
#[derive(Clone, Copy)]
struct Held {
    pinned: bool,
    marked: bool,
    /// The outage start of a run since the first tick: it moves when the mark clears.
    since: At,
}

impl Held {
    fn of(hold: &OverrunHold) -> Self {
        Self { pinned: hold.pinned(), marked: hold.host_stalled(), since: hold.outage_since(t0()) }
    }
}

/// One tick of a step: what it shows and sends, and what the oracle reads of the reference.
#[derive(Clone, Copy, Debug)]
pub(super) struct BaseTick {
    pub(super) out: TickOut,
    /// The base gate is `Network`, the verdict fails and it lasted `min_outage_s` (the urgent
    /// alert would go if none were open).
    pub(super) ready: bool,
    /// The first tick of the current failing run of the shown verdict (`bad_since`, task 0362).
    /// A mark that clears moves `outage_since`, not this: the urgent alert of the run stays open.
    pub(super) run_start: usize,
}

/// `VerdictTrack::step` without the proof gate, with the urgent gate of `rule`.
pub(super) struct BaseTrack {
    live: LiveVerdict,
    since: At,
    bad_since: Option<At>,
    hold: OverrunHold,
    alert: OutageAlert,
    min_outage_s: u64,
    rule: GateRule,
    hits: [bool; 4],
}

impl BaseTrack {
    pub(super) fn new(debounce_ticks: u32, min_outage_s: u64, rule: GateRule) -> Self {
        let live = LiveVerdict::new(Verdict::Unknown, false);
        let (hold, alert) = (OverrunHold::new(debounce_ticks), OutageAlert::default());
        Self { live, since: t0(), bad_since: None, hold, alert, min_outage_s, rule, hits: [false; 4] }
    }

    /// Tick `i`: the hold, the shown verdict with the mark, then the alert.
    pub(super) fn step(&mut self, seen: &Seen, i: usize, f: &OnTime) -> BaseTick {
        let at = at(i);
        let was = Held::of(&self.hold);
        let mut v = self.hold.verdict(self.live, seen.of_tick, seen.late_flag(), seen.class, at);
        v.host_stalled = self.hold.host_stalled();
        self.count_hits(was, Held::of(&self.hold), seen.late);
        if v.verdict != self.live.verdict {
            self.since = at;
        }
        self.live = v;
        self.bad_since = if v.failing() { Some(self.bad_since.unwrap_or(at)) } else { None };
        let since = self.hold.outage_since(self.bad_since.unwrap_or(self.since));
        let gate = self.hold.alert_gate();
        let ready = gate == AlertGate::Network && v.failing() && (at - since).num_seconds() >= self.min_outage_s as i64;
        let gate = if gate == AlertGate::Network && !self.rule.allows(f, v.verdict) { AlertGate::Closed } else { gate };
        let msg = self.alert.decide(v, since, gate, at, self.min_outage_s);
        let run_start = self.bad_since.map_or(i, |b| usize::try_from((b - t0()).num_seconds()).unwrap_or(0));
        BaseTick { out: TickOut { shown: v.verdict, mark: v.host_stalled, alert: sent_of(msg.as_ref()) }, ready, run_start }
    }

    fn count_hits(&mut self, was: Held, now: Held, late: bool) {
        let reached = [
            now.pinned && !was.pinned,
            late && now.marked && !was.marked && !now.pinned,
            now.since != was.since,
            was.pinned && !now.pinned && now.marked,
        ];
        self.hits.iter_mut().zip(reached).for_each(|(hit, r)| *hit |= r);
    }

    /// The events of the hold reached so far ([`HITS`] order).
    pub(super) fn hits(&self) -> [bool; 4] {
        self.hits
    }
}
