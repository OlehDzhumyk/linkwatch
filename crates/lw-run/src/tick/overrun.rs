//! The live verdict over late ticks (`OverrunHold`). The state table and the rules: task 0343.

use super::*;

#[path = "overrun_mode.rs"]
mod mode;
use mode::{Mode, StallMark, Weak};

/// The live verdict over late ticks.
///
/// A late tick (`overrun`: it started late, its probes ran long, or a probe answer came later
/// than the probe timeout; CPU or disk stall, a slow host) has probes that timed out because the
/// measuring host was slow, not because the network failed. The verdict of such a tick is not
/// used: it would show a network fault in the live status, in the verdict-change events and in
/// the alerts, and the report headline would follow it. The held verdict stays.
///
/// The hold ends after [`classify::limits::MAX_HELD_OVERRUN_TICKS`] late ticks in a row. On an
/// overloaded host every tick is late, and a real outage must not stay hidden. A verdict taken
/// from a late tick after the hold is marked (`host_stalled`): the alert must not blame the
/// network for what can be a host stall. This is true also inside an outage that already shows
/// (task 0343 Q1): the outage time of the alert starts again when the mark clears.
///
/// Evidence on time (task 0343). Each tick on time has a class ([`TickClass`]) from the instant
/// states of its paths: evidence (a path without our own activity is bad), own (only paths with
/// our own scan or speed test are bad: no evidence, and no tick on time for the counts below,
/// D3) or good. `debounce_ticks` evidence ticks in a row, with a failing verdict of the tick,
/// confirm the outage. A confirmed outage shows on its `debounce_ticks`-th tick on time, as
/// without late ticks (D1). While it is confirmed, late ticks and own ticks hold it: they open no
/// window, they do not count for the cap, and they do not break the count of ticks on time, so a
/// stall mark clears inside a periodic outage (D4). A good tick ends the confirmation.
///
/// The settle window (task 0333), for a bad verdict that is not confirmed. The debounced path
/// states take the bad states of late ticks, and each late bad tick starts their recovery count
/// again. So after a held late tick the hold goes on over ticks on time until
/// `2 * (debounce_ticks - 1)` of them came in a row since the last late tick (`settle`). A bad
/// run that holds late ticks ends after at most `debounce_ticks - 1` bad ticks on time (more of
/// them confirm an outage), and the recovery needs `debounce_ticks` good ticks: a stall that the
/// ticks on time do not continue shows on no tick after the window. Ok and Degraded count as one
/// recovery (`PathClassifier::debounce`, task 0340): a switch between them never keeps a stall
/// past the window. Rules in the window:
/// - Every late tick starts the window again; a late good tick too, as the late ticks before it
///   can have started a bad run.
/// - A tick on time whose verdict is `AllOk` is shown at once: a recovery is not held. The
///   window goes on after it.
/// - The bound: a bad verdict without `debounce_ticks` evidence ticks in a row shows on the
///   `2 * debounce_ticks - 1`-th tick on time in a row after the last late tick.
/// - When the held ticks of the window (late ticks and ticks on time, since the window began) reach
///   `cap` (`MAX_HELD_OVERRUN_TICKS + settle`), a failing held verdict shows with the stall mark
///   and is pinned (rule 28); after a good held verdict, the verdict of the tick shows, with the
///   mark when it is failing. Late and on-time ticks in turn then do not hide an outage, and the
///   alert does not blame the network for them. A good verdict at the cap gets no mark.
///
/// After the window the hold shows what the debounced states say. When a path fails on time
/// again before it got `debounce_ticks` good ticks in a row (on-time flapping), its debounced
/// state stays bad, as without the hold (task 0333 Decisions, task 0339).
///
/// The mark clears only after `clear_after` ticks on time in a row (at least
/// [`classify::limits::STALL_CLEAR_ON_TIME_TICKS`] and one more than the settle window): the
/// verdict comes from debounced states, which can keep the stall that long after the host is on
/// time again. When the mark clears, the outage time of the alert starts again
/// ([`OverrunHold::outage_since`]): the time of the stall is no evidence of a network outage.
///
/// The weak cap (R23): late ticks with too little evidence between them end a confirmed outage
/// at `cap` with the mark. At the cap of a window or at the weak cap, a failing held verdict
/// shows with the mark and is pinned (rule 28, R20, owner 2026-12-07): a layer that the stall
/// made bad never shows. The pin ends on `debounce_ticks` evidence ticks in a row, on `AllOk`
/// (late or on time, R29) or when the mark clears. A good held verdict at a window cap is not
/// pinned: the verdict of the tick shows, with the mark when it is failing.
///
/// The alert ([`OverrunHold::alert_gate`], D2): while the mark is set, the alert names the host.
/// Else the urgent alert can go only on a tick on time of class evidence with no window open.
///
/// The hold writes no recorded field: full load and `--reclassify` read the same samples.
pub(super) struct OverrunHold {
    late_in_row: u32,
    on_time_in_row: u32,
    clear_after: u32,
    /// The debounce of the path classifier: evidence ticks in a row that confirm an outage.
    debounce: u32,
    /// The length of the settle window in ticks on time in a row: `2 * (debounce_ticks - 1)`.
    settle: u32,
    /// The most held ticks in one window: `MAX_HELD_OVERRUN_TICKS + settle`.
    cap: u32,
    /// Evidence ticks in a row since the last late tick or good tick.
    evidence_run: u32,
    mode: Mode,
    /// The stall mark outside a pin ([`Mode::Pinned`] holds its own).
    mark: Option<StallMark>,
    /// When the mark last cleared.
    cleared_at: Option<chrono::DateTime<chrono::Utc>>,
    /// The last tick was on time, of class evidence, and no window was open after it.
    network_evidence: bool,
}

/// The lateness of one tick ([`timing::TickClock::late`](super::timing::TickClock::late)).
#[derive(Clone, Copy, Debug)]
pub(super) struct Late {
    /// The tick's own `overrun` flag (`Sample.overrun`).
    pub(super) overrun: bool,
    /// The probes of the last tick ran longer than the limit (that tick was overrun).
    pub(super) after_long_run: bool,
}

/// A verdict that names a failure.
fn failing(v: LiveVerdict) -> bool {
    !matches!(v.verdict, Verdict::AllOk | Verdict::Unknown)
}

impl OverrunHold {
    /// `debounce_ticks`: the debounce of the path classifier (`Classify::debounce_ticks`).
    pub(super) fn new(debounce_ticks: u32) -> Self {
        let settle = debounce_ticks.saturating_sub(1).saturating_mul(2);
        let clear_after = classify::limits::STALL_CLEAR_ON_TIME_TICKS.max(settle + 1);
        let cap = classify::limits::MAX_HELD_OVERRUN_TICKS + settle;
        Self {
            late_in_row: 0,
            on_time_in_row: 0,
            clear_after,
            debounce: debounce_ticks.max(1),
            settle,
            cap,
            evidence_run: 0,
            mode: Mode::Idle,
            mark: None,
            cleared_at: None,
            network_evidence: false,
        }
    }

    /// The live verdict after this tick: `of_tick`, or `held` on a held late tick and on a tick
    /// on time in the settle window. The verdict comes with its one-path fact, which is held with
    /// it (task 0317). `class` is the class of the tick on time; a late tick ignores it.
    ///
    /// A tick on time right after a long tick (its probes ran longer than the limit) counts as
    /// late: it can still fail from the host's stall (driver or USB recovery, lost beacons).
    /// Before task 0304 it was overrun itself. One tick only; the analysis has the same rule
    /// (`analyze::ingest`, review 0304 f1, f6 and round 3 f1).
    pub(super) fn verdict(
        &mut self,
        held: LiveVerdict,
        of_tick: LiveVerdict,
        late: Late,
        class: TickClass,
        at: chrono::DateTime<chrono::Utc>,
    ) -> LiveVerdict {
        if late.overrun || late.after_long_run {
            self.network_evidence = false;
            return self.late_tick(held, of_tick);
        }
        let v = self.on_time_tick(held, of_tick, class, at);
        self.network_evidence = class == TickClass::Evidence && !matches!(self.mode, Mode::Settling { .. });
        v
    }

    /// Rows L1-L7 of the task 0365 table (rules 1-5 of task 0343).
    fn late_tick(&mut self, held: LiveVerdict, of_tick: LiveVerdict) -> LiveVerdict {
        self.late_in_row = self.late_in_row.saturating_add(1);
        self.evidence_run = 0;
        if let Mode::Confirmed(weak) = &mut self.mode {
            weak.late_since_run = true;
        } else {
            self.on_time_in_row = 0;
        }
        if matches!(self.mode, Mode::Pinned(_)) {
            if of_tick.verdict != Verdict::AllOk {
                return held;
            }
            // Rule 28: `AllOk` ends the pin; then the rules of a late tick without a pin apply
            // (review 0343 r3 neon f1, row R29).
            self.leave_mode();
        }
        if self.late_in_row > classify::limits::MAX_HELD_OVERRUN_TICKS {
            self.on_time_in_row = 0;
            return self.show_stalled(of_tick);
        }
        let in_window = match self.mode {
            Mode::Confirmed(_) => return self.at_weak_cap(held).unwrap_or(held),
            Mode::Settling { held } => held,
            // A pin ended above.
            Mode::Idle | Mode::Pinned(_) => 0,
        };
        self.hold_in_window(in_window, held, of_tick)
    }

    /// Rows T1-T12 of the task 0365 table (rules 6-14 of task 0343).
    fn on_time_tick(
        &mut self,
        held: LiveVerdict,
        of_tick: LiveVerdict,
        class: TickClass,
        at: chrono::DateTime<chrono::Utc>,
    ) -> LiveVerdict {
        if class != TickClass::Own {
            self.late_in_row = 0;
        }
        self.count_on_time(class);
        if self.host_stalled() && self.on_time_in_row >= self.clear_after {
            self.mark = None;
            if matches!(self.mode, Mode::Pinned(_)) {
                self.mode = Mode::Idle;
            }
            self.cleared_at = Some(at);
        }
        if class == TickClass::Evidence && self.evidence_run >= self.debounce && failing(of_tick) {
            self.confirm();
        }
        if matches!(self.mode, Mode::Pinned(_)) {
            if of_tick.verdict != Verdict::AllOk {
                return held;
            }
            self.leave_mode();
        }
        match self.mode {
            Mode::Confirmed(_) => self.confirmed_tick(held, of_tick),
            Mode::Settling { held: in_window } if self.on_time_in_row <= self.settle => {
                // A recovery is shown, but the window goes on: the paths can still turn bad from
                // the late ticks before it.
                if of_tick.verdict == Verdict::AllOk {
                    return of_tick;
                }
                self.hold_in_window(in_window, held, of_tick)
            }
            _ => self.show(of_tick),
        }
    }

    /// A tick held in a window with `in_window` held ticks so far, or the cap of the window.
    fn hold_in_window(&mut self, in_window: u32, held: LiveVerdict, of_tick: LiveVerdict) -> LiveVerdict {
        if in_window >= self.cap {
            return self.window_cap(held, of_tick);
        }
        self.mode = Mode::Settling { held: in_window + 1 };
        held
    }

    /// Rule 11: `debounce` evidence ticks with a failing verdict confirm the outage. A pin ends;
    /// its mark stays.
    fn confirm(&mut self) {
        self.mode = match self.leave_mode() {
            Mode::Confirmed(weak) => Mode::Confirmed(weak),
            _ => Mode::Confirmed(Weak::default()),
        };
    }

    /// Ends the mode: the hold is [`Mode::Idle`], the mark of a pin stays. Returns the old mode.
    fn leave_mode(&mut self) -> Mode {
        let old = std::mem::replace(&mut self.mode, Mode::Idle);
        if let Mode::Pinned(mark) = old {
            self.mark = Some(mark);
            return Mode::Idle;
        }
        old
    }

    /// The cap of the window: a failing held verdict shows with the mark and stays (owner
    /// 2026-12-07); a good held verdict gives the verdict of the tick with the mark, so late and
    /// bad ticks in turn never hide an outage.
    fn window_cap(&mut self, held: LiveVerdict, of_tick: LiveVerdict) -> LiveVerdict {
        if failing(held) { self.pin(held) } else { self.show_stalled(of_tick) }
    }

    /// Shows the failing `held` with the mark and keeps it ([`Mode::Pinned`]).
    fn pin(&mut self, held: LiveVerdict) -> LiveVerdict {
        let v = self.show_stalled(held);
        if failing(held)
            && let Some(mark) = self.mark.take()
        {
            self.mode = Mode::Pinned(mark);
        }
        v
    }

    /// A tick on time of a confirmed outage (review 0343 r1 Opus f1). Before `debounce` evidence
    /// ticks in a row came after the last late tick, the debounced paths can still keep the stall
    /// (a path the stall made bad): a verdict of another layer is held. The same layer is shown
    /// with the fact of this tick (its one-path fact can change).
    fn confirmed_tick(&mut self, held: LiveVerdict, of_tick: LiveVerdict) -> LiveVerdict {
        // A recovery is shown at once, also on our own tick (review 0343 r2 neon f2).
        if of_tick.verdict == Verdict::AllOk {
            return self.show(of_tick);
        }
        if self.evidence_run >= self.debounce {
            if let Mode::Confirmed(weak) = &mut self.mode {
                *weak = Weak::default();
            }
            return self.show(of_tick);
        }
        if let Some(v) = self.at_weak_cap(held) {
            return v;
        }
        if of_tick.verdict == held.verdict { self.show(of_tick) } else { held }
    }

    /// A tick of a confirmed outage without a run of `debounce` evidence ticks. Once a late tick
    /// came since the last run, such ticks reach `cap` (R23, coordinator 2026-12-07): the held
    /// verdict shows with the stall mark and stays (`Some`, [`OverrunHold::pin`]), so late ticks
    /// with a little evidence between them do not keep an outage confirmed for ever. The held
    /// verdict, not the verdict of the tick: the layer that the stall made bad was never
    /// confirmed (review 0343 r1 Opus f1).
    fn at_weak_cap(&mut self, held: LiveVerdict) -> Option<LiveVerdict> {
        let Mode::Confirmed(weak) = &mut self.mode else {
            return None;
        };
        if !weak.late_since_run {
            return None;
        }
        if weak.in_row >= self.cap {
            // The ticks that held it are no ticks on time for the mark (as rule 2).
            self.on_time_in_row = 0;
            return Some(self.pin(held));
        }
        weak.in_row += 1;
        None
    }

    /// The counts of a tick on time by its class (rules 6-9). An own tick is no tick on time and
    /// no evidence (D3): it does not end a run of late ticks (review 0343 r1 neon f3), it ends a
    /// run of evidence ticks, and it does not break a confirmed outage (D4).
    fn count_on_time(&mut self, class: TickClass) {
        let confirmed = matches!(self.mode, Mode::Confirmed(_));
        match class {
            TickClass::Evidence => {
                self.evidence_run = self.evidence_run.saturating_add(1);
                self.on_time_in_row = self.on_time_in_row.saturating_add(1);
            }
            TickClass::Good => {
                self.evidence_run = 0;
                if confirmed {
                    self.mode = Mode::Idle;
                }
                self.on_time_in_row = self.on_time_in_row.saturating_add(1);
            }
            // Rule 9 (coordinator 2026-12-07, review 0343 r1 neon f4): our own tick ends a run
            // of evidence ticks, as it ends the candidate of `PathClassifier::feed`.
            TickClass::Own => {
                self.evidence_run = 0;
                if !confirmed {
                    self.on_time_in_row = 0;
                }
            }
        }
    }

    /// Shows `v`: the settle window ends. A good verdict ends the confirmation.
    fn show(&mut self, v: LiveVerdict) -> LiveVerdict {
        let ends = match self.mode {
            Mode::Settling { .. } => true,
            Mode::Confirmed(_) => !failing(v),
            Mode::Idle | Mode::Pinned(_) => false,
        };
        if ends {
            self.mode = Mode::Idle;
        }
        v
    }

    /// Shows `v` at the end of the hold: with the stall mark when it is failing.
    fn show_stalled(&mut self, v: LiveVerdict) -> LiveVerdict {
        self.leave_mode();
        if failing(v) {
            self.mark.get_or_insert_with(StallMark::set);
        }
        v
    }

    /// True when the current verdict can come from a host stall: it was shown at the end of the
    /// hold (a late tick after the hold, or the cap), and not enough ticks on time came since.
    pub(super) fn host_stalled(&self) -> bool {
        self.mark.is_some() || matches!(self.mode, Mode::Pinned(_))
    }

    /// The hold keeps a failing held layer with the mark (task 0343 rule 28).
    #[cfg(test)]
    pub(super) fn pinned(&self) -> bool {
        matches!(self.mode, Mode::Pinned(_))
    }

    /// The outage alert that the last tick may send (task 0343 D2): while the mark is set, the
    /// alert that names the host; else the urgent alert only after evidence on time.
    pub(super) fn alert_gate(&self) -> AlertGate {
        match (self.host_stalled(), self.network_evidence) {
            (true, _) => AlertGate::HostStalled,
            (false, true) => AlertGate::Network,
            (false, false) => AlertGate::Closed,
        }
    }

    /// The start of the outage time for the alert: the start of the verdict (`verdict_since`), or
    /// the time the stall mark cleared, whichever is later.
    pub(super) fn outage_since(&self, verdict_since: chrono::DateTime<chrono::Utc>) -> chrono::DateTime<chrono::Utc> {
        self.cleared_at.map_or(verdict_since, |c| c.max(verdict_since))
    }
}

#[cfg(test)]
#[path = "overrun_tests.rs"]
mod tests;
