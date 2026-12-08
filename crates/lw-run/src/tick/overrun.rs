//! The live verdict over late ticks (`OverrunHold`). The transition table: task 0365; the rules
//! and rows: task 0343.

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
/// The modes ([`Mode`]: idle, settling, confirmed, pinned), the stall mark and their transitions
/// are in the table of `tasks/0365-overrun-hold-explicit-modes.md`. The rules 1-32 (with 31b),
/// the decisions D1-D4 and the rows R1-R36 are in `tasks/0343-overrun-hold-on-a-shown-outage.md`;
/// rules 31 and 31b (task 0363) add a transition that the table does not have.
/// In short: `debounce_ticks` evidence ticks on time ([`TickClass`]) confirm an outage, which
/// late and own ticks then hold; a late tick without one opens a settle window of
/// `2 * (debounce_ticks - 1)` ticks on time (task 0333). In the window, `debounce_ticks` evidence
/// ticks of a failing held layer, not in a row and more than its late ticks, confirm it again
/// (rules 31, 31b: without the mark, before the cap). The cap of a window, or of a confirmed
/// outage held by late ticks, shows a failing held layer with the mark and pins it. The mark
/// clears after `clear_after` ticks on time in a row, and the outage time of the alert starts
/// again ([`OverrunHold::outage_since`]). The alert ([`OverrunHold::alert_gate`], D2): while the
/// mark is set, it names the host; else the urgent alert goes only after evidence on time. After a
/// host stall the proof gate can close it ([`super::proof_gate::ProofGate`], task 0371).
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

/// The lateness of one tick ([`timing::TickClock::late`](super::timing::TickClock::late)): the
/// one late rule of the classifier crate ([`classify::Late::host_late`]).
pub(super) use classify::Late;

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
    /// Before task 0304 it was overrun itself. One tick only; the analysis and the path
    /// classifier have the same rule (`classify::Late`, review 0304 f1, f6 and round 3 f1; task
    /// 0357).
    pub(super) fn verdict(
        &mut self,
        held: LiveVerdict,
        of_tick: LiveVerdict,
        late: Late,
        class: TickClass,
        at: chrono::DateTime<chrono::Utc>,
    ) -> LiveVerdict {
        if late.host_late() {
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
            Mode::Settling { held, .. } => held,
            // A pin ended above.
            Mode::Idle | Mode::Pinned(_) => 0,
        };
        self.hold_in_window(in_window, held, of_tick, true)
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
        if class == TickClass::Evidence && of_tick.failing() && (self.evidence_run >= self.debounce || self.window_evidence(held, of_tick))
        {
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
            Mode::Settling { held: in_window, .. } if self.on_time_in_row <= self.settle => {
                // A recovery is shown, but the window goes on: the paths can still turn bad from
                // the late ticks before it.
                if of_tick.verdict == Verdict::AllOk {
                    return of_tick;
                }
                self.hold_in_window(in_window, held, of_tick, false)
            }
            _ => self.show(of_tick),
        }
    }

    /// A tick held in a window with `in_window` held ticks so far, or the cap of the window.
    /// `late`: this tick is late (it counts for the window evidence rule, task 0363).
    fn hold_in_window(&mut self, in_window: u32, held: LiveVerdict, of_tick: LiveVerdict, late: bool) -> LiveVerdict {
        if in_window >= self.cap {
            return self.window_cap(held, of_tick);
        }
        let (evidence, late_ticks) = match self.mode {
            Mode::Settling { evidence, late, .. } => (evidence, late),
            _ => (0, 0),
        };
        self.mode = Mode::Settling { held: in_window + 1, evidence, late: late_ticks + u32::from(late) };
        held
    }

    /// Task 0363: an evidence tick in a settle window whose verdict is the failing held layer.
    /// True when `debounce` such ticks came in the window, also with good and late ticks between
    /// them: a flapping outage on time then confirms again before the cap of the window, and
    /// sparse late ticks do not mark it. A window over a good held verdict (a stall that made the
    /// paths bad) counts none. Nor does a window while the stall mark is set: there a host stall
    /// already shows, and only `debounce` evidence ticks in a row confirm (rule 11); else late
    /// and bad ticks in turn would clear and set the mark again and again.
    ///
    /// Bounds (review 0364 r1 neon f1, rule 31b): a window at its cap confirms nothing (the cap
    /// comes first, as for a held tick), and the evidence ticks must be more than the late ticks
    /// of the window (r2 F1: also at 50 % late). Where late ticks are half or more, one bad tick
    /// after each stall is the tail of the stall (the tick after it), not a flapping outage.
    fn window_evidence(&mut self, held: LiveVerdict, of_tick: LiveVerdict) -> bool {
        let (stalled, cap, debounce) = (self.mark.is_some(), self.cap, self.debounce);
        let Mode::Settling { held: in_window, evidence, late } = &mut self.mode else {
            return false;
        };
        if stalled || *in_window >= cap || !held.failing() || of_tick.verdict != held.verdict {
            return false;
        }
        *evidence += 1;
        *evidence >= debounce && *evidence > *late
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
        if held.failing() { self.pin(held) } else { self.show_stalled(of_tick) }
    }

    /// Shows the failing `held` with the mark and keeps it ([`Mode::Pinned`]).
    fn pin(&mut self, held: LiveVerdict) -> LiveVerdict {
        let v = self.show_stalled(held);
        if held.failing()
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
            Mode::Confirmed(_) => !v.failing(),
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
        if v.failing() {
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

    /// The start of the outage time for the alert: the start of the bad run (`verdict_since`,
    /// task 0362), or the time the stall mark cleared, whichever is later.
    pub(super) fn outage_since(&self, verdict_since: chrono::DateTime<chrono::Utc>) -> chrono::DateTime<chrono::Utc> {
        self.cleared_at.map_or(verdict_since, |c| c.max(verdict_since))
    }
}

#[cfg(test)]
#[path = "overrun_tests.rs"]
mod tests;
