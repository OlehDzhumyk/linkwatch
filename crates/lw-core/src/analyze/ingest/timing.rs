//! Tick timing of stage `ingest`: the time the deltas of a sample cover, the tick after a long
//! probe run, and the wall time of a late tick.

use super::super::accs::{LastSend, RunLate};
use super::super::attribution::OwnTicks;
use super::super::engine::IfAcc;
use super::super::limits::{MAX_SAMPLE_INTERVAL_S, MAX_SAMPLE_INTERVAL_TICKS};
use super::super::stages::episodes::OpenEp;
use crate::classify::{Late, LateTrack};
use crate::model::Sample;
use chrono::{DateTime, Utc};

/// The time that the deltas of `s` cover (the nominal tick when it is not known), the lateness
/// of the tick (`classify::LateTrack`, the one rule of the tick after a long tick; review 0304
/// f1, f6, f7), and the wall time of a late tick. The tick times count within one run. Rare
/// cases where the live hold (`TickClock`) differs (review round 3 f12): a clock step back over a
/// long tick (no rule here; a `ClockJump` event is in the log), and a clock step forward, a
/// suspend or a tick task restart after a tick late for another cause (the rule here; those
/// events already name the host). The third value is the wall time of a late tick
/// (`attribution::OwnTicks::late_tick_s`, task 0350): the monotonic gap since the line before it
/// ([`since_last_send`]), not the gap of the tick times, which a step of the wall clock moves
/// (review 0350 f1).
pub(super) fn tick_timing(a: &mut IfAcc, run: &str, s: &Sample, tick_s: f64, mono_ns: u64) -> (f64, Late, Option<f64>) {
    let send_gap = since_last_send(&mut a.last_send, run, mono_ns);
    if a.late.run != run {
        a.late = RunLate { run: run.to_string(), track: LateTrack::default() };
    }
    let (late, gap) = a.late.track.feed(s, tick_s);
    let max_s = MAX_SAMPLE_INTERVAL_S.max(MAX_SAMPLE_INTERVAL_TICKS * tick_s);
    (gap.filter(|g| *g <= max_s).unwrap_or(tick_s), late, send_gap)
}

/// Whether the last tick of the path was a bad tick with link, and records this tick for the
/// next one (`bad`: a bad tick with link; a tick without link is never one). The one place that
/// moves `prev_bad`: call it once per sample.
pub(super) fn step_prev_bad(a: &mut IfAcc, bad: bool) -> bool {
    std::mem::replace(&mut a.own.prev_bad, bad)
}

/// The wall time of this tick when the host was late in it (`attribution::OwnTicks::late_tick_s`),
/// else `None`. `at`: the sample time and the merge gap; `gap_s`: the monotonic gap; `prev_bad`:
/// [`step_prev_bad`]. The tick right after a long tick that was a bad tick of the open episode
/// takes its gap without the one-tick floor: the gap of the long tick and its own gap already
/// cover the wall span, and the floor would add up to one tick (review 0350 r2 f1). After a good
/// long tick, or when the episode closed between, the floor stays: one bad tick right after a
/// freeze is the host's (`run::tick::timing`).
pub(super) fn late_time(
    open: &OpenEp,
    (late, prev_bad): (Late, bool),
    (ts, gap): (DateTime<Utc>, i64),
    gap_s: Option<f64>,
    tick_s: f64,
) -> Option<f64> {
    if !late.host_late() {
        return None;
    }
    let chained = late.after_long_run && !late.overrun && prev_bad && !open.is_stale(ts, gap);
    Some(OwnTicks::late_tick_s(gap_s, tick_s, !chained))
}

/// Seconds on `CLOCK_MONOTONIC` between the line of this sample of the path and the line before
/// it in the same run (`last`, which it updates). The writer stamps a line when the tick sends
/// it (`Envelope::mono_ns`), so a step of the wall clock does not move the gap, and a suspend
/// does not count (`Suspend` owns it). `None` for the first line of a run and for a line
/// without a monotonic time (`mono_ns` 0: lines made by a test or a tool, not by the writer).
pub(super) fn since_last_send(last: &mut Option<LastSend>, run: &str, mono_ns: u64) -> Option<f64> {
    if mono_ns == 0 {
        *last = None;
        return None;
    }
    let prev = match last {
        Some(l) if l.run == run => std::mem::replace(&mut l.mono_ns, mono_ns),
        _ => {
            *last = Some(LastSend { run: run.to_string(), mono_ns });
            return None;
        }
    };
    let secs = mono_ns.checked_sub(prev)? as f64 / 1e9;
    (secs > 0.0).then_some(secs)
}
