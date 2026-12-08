//! The real tick step: the real path classifiers and on-time states, the verdicts and the class
//! of the tick (`TickPaths::take_part`) and `VerdictTrack::step`, as `live_on` of `stall_tests` drives them.
//! It records the inputs of each tick for the other systems and for the oracle.

use super::input::{Letter, sample};
use super::*;
use crate::config::Classify;
use chrono::{Duration as CD, TimeZone, Utc};

/// The good ticks before each input. The tick indices of the reports start after them.
pub(super) const WARM: usize = 10;
const PATHS: [(&str, IfaceRole); 2] = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];
const ON_TIME: Late = Late { overrun: false, after_long_run: false };
const LATE: Late = Late { overrun: true, after_long_run: false };

/// What one path gave in one tick: its instant state and our own activity on it.
#[derive(Clone, Copy, Debug)]
pub(super) struct PathSeen {
    pub(super) role: IfaceRole,
    pub(super) inst: PathState,
    pub(super) own: bool,
}

/// The inputs of one tick: the lateness, the paths and the verdict of the real debounced states.
#[derive(Clone, Copy, Debug)]
pub(super) struct Seen {
    pub(super) late: bool,
    pub(super) paths: [PathSeen; 2],
    pub(super) of_tick: LiveVerdict,
}

impl Seen {
    pub(super) fn late_flag(&self) -> Late {
        if self.late { LATE } else { ON_TIME }
    }
}

/// What a system shows and sends in one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TickOut {
    pub(super) shown: Verdict,
    pub(super) mark: bool,
    pub(super) alert: Sent,
}

/// The outage message of a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sent {
    Nothing,
    /// The urgent alert: it names a network layer.
    Urgent,
    /// The alert that names the host stall (not urgent).
    Stall,
    Recovery,
}

pub(super) fn t0() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap()
}

/// The time of tick `i` (warm-up included).
pub(super) fn at(i: usize) -> chrono::DateTime<Utc> {
    t0() + CD::seconds(i as i64)
}

fn sent_of(m: Option<&notify::AlertMsg>) -> Sent {
    match m {
        None => Sent::Nothing,
        Some(m) if m.urgent => Sent::Urgent,
        Some(m) if m.key == "outage:recovery" => Sent::Recovery,
        Some(_) => Sent::Stall,
    }
}

/// The real step over `ticks` after [`WARM`] good ticks: the inputs and the output of each tick,
/// warm-up included.
pub(super) fn drive(ticks: &[Letter], d: u32, min_outage_s: u64) -> (Vec<Seen>, Vec<TickOut>) {
    let cfg = Classify { debounce_ticks: d, ..Classify::default() };
    let mut cs: Vec<(PathClassifier, OnTimePath)> =
        PATHS.iter().map(|_| (PathClassifier::new(cfg.clone(), t0()), OnTimePath::new(d))).collect();
    let (mut hop, mut track, mut had_link) = (IspHop::new(None), VerdictTrack::new(d, min_outage_s, t0()), HashMap::new());
    let (mut seen, mut outs) = (Vec::with_capacity(WARM + ticks.len()), Vec::with_capacity(WARM + ticks.len()));
    for (i, t) in std::iter::repeat_n(Letter::Ok, WARM).chain(ticks.iter().copied()).enumerate() {
        let now = at(i);
        let mut tp = TickPaths::default();
        let mut paths = [PathSeen { role: IfaceRole::Wifi, inst: PathState::Unknown, own: false }; 2];
        for (slot, ((name, role), (c, on_time))) in paths.iter_mut().zip(PATHS.iter().zip(cs.iter_mut())) {
            let s = sample(name, *role, t);
            let (inst, _) = classify_sample(c, &mut hop, &s, now);
            *slot = PathSeen { role: *role, inst, own: c.own_activity() };
            on_time.feed(inst, c.own_activity(), t.late());
            if note_link(&mut had_link, name, *role, s.link.carrier, now) {
                tp.take_part(c, on_time, *role, inst);
            }
        }
        let tick = Seen { late: t.late(), paths, of_tick: tp.of_tick(hop.known()) };
        let step = track.step(tick.of_tick, tp.on_time(hop.known()), tick.late_flag(), tp.class(), now);
        seen.push(tick);
        outs.push(TickOut { shown: step.live.verdict, mark: step.live.host_stalled, alert: sent_of(step.alert.as_ref()) });
    }
    (seen, outs)
}
