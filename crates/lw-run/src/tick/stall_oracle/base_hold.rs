//! The hold of the frozen base step (base `OverrunHold` of 10e6dbd). The same rules and order as
//! the base; only [`Hit`] records and `keep_weak` (off in the reference) are added.

use super::*;

/// `MAX_HELD_OVERRUN_TICKS` of the base, frozen at 10e6dbd: a change of the live
/// constant must not change the reference.
const MAX_HELD_OVERRUN_TICKS: u32 = 5;
/// `STALL_CLEAR_ON_TIME_TICKS` of the base, frozen at 10e6dbd.
const STALL_CLEAR_ON_TIME_TICKS: u32 = 5;

impl BaseHold {
    pub(super) fn new(debounce_ticks: u32) -> Self {
        let settle = debounce_ticks.saturating_sub(1).saturating_mul(2);
        Self {
            late_in_row: 0,
            on_time_in_row: 0,
            clear_after: STALL_CLEAR_ON_TIME_TICKS.max(settle + 1),
            debounce: debounce_ticks.max(1),
            settle,
            cap: MAX_HELD_OVERRUN_TICKS + settle,
            evidence_run: 0,
            mode: Mode::Idle,
            mark: false,
            cleared_at: None,
            network_evidence: false,
            keep_weak: false,
            good_before: false,
            hits: [false; 5],
        }
    }

    fn hit(&mut self, h: Hit) {
        self.hits[h as usize] = true;
    }

    pub(super) fn verdict(&mut self, held: LiveVerdict, of_tick: LiveVerdict, late: Late, class: Class, at: At) -> LiveVerdict {
        if late.host_late() {
            self.network_evidence = false;
            return self.late_tick(held, of_tick);
        }
        let v = self.on_time_tick(held, of_tick, class, at);
        self.network_evidence = class == Class::Evidence && !matches!(self.mode, Mode::Settling { .. });
        v
    }

    fn late_tick(&mut self, held: LiveVerdict, of_tick: LiveVerdict) -> LiveVerdict {
        self.late_in_row = self.late_in_row.saturating_add(1);
        self.evidence_run = 0;
        if let Mode::Confirmed { late_since_run, .. } = &mut self.mode {
            *late_since_run = true;
        } else {
            self.on_time_in_row = 0;
        }
        if self.mode == Mode::Pinned {
            if of_tick.verdict != Verdict::AllOk {
                return held;
            }
            self.leave_mode();
        }
        if self.late_in_row > MAX_HELD_OVERRUN_TICKS {
            self.on_time_in_row = 0;
            self.hit(Hit::LateMark);
            return self.show_stalled(of_tick);
        }
        let in_window = match self.mode {
            Mode::Confirmed { .. } => return self.at_weak_cap(held).unwrap_or(held),
            Mode::Settling { held, .. } => held,
            Mode::Idle | Mode::Pinned => 0,
        };
        self.hold_in_window(in_window, held, of_tick, true)
    }

    fn on_time_tick(&mut self, held: LiveVerdict, of_tick: LiveVerdict, class: Class, at: At) -> LiveVerdict {
        if class != Class::Own {
            self.late_in_row = 0;
        }
        self.count_on_time(class);
        if self.host_stalled() && self.on_time_in_row >= self.clear_after {
            self.mark = false;
            if self.mode == Mode::Pinned {
                self.mode = Mode::Idle;
            }
            self.cleared_at = Some(at);
            self.hit(Hit::Clear);
        }
        if class == Class::Evidence && of_tick.failing() && (self.evidence_run >= self.debounce || self.window_evidence(held, of_tick)) {
            self.confirm();
        }
        if self.mode == Mode::Pinned {
            if of_tick.verdict != Verdict::AllOk {
                return held;
            }
            self.leave_mode();
        }
        match self.mode {
            Mode::Confirmed { .. } => self.confirmed_tick(held, of_tick),
            Mode::Settling { held: in_window, .. } if self.on_time_in_row <= self.settle => {
                if of_tick.verdict == Verdict::AllOk {
                    return of_tick;
                }
                self.hold_in_window(in_window, held, of_tick, false)
            }
            _ => self.show(of_tick),
        }
    }

    fn hold_in_window(&mut self, in_window: u32, held: LiveVerdict, of_tick: LiveVerdict, late: bool) -> LiveVerdict {
        if in_window >= self.cap {
            if held.failing() {
                self.hit(Hit::SettlePin);
                return self.pin(held);
            }
            return self.show_stalled(of_tick);
        }
        let (evidence, late_ticks) = match self.mode {
            Mode::Settling { evidence, late, .. } => (evidence, late),
            _ => (0, 0),
        };
        self.mode = Mode::Settling { held: in_window + 1, evidence, late: late_ticks + u32::from(late) };
        held
    }

    fn window_evidence(&mut self, held: LiveVerdict, of_tick: LiveVerdict) -> bool {
        let (stalled, cap, debounce) = (self.mark, self.cap, self.debounce);
        let Mode::Settling { held: in_window, evidence, late } = &mut self.mode else {
            return false;
        };
        if stalled || *in_window >= cap || !held.failing() || of_tick.verdict != held.verdict {
            return false;
        }
        *evidence += 1;
        *evidence >= debounce && *evidence > *late
    }

    fn confirm(&mut self) {
        self.mode = match self.leave_mode() {
            m @ Mode::Confirmed { .. } => m,
            _ => Mode::Confirmed { in_row: 0, late_since_run: false },
        };
    }

    fn leave_mode(&mut self) -> Mode {
        let old = std::mem::replace(&mut self.mode, Mode::Idle);
        if old == Mode::Pinned {
            self.mark = true;
            self.hit(Hit::PinLeave);
            return Mode::Idle;
        }
        old
    }

    fn pin(&mut self, held: LiveVerdict) -> LiveVerdict {
        let v = self.show_stalled(held);
        if held.failing() && self.mark {
            self.mark = false;
            self.mode = Mode::Pinned;
        }
        v
    }

    fn confirmed_tick(&mut self, held: LiveVerdict, of_tick: LiveVerdict) -> LiveVerdict {
        if of_tick.verdict == Verdict::AllOk {
            return self.show(of_tick);
        }
        if self.evidence_run >= self.debounce {
            self.mode = Mode::Confirmed { in_row: 0, late_since_run: false };
            return self.show(of_tick);
        }
        if let Some(v) = self.at_weak_cap(held) {
            return v;
        }
        if of_tick.verdict == held.verdict { self.show(of_tick) } else { held }
    }

    fn at_weak_cap(&mut self, held: LiveVerdict) -> Option<LiveVerdict> {
        let cap = self.cap;
        let Mode::Confirmed { in_row, late_since_run } = &mut self.mode else {
            return None;
        };
        if !*late_since_run {
            return None;
        }
        if *in_row >= cap {
            self.on_time_in_row = 0;
            self.hit(Hit::WeakPin);
            return Some(self.pin(held));
        }
        *in_row += 1;
        None
    }

    fn count_on_time(&mut self, class: Class) {
        let confirmed = matches!(self.mode, Mode::Confirmed { .. });
        match class {
            Class::Evidence => {
                self.evidence_run = self.evidence_run.saturating_add(1);
                self.on_time_in_row = self.on_time_in_row.saturating_add(1);
            }
            Class::Good => {
                self.evidence_run = 0;
                // `keep_weak` (a simpler rule, off in the reference): one good tick does not end
                // the confirmation; the second in a row does.
                if confirmed && !(self.keep_weak && !self.good_before) {
                    self.mode = Mode::Idle;
                }
                self.on_time_in_row = self.on_time_in_row.saturating_add(1);
            }
            Class::Own => {
                self.evidence_run = 0;
                if !confirmed {
                    self.on_time_in_row = 0;
                }
            }
        }
        self.good_before = class == Class::Good;
    }

    fn show(&mut self, v: LiveVerdict) -> LiveVerdict {
        let ends = match self.mode {
            Mode::Settling { .. } => true,
            Mode::Confirmed { .. } => !v.failing(),
            Mode::Idle | Mode::Pinned => false,
        };
        if ends {
            self.mode = Mode::Idle;
        }
        v
    }

    fn show_stalled(&mut self, v: LiveVerdict) -> LiveVerdict {
        self.leave_mode();
        if v.failing() {
            self.mark = true;
        }
        v
    }

    pub(super) fn host_stalled(&self) -> bool {
        self.mark || self.mode == Mode::Pinned
    }

    pub(super) fn alert_gate(&self) -> Gate {
        match (self.host_stalled(), self.network_evidence) {
            (true, _) => Gate::HostStalled,
            (false, true) => Gate::Network,
            (false, false) => Gate::Closed,
        }
    }
}
