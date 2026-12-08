//! A frozen copy of the base step of 10e6dbd (`OverrunHold`, `OutageAlert`, `ClassOf` and
//! `VerdictTrack::step`; the same as `stall_tests/base_hold.rs` of `t3/w8-tick`, which both round-3
//! reviews found faithful). It is the reference of the oracle (P2, P4). Do not change its behaviour
//! to make a test pass. Only the form changed: the stall mark is a `bool` (a pin holds it), the
//! class, the gate and the alert are local copies, and the hold records the events that the sweep
//! must reach ([`Hit`]). Two switches make the other rules of the spec: the urgent gate
//! ([`GateRule`]) and the weak count kept over one good tick ([`GateRule::KeepWeak`]).

use super::head::{PathSeen, Seen, Sent, TickOut, at, t0};
use super::shadow::OnTime;
use super::*;

type At = chrono::DateTime<chrono::Utc>;

/// The class of a tick on time (base `TickClass`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
    Evidence,
    Own,
    Good,
}

/// The class of a tick from its paths (base `ClassOf`; every path takes part).
pub(super) fn class_of(paths: &[PathSeen]) -> Class {
    let (mut comparable, mut own_bad, mut all_lack_link) = (Class::Good, false, true);
    for p in paths {
        let bad = classify::is_bad(p.inst) && p.inst.is_comparable(p.role);
        comparable = match (comparable, bad, p.own) {
            (Class::Evidence, ..) | (_, true, false) => Class::Evidence,
            (_, true, true) => Class::Own,
            (class, false, _) => class,
        };
        own_bad |= p.own && classify::is_bad(p.inst);
        all_lack_link &= p.inst.lacks_link();
    }
    if !classify::lost_link_on_every_path(paths.len(), all_lack_link) {
        return comparable;
    }
    if own_bad { Class::Own } else { Class::Evidence }
}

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
    /// The base gate; the weak count survives one good tick (task 0371 "Done when").
    KeepWeak,
}

impl GateRule {
    pub(super) const SIMPLER: [GateRule; 6] =
        [GateRule::OfTickLayer, GateRule::InstantLayer, GateRule::NoMajority, GateRule::RunOnly, GateRule::RecentOnly, GateRule::KeepWeak];

    /// The gate lets the urgent alert for the shown failing verdict `shown` go.
    fn allows(self, f: &OnTime, shown: Verdict) -> bool {
        let count = f.run || f.recent;
        match self {
            GateRule::Base | GateRule::KeepWeak => true,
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

/// The gate of the outage alert (base `AlertGate`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    HostStalled,
    Network,
    Closed,
}

/// The events of the hold that the sweep must reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    /// A pin at the weak cap (`Confirmed(Weak)` with late ticks).
    WeakPin,
    /// A pin at the cap of a settle window.
    SettlePin,
    /// The mark from a late run past `MAX_HELD_OVERRUN_TICKS`.
    LateMark,
    /// The mark cleared after on-time ticks.
    Clear,
    /// A pin left on a good verdict (the mark stays).
    PinLeave,
}

pub(super) const HITS: [Hit; 5] = [Hit::WeakPin, Hit::SettlePin, Hit::LateMark, Hit::Clear, Hit::PinLeave];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Idle,
    Settling { held: u32, evidence: u32, late: u32 },
    Confirmed { in_row: u32, late_since_run: bool },
    Pinned,
}

#[derive(Clone)]
struct BaseHold {
    late_in_row: u32,
    on_time_in_row: u32,
    clear_after: u32,
    debounce: u32,
    settle: u32,
    cap: u32,
    evidence_run: u32,
    mode: Mode,
    mark: bool,
    cleared_at: Option<At>,
    network_evidence: bool,
    keep_weak: bool,
    good_before: bool,
    hits: [bool; 5],
}

#[path = "base_hold.rs"]
mod hold;

/// The alert (base `OutageAlert`).
#[derive(Clone, Default)]
struct BaseAlert {
    sent_for: Option<Verdict>,
    as_stall: bool,
}

impl BaseAlert {
    fn decide(&mut self, live: LiveVerdict, since: At, gate: Gate, at: At, min_outage_s: u64) -> Sent {
        let host_stalled = gate == Gate::HostStalled;
        let open = self.sent_for.is_some() && !(self.as_stall && !host_stalled);
        let long = (at - since).num_seconds() >= min_outage_s as i64;
        if live.failing() && !open && long && gate != Gate::Closed {
            self.sent_for = Some(live.verdict);
            self.as_stall = host_stalled;
            return if host_stalled { Sent::Stall } else { Sent::Urgent };
        }
        if live.verdict != Verdict::AllOk {
            return Sent::Nothing;
        }
        if self.sent_for.take().is_some() { Sent::Recovery } else { Sent::Nothing }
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

/// `VerdictTrack` of base 10e6dbd over [`BaseHold`], with the urgent gate of `rule`.
#[derive(Clone)]
pub(super) struct BaseTrack {
    live: LiveVerdict,
    since: At,
    bad_since: Option<At>,
    hold: BaseHold,
    alert: BaseAlert,
    min_outage_s: u64,
    rule: GateRule,
}

impl BaseTrack {
    pub(super) fn new(debounce_ticks: u32, min_outage_s: u64, rule: GateRule) -> Self {
        let live = LiveVerdict::new(Verdict::Unknown, false);
        let mut hold = BaseHold::new(debounce_ticks);
        hold.keep_weak = rule == GateRule::KeepWeak;
        Self { live, since: t0(), bad_since: None, hold, alert: BaseAlert::default(), min_outage_s, rule }
    }

    /// Tick `i`: the hold, the shown verdict with the mark, then the alert.
    pub(super) fn step(&mut self, seen: &Seen, i: usize, f: &OnTime) -> BaseTick {
        let at = at(i);
        let mut v = self.hold.verdict(self.live, seen.of_tick, seen.late_flag(), class_of(&seen.paths), at);
        v.host_stalled = self.hold.host_stalled();
        if v.verdict != self.live.verdict {
            self.since = at;
        }
        self.live = v;
        self.bad_since = if v.failing() { Some(self.bad_since.unwrap_or(at)) } else { None };
        let since = self.bad_since.unwrap_or(self.since);
        let since = self.hold.cleared_at.map_or(since, |c| c.max(since));
        let gate = self.hold.alert_gate();
        let ready = gate == Gate::Network && v.failing() && (at - since).num_seconds() >= self.min_outage_s as i64;
        let gate = if gate == Gate::Network && !self.rule.allows(f, v.verdict) { Gate::Closed } else { gate };
        let alert = self.alert.decide(v, since, gate, at, self.min_outage_s);
        let run_start = self.bad_since.map_or(i, |b| usize::try_from((b - t0()).num_seconds()).unwrap_or(0));
        BaseTick { out: TickOut { shown: v.verdict, mark: v.host_stalled, alert }, ready, run_start }
    }

    /// The events of the hold reached so far ([`HITS`] order).
    pub(super) fn hits(&self) -> [bool; 5] {
        self.hold.hits
    }
}
