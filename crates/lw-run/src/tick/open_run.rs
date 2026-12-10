//! The open run of bad ticks of each path and its origin, written to the live state after the
//! verdict of the tick (task 0379). The web never decides an origin; it chooses which origins it
//! lists (`isListed` in the UI file `now.ts`) and counts only `network` runs.

use super::paths::PathSet;
use super::*;
use crate::config::Classify;
use crate::live::{OpenRun, RunOrigin};
use analyze::attribution::DriverReset;
use classify::OutageRun;
use std::collections::VecDeque;

type At = chrono::DateTime<chrono::Utc>;

/// A driver reset of a path: its time and cause.
type Reset = (At, Option<HostAlertCause>);

/// What the open run keeps of one path between ticks. It is the monitor's memory, so it stays in
/// the tick loop and not in the live snapshot (task 0402).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct RunMemory {
    /// The last time the path had carrier in this run (the input of
    /// [`classify::takes_part_in_verdict`], as `note_link`).
    carrier_seen: Option<At>,
    /// The start of the run of bad ticks of the open run ([`run_start`]): `reset` counts for it.
    run_start: Option<At>,
    /// The first driver reset that counts for the run from `run_start`. Kept while the open run
    /// stays open, so a long run does not lose it when the live event list drops old events.
    reset: Option<Reset>,
    /// The last tick kept the open run only because its outage run was open ([`step`]): the start
    /// of that outage run.
    held_by: Option<At>,
}

/// The open run memory of every path, by interface name.
pub(super) type Runs = HashMap<String, RunMemory>;

/// What the tick knows of one path for its open run.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct RunFacts {
    /// The debounced state is bad ([`classify::is_bad`]).
    bad: bool,
    /// The path takes part in the verdict ([`classify::takes_part_in_verdict`], as `note_link`).
    in_verdict: bool,
    /// Our speed test or scan loads this path in this tick.
    own_load: bool,
    /// The measuring host is the cause: a driver reset of the interface (also: it is gone) came
    /// near the start of the run, and the run is not longer than its recovery
    /// ([`DriverReset::explains_run`], task 0502).
    host_fault: bool,
    /// A driver reset near the start of the run explained it, but the run is now longer than its
    /// recovery: the report counts the whole run for the network (task 0505, review 0502 r1 f1).
    reset_outlived: bool,
}

/// The origin of the run of a path with the facts `f` under the live verdict `v`; `None` while the
/// path is not bad. Only a bad path in the verdict under a failing verdict without the stall view
/// is a network run (task 0364: under the stall view no bad path is a network incident).
fn origin_of(f: RunFacts, v: Option<LiveVerdict>) -> Option<RunOrigin> {
    if !f.bad {
        return None;
    }
    let failing = v.is_some_and(LiveVerdict::failing);
    Some(if f.host_fault || v.is_some_and(LiveVerdict::host_stall_caveat) {
        RunOrigin::Observer
    } else if f.own_load {
        RunOrigin::OwnLoad
    } else if !f.in_verdict || !failing {
        RunOrigin::NotInVerdict
    } else {
        RunOrigin::Network
    })
}

/// The outage run of the classifier while it is open at `at`. The classifier ends a run only at
/// the next tick with link, so a run that is over (more than the merge gap after its last bad
/// tick) is no run here: the report has closed its episode (task 0402 r2 f1).
fn open_outage(outage: Option<OutageRun>, cfg: &Classify, at: At) -> Option<OutageRun> {
    outage.filter(|r| !r.is_stale(at, cfg.merge_gap_s))
}

/// The start of the run of bad ticks of `il` after the tick at `at`: the open outage run of the
/// classifier (`outage`), which starts where the report episode of the same ticks starts. A path
/// without one (a wired path without link: the report has no episode) has the start of its
/// debounced bad state. `None` while the path has neither. The driver reset counts from here.
fn run_start(il: &IfaceLive, outage: Option<OutageRun>, at: At) -> Option<At> {
    let debounced = || il.state.is_some_and(classify::is_bad).then(|| il.state_since.unwrap_or(at).min(at));
    outage.map(|r| r.start).or_else(debounced)
}

/// The time a new open run shows (`OpenRun::since`). The one place of this rule: the observer is
/// never blamed on the network, so a run that starts in our own activity or a late host tick (our
/// speed test, our scan and its tail: [`classify::discounted`]) shows the first bad tick after
/// them (task 0379). The report episode starts at its first bad tick, also when it is our own
/// (task 0402 r2 f2): there the live start and the report start differ on purpose.
fn shown_since(outage: Option<OutageRun>, start: Option<At>, at: At) -> At {
    outage.and_then(|r| r.first_counted).or(start).unwrap_or(at)
}

/// The first driver reset of path `iface` that counts for the run from `start`, kept in `mem`.
/// While the open run stays open (`open`) it keeps its start and reset, also when the outage run
/// ends under a debounced bad state (task 0402 r2 f4); a new open run forgets them.
fn reset_of(mem: &mut RunMemory, start: Option<At>, open: bool, events: &VecDeque<Envelope>, iface: &str) -> Option<(At, Reset)> {
    let keep = open && mem.run_start.is_some();
    if !keep && mem.run_start != start {
        (mem.run_start, mem.reset) = (start, None);
    }
    let start = mem.run_start?;
    let seen = events.iter().filter_map(|e| match &e.rec {
        Record::Event(ev) => Some((e.ts, ev)),
        _ => None,
    });
    mem.reset = mem.reset.or_else(|| DriverReset::first_for_run(seen, iface, start).map(|(t, d)| (t, d.cause)));
    mem.reset.map(|r| (start, r))
}

/// The facts of one path from its live state after the tick at `at`, for its run from `start`.
fn facts_of(
    il: &IfaceLive,
    mem: &mut RunMemory,
    start: Option<At>,
    events: &VecDeque<Envelope>,
    cfg: &Classify,
    at: At,
) -> Option<RunFacts> {
    let s = il.last.as_ref()?;
    // The run so far, as the report counts an episode: to the end of this tick.
    let run_s = |start: At| (at - start).num_milliseconds() as f64 / 1000.0 + cfg.tick_s;
    let reset = reset_of(mem, start, il.open_run.is_some(), events, &il.name)
        .map(|(start, (t, cause))| (DriverReset::seen_at(t, cause, start), start));
    let near = reset.is_some_and(|(r, _)| r.is_near_start(cfg.tick_s));
    let reset = reset.is_some_and(|(r, start)| r.explains_run(cfg.tick_s, run_s(start)));
    let in_verdict = classify::takes_part_in_verdict(s.role, s.link.carrier, mem.carrier_seen, at);
    Some(RunFacts {
        bad: il.state.is_some_and(classify::is_bad),
        in_verdict,
        own_load: s.speedtest_active || s.scan_active,
        // An adapter that is absent and out of the verdict is only a path that takes no part.
        host_fault: reset && (s.link.present || in_verdict),
        reset_outlived: near && !reset,
    })
}

/// Sets the open run of one path after the tick at `at`, with the classifier's outage run
/// `outage`. The open run opens when the debounced state turns bad, at [`shown_since`]; a change
/// of origin starts it again at `at`, except when the run outlived the recovery after its driver
/// reset: the network run then shows the start of the run, as the report episode ([`keeps_start`]).
/// It stays open, with its origin, while its outage run is open,
/// so it ends where the report closes the episode (task 0402 r2 f3). Keeps the carrier memory of
/// the path, as `note_link` does for the verdict.
fn step(
    il: &mut IfaceLive,
    mem: &mut RunMemory,
    outage: Option<OutageRun>,
    v: Option<LiveVerdict>,
    events: &VecDeque<Envelope>,
    cfg: &Classify,
    at: At,
) {
    if il.last.as_ref().is_some_and(|s| s.link.carrier) {
        mem.carrier_seen = Some(at);
    }
    let outage = open_outage(outage, cfg, at);
    if mem.held_by.is_some() && outage.map(|r| r.start) != mem.held_by {
        // The outage run that held the open run is over: so is the open run.
        il.open_run = None;
    }
    let bad = il.state.is_some_and(classify::is_bad);
    mem.held_by = outage.filter(|_| il.open_run.is_some() && !bad).map(|r| r.start);
    if mem.held_by.is_some() {
        return;
    }
    let start = run_start(il, outage, at);
    let facts = facts_of(il, mem, start, events, cfg, at);
    let origin = facts.and_then(|f| origin_of(f, v));
    let new_run = il.open_run.is_none() || keeps_start(il.open_run, facts, origin);
    let since = if new_run { shown_since(outage, start, at) } else { at };
    il.open_run = OpenRun::next(il.open_run, origin, since);
}

/// The open run `prev` was the observer's only for the driver reset at its start, and the run has
/// outlived the recovery after it: the network run that follows keeps the start of the run, so the
/// live run and the report episode start at the same tick (task 0505, review 0502 r1 f1).
fn keeps_start(prev: Option<OpenRun>, facts: Option<RunFacts>, origin: Option<RunOrigin>) -> bool {
    let was_observer = prev.is_some_and(|r| r.origin == RunOrigin::Observer);
    was_observer && facts.is_some_and(|f| f.reset_outlived) && origin == Some(RunOrigin::Network)
}

/// Writes the open run of every path after the verdict of the tick at `at` is public. Reads the
/// outage run of each path from its classifier in `paths`; keeps the memory of each path in `runs`.
pub(super) fn publish(live: &Live, cfg: &Classify, paths: &PathSet, runs: &mut Runs, at: At) {
    live.update(|snap| {
        let LiveSnapshot { verdict, events, ifaces, .. } = snap;
        for il in ifaces.values_mut() {
            if !runs.contains_key(&il.name) {
                runs.insert(il.name.clone(), RunMemory::default());
            }
            let Some(mem) = runs.get_mut(&il.name) else { continue };
            let outage = paths.classifier(&il.name).and_then(PathClassifier::outage_run);
            step(il, mem, outage, *verdict, events, cfg, at);
        }
    });
}

#[cfg(test)]
mod tests;
