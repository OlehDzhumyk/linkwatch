//! The live verdict over late ticks (`OverrunHold`) and the outage alert that follows it.

use super::*;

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
/// network for what can be a host stall.
///
/// The settle window (task 0333). The debounced path states take the bad states of late ticks,
/// and each late bad tick starts their recovery count again. So after a held late tick the hold
/// goes on over ticks on time until `2 * (debounce_ticks - 1)` of them came in a row since the
/// last late tick (`settle`). A bad run that holds late ticks ends after at most
/// `debounce_ticks - 1` bad ticks on time (more of them are an outage without the late ticks), and
/// the recovery needs `debounce_ticks` good ticks: a stall that the ticks on time do not continue
/// shows on no tick after the window, when those good ticks keep one state. A switch between `Ok`
/// and `Degraded` starts the recovery count again, so the stall can show after the window (known
/// defect, task 0343). The verdict of the ticks alone cannot tell such a stall from an outage on
/// time in a shorter window (task 0333 Decisions).
///
/// After the window the hold shows what the debounced states say. When a path fails on time
/// again before it got `debounce_ticks` good ticks in a row (on-time flapping, for example
/// `OK, OK, DEAD` again and again), its debounced state stays bad, as without the hold. These
/// failures on time are network evidence, and the same flapping after an outage on time shows the
/// same verdict (task 0333 Decisions, task 0339). Rules in the window:
/// - Every late tick starts the window again; a late good tick too, as the late ticks before it
///   can have started a bad run.
/// - A tick on time whose verdict is `AllOk` is shown at once: a recovery is not held. The
///   window goes on after it.
/// - The bound: a real outage on time shows on the `2 * debounce_ticks - 1`-th tick on time in a
///   row after the last late tick (one tick for the light profile, `debounce_ticks` 1).
/// - When the held ticks of the window (late ticks and ticks on time, since the window began) reach
///   `cap` (`MAX_HELD_OVERRUN_TICKS + settle`), the verdict of the tick is shown with the stall
///   mark, as at the end of the hold. Late and on-time ticks in turn then do not hide an outage,
///   and the alert does not blame the network for them.
///
/// The mark clears only after `clear_after` ticks on time in a row (at least
/// [`classify::limits::STALL_CLEAR_ON_TIME_TICKS`] and one more than the settle window): the
/// verdict comes from debounced states, which can keep the stall that long after the host is on
/// time again. When the mark clears, the outage time of the alert starts again
/// ([`OverrunHold::outage_since`]): the time of the stall is no evidence of a network outage.
pub(super) struct OverrunHold {
    late_in_row: u32,
    on_time_in_row: u32,
    clear_after: u32,
    /// The length of the settle window in ticks on time in a row: `2 * (debounce_ticks - 1)`.
    settle: u32,
    /// The most held ticks in one window: `MAX_HELD_OVERRUN_TICKS + settle`.
    cap: u32,
    /// A held late tick came, and the window did not end since.
    settling: bool,
    /// The ticks held since the window began.
    held_in_row: u32,
    /// The current verdict can come from a host stall, and not enough ticks on time came since.
    stalled: bool,
    /// When the mark last cleared.
    cleared_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// The lateness of one tick ([`timing::TickClock::late`](super::timing::TickClock::late)).
#[derive(Clone, Copy, Debug)]
pub(super) struct Late {
    /// The tick's own `overrun` flag (`Sample.overrun`).
    pub(super) overrun: bool,
    /// The probes of the last tick ran longer than the limit (that tick was overrun).
    pub(super) after_long_run: bool,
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
            settle,
            cap,
            settling: false,
            held_in_row: 0,
            stalled: false,
            cleared_at: None,
        }
    }

    /// The live verdict after this tick: `of_tick`, or `held` on a late tick within the hold and
    /// on a tick on time in the settle window. The verdict comes with its one-path fact, which is
    /// held with it (task 0317).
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
        at: chrono::DateTime<chrono::Utc>,
    ) -> LiveVerdict {
        if late.overrun || late.after_long_run { self.late_tick(held, of_tick) } else { self.on_time_tick(held, of_tick, at) }
    }

    fn late_tick(&mut self, held: LiveVerdict, of_tick: LiveVerdict) -> LiveVerdict {
        self.on_time_in_row = 0;
        if self.late_in_row < classify::limits::MAX_HELD_OVERRUN_TICKS && self.held_in_row < self.cap {
            self.late_in_row += 1;
            self.held_in_row += 1;
            self.settling = true;
            return held;
        }
        self.show_stalled(of_tick)
    }

    fn on_time_tick(&mut self, held: LiveVerdict, of_tick: LiveVerdict, at: chrono::DateTime<chrono::Utc>) -> LiveVerdict {
        self.late_in_row = 0;
        self.on_time_in_row = self.on_time_in_row.saturating_add(1);
        if self.stalled && self.on_time_in_row >= self.clear_after {
            self.stalled = false;
            self.cleared_at = Some(at);
        }
        if !self.settling || self.on_time_in_row > self.settle {
            return self.show(of_tick);
        }
        // A recovery is shown, but the window goes on: the paths can still turn bad from the
        // late ticks before it.
        if of_tick.verdict == Verdict::AllOk {
            return of_tick;
        }
        if self.held_in_row >= self.cap {
            return self.show_stalled(of_tick);
        }
        self.held_in_row += 1;
        held
    }

    /// Shows `v`: the settle window and the count of held ticks end.
    fn show(&mut self, v: LiveVerdict) -> LiveVerdict {
        self.settling = false;
        self.held_in_row = 0;
        v
    }

    /// Shows `v` at the end of the hold, with the stall mark.
    fn show_stalled(&mut self, v: LiveVerdict) -> LiveVerdict {
        self.stalled = true;
        self.show(v)
    }

    /// True when the current verdict can come from a host stall: it was shown at the end of the
    /// hold (a late tick after the hold, or the cap), and not enough ticks on time came since.
    pub(super) fn host_stalled(&self) -> bool {
        self.stalled
    }

    /// The start of the outage time for the alert: the start of the verdict (`verdict_since`), or
    /// the time the stall mark cleared, whichever is later.
    pub(super) fn outage_since(&self, verdict_since: chrono::DateTime<chrono::Utc>) -> chrono::DateTime<chrono::Utc> {
        self.cleared_at.map_or(verdict_since, |c| c.max(verdict_since))
    }
}

/// The outage alert. When the host ran late ([`OverrunHold::host_stalled`]), the alert names the
/// host, not the network, and has its own key: the urgent alert that can follow it is not held
/// back by its cooldown. A layer of one path says that the router itself is not excluded
/// (ADR 0010).
fn outage_msg(live: LiveVerdict, min_outage_s: u64, host_stalled: bool) -> notify::AlertMsg {
    let v_str = live.verdict.as_str();
    if host_stalled {
        return notify::AlertMsg {
            key: format!("outage:{v_str}:host_stalled"),
            title: format!("linkwatch: measuring host stalled ({v_str}, not confirmed as a network fault)"),
            body: format!(
                "Verdict {v_str} persisted for >= {min_outage_s} s while the measuring host was stalled: its ticks \
                 started late or ran long (a probe answer came later than the probe timeout). \
                 The probes can have timed out on the host, not on the network."
            ),
            urgent: false,
        };
    }
    notify::AlertMsg {
        key: format!("outage:{v_str}"),
        title: format!("linkwatch outage: {v_str}"),
        body: if live.router_not_excluded() {
            format!("Verdict {v_str} persisted for >= {min_outage_s} s. {}", lw_core::verdict::ROUTER_NOT_EXCLUDED)
        } else {
            format!("Verdict {v_str} persisted for >= {min_outage_s} s")
        },
        urgent: true,
    }
}

/// The outage alert that is still open (sent, no recovery yet).
#[derive(Default)]
pub(super) struct OutageAlert {
    sent_for: Option<Verdict>,
    /// The open alert named a host stall. An outage that goes on after the stall mark cleared
    /// still gets the urgent alert.
    as_stall: bool,
}

impl OutageAlert {
    /// Sends the outage alert once a bad verdict lasted `min_outage_s` since `since`
    /// ([`OverrunHold::outage_since`]), and the recovery message when the paths are healthy
    /// again.
    pub(super) fn on_verdict(
        &mut self,
        tx: &notify::Notifier,
        live: LiveVerdict,
        since: chrono::DateTime<chrono::Utc>,
        host_stalled: bool,
        at: chrono::DateTime<chrono::Utc>,
        min_outage_s: u64,
    ) {
        if let Some(msg) = self.decide(live, since, host_stalled, at, min_outage_s) {
            tx.send(msg);
        }
    }

    pub(super) fn decide(
        &mut self,
        live: LiveVerdict,
        since: chrono::DateTime<chrono::Utc>,
        host_stalled: bool,
        at: chrono::DateTime<chrono::Utc>,
        min_outage_s: u64,
    ) -> Option<notify::AlertMsg> {
        let verdict = live.verdict;
        // Every verdict but these names a failure. SinglePath is only returned when the single
        // comparable path is failing.
        let is_bad = !matches!(verdict, Verdict::AllOk | Verdict::Unknown);
        let open = self.sent_for.is_some() && !(self.as_stall && !host_stalled);
        if is_bad && !open && (at - since).num_seconds() >= min_outage_s as i64 {
            self.sent_for = Some(verdict);
            self.as_stall = host_stalled;
            return Some(outage_msg(live, min_outage_s, host_stalled));
        }
        if verdict != Verdict::AllOk {
            return None;
        }
        let prev = self.sent_for.take()?;
        Some(notify::AlertMsg {
            key: "outage:recovery".into(),
            title: "linkwatch recovered: all_ok".into(),
            body: format!("Recovered from {}", prev.as_str()),
            urgent: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration, Utc};

    fn t0() -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default()
    }

    /// A hold with the default debounce (3 ticks).
    fn hold() -> OverrunHold {
        OverrunHold::new(crate::model::classify_cfg::DEFAULT_DEBOUNCE_TICKS)
    }

    /// The live verdict `verdict` of more than one path.
    const fn lv(verdict: Verdict) -> LiveVerdict {
        LiveVerdict { verdict, one_path: false }
    }

    const ON_TIME: Late = Late { overrun: false, after_long_run: false };
    const LATE: Late = Late { overrun: true, after_long_run: false };

    #[test]
    fn a_late_tick_does_not_change_the_live_verdict() {
        // The host stalled: every probe of this tick timed out and the paths look dead.
        let stalled = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::LanDown)], true);
        assert_eq!(stalled, Verdict::RouterProblem);
        let stalled = lv(stalled);
        assert_eq!(hold().verdict(lv(Verdict::AllOk), stalled, LATE, t0()), lv(Verdict::AllOk), "late tick: the held verdict stays");
        assert_eq!(hold().verdict(lv(Verdict::Unknown), stalled, LATE, t0()), lv(Verdict::Unknown), "also before the first verdict");
        assert_eq!(
            hold().verdict(lv(Verdict::AllOk), stalled, ON_TIME, t0()),
            lv(Verdict::RouterProblem),
            "on time: the verdict of the tick"
        );
    }

    /// Task 0317: the one-path fact of a verdict is held with it, so a late tick cannot give the
    /// held verdict the router caveat of another set of paths, or take it away.
    #[test]
    fn a_late_tick_holds_the_one_path_fact_with_the_verdict() {
        let line_of_one = LiveVerdict { verdict: Verdict::LineProblem, one_path: true };
        let line_of_two = lv(Verdict::LineProblem);
        assert_eq!(hold().verdict(line_of_one, lv(Verdict::WifiProblem), LATE, t0()), line_of_one, "late tick: held");
        assert_eq!(hold().verdict(line_of_two, line_of_one, LATE, t0()), line_of_two, "late tick: held");
        assert_eq!(hold().verdict(line_of_two, line_of_one, ON_TIME, t0()), line_of_one, "on time: the pair of the tick");
    }

    #[test]
    fn an_outage_is_not_hidden_when_every_tick_is_late() {
        let limit = classify::limits::MAX_HELD_OVERRUN_TICKS;
        let mut hold = hold();
        for i in 0..limit {
            assert_eq!(hold.verdict(lv(Verdict::AllOk), lv(Verdict::RouterProblem), LATE, t0()), lv(Verdict::AllOk), "late tick {i}: held");
        }
        assert_eq!(
            hold.verdict(lv(Verdict::AllOk), lv(Verdict::RouterProblem), LATE, t0()),
            lv(Verdict::RouterProblem),
            "too many late ticks: the tick's verdict"
        );
        // A tick on time starts the count again.
        assert_eq!(hold.verdict(lv(Verdict::AllOk), lv(Verdict::AllOk), ON_TIME, t0()), lv(Verdict::AllOk));
        assert_eq!(
            hold.verdict(lv(Verdict::AllOk), lv(Verdict::RouterProblem), LATE, t0()),
            lv(Verdict::AllOk),
            "held again after a tick on time"
        );
    }

    /// Feeds ticks (`(verdict of the tick, late)`, one per second) to a hold and an outage alert
    /// as `tick_loop` does. Returns the alerts with the index of their tick.
    fn alerts(ticks: impl IntoIterator<Item = (Verdict, Late)>, min_outage_s: u64) -> Vec<(i64, notify::AlertMsg)> {
        let (mut hold, mut alert) = (hold(), OutageAlert::default());
        let (mut verdict, mut since) = (Verdict::Unknown, t0());
        let mut out = vec![];
        for (i, (of_tick, late)) in (0i64..).zip(ticks) {
            let at = t0() + Duration::seconds(i);
            let v = hold.verdict(lv(verdict), lv(of_tick), late, at).verdict;
            if v != verdict {
                (verdict, since) = (v, at);
            }
            let live = LiveVerdict { verdict, one_path: false };
            out.extend(alert.decide(live, hold.outage_since(since), hold.host_stalled(), at, min_outage_s).map(|m| (i, m)));
        }
        out
    }

    #[test]
    fn an_outage_alerts_as_a_host_stall_until_enough_ticks_are_on_time() {
        // The task 0147 hole: the host is late for the hold plus 58 ticks, then on time; the
        // verdict goes on. One tick on time used to clear the mark: the urgent "outage" alert
        // came at 60 s, of which 59 s were a stalled host.
        let late = classify::limits::MAX_HELD_OVERRUN_TICKS + 58;
        let ok = std::iter::once((Verdict::AllOk, ON_TIME));
        let stall = std::iter::repeat_n((Verdict::RouterProblem, LATE), late as usize);
        let on_time = std::iter::repeat_n((Verdict::RouterProblem, ON_TIME), 200);
        let recovery = std::iter::once((Verdict::AllOk, ON_TIME));
        let got = alerts(ok.chain(stall).chain(on_time).chain(recovery), 60);
        let sum: Vec<(i64, &str, bool)> = got.iter().map(|(i, m)| (*i, m.key.as_str(), m.urgent)).collect();
        // The verdict starts on the first late tick after the hold (tick 6); 60 s later the host
        // is not yet on time for 5 ticks: the alert names the host.
        let first_on_time = 1 + i64::from(late);
        let cleared = first_on_time + i64::from(classify::limits::STALL_CLEAR_ON_TIME_TICKS) - 1;
        let end = first_on_time + 200;
        assert_eq!(
            sum,
            [
                (66, "outage:router_problem:host_stalled", false),
                (cleared + 60, "outage:router_problem", true),
                (end, "outage:recovery", false),
            ],
            "the urgent alert comes 60 s after the mark cleared"
        );
        assert!(got[0].1.title.contains("host stalled") && got[0].1.title.contains("not confirmed"), "{}", got[0].1.title);
        assert_eq!(got[1].1.title, "linkwatch outage: router_problem");
        let body = &got[0].1.body;
        assert!(body.contains("started late") && body.contains("ran long"), "both causes of a late tick: {body}");
    }

    #[test]
    fn the_stall_mark_needs_every_tick_on_time_and_does_not_come_back_on_held_ticks() {
        let limit = classify::limits::MAX_HELD_OVERRUN_TICKS;
        let need = classify::limits::STALL_CLEAR_ON_TIME_TICKS;
        let mut hold = hold();
        for _ in 0..limit {
            hold.verdict(lv(Verdict::AllOk), lv(Verdict::RouterProblem), LATE, t0());
            assert!(!hold.host_stalled(), "held ticks keep the old verdict: nothing to mark");
        }
        let v = hold.verdict(lv(Verdict::AllOk), lv(Verdict::RouterProblem), LATE, t0());
        assert!(hold.host_stalled(), "the verdict came from a late tick after the hold");
        // Ticks on time, broken by one late tick: the count starts again.
        for _ in 1..need {
            hold.verdict(v, v, ON_TIME, t0());
        }
        hold.verdict(v, v, LATE, t0());
        for _ in 1..need {
            hold.verdict(v, v, ON_TIME, t0());
            assert!(hold.host_stalled(), "fewer than {need} ticks on time in a row");
        }
        let at = t0() + Duration::seconds(100);
        hold.verdict(v, v, ON_TIME, at);
        assert!(!hold.host_stalled(), "{need} ticks on time in a row clear the mark");
        assert_eq!(hold.outage_since(t0()), at, "the outage time of the alert starts again");
        assert_eq!(hold.outage_since(at + Duration::seconds(1)), at + Duration::seconds(1), "a later verdict keeps its start");
        // A late tick after that is held again: the mark does not come back.
        assert_eq!(hold.verdict(v, lv(Verdict::RouterProblem), LATE, t0()), lv(Verdict::RouterProblem));
        assert!(!hold.host_stalled());
        // A slower debounce needs more ticks on time: one more than the settle window.
        assert_eq!(OverrunHold::new(need + 4).clear_after, 2 * (need + 3) + 1);
    }

    /// Review 0304 f1 and f6: a tick on time right after a long tick (its probes ran longer than
    /// the limit) can still fail from the host's stall. It counts as late for the hold, so the
    /// settle window (task 0333) starts after it. After a tick late for another cause (late
    /// start, an RTT above the timeout) the next tick on time is the first tick of the window.
    #[test]
    fn the_tick_after_a_long_tick_counts_as_late() {
        let (long, after) = (Late { overrun: true, after_long_run: false }, Late { overrun: false, after_long_run: true });
        let (ok, rp) = (Verdict::AllOk, Verdict::RouterProblem);
        let (lv_ok, lv_rp) = (lv(ok), lv(rp));
        let settle = 2 * (crate::model::classify_cfg::DEFAULT_DEBOUNCE_TICKS as usize - 1);
        // The index of the first tick that shows the verdict of the ticks (`rp`).
        let shown = |first_ticks: &[Late]| {
            let mut h = hold();
            let on_time = std::iter::repeat(ON_TIME);
            first_ticks.iter().copied().chain(on_time).take(20).position(|l| h.verdict(lv_ok, lv_rp, l, t0()) == lv_rp)
        };
        assert_eq!(shown(&[long, after]), Some(2 + settle), "the tick after the long tick is held, then the window");
        assert_eq!(shown(&[LATE]), Some(1 + settle), "late for another cause: the window starts on the next tick");
        // Long ticks and failures on time in turn: the outage alert names the host, never the
        // network. Since task 0333 the same for ticks late for another cause: the settle window
        // never ends, and the cap of the hold shows the verdict with the stall mark.
        let keys = |turns: [(Verdict, Late); 2]| {
            let got = alerts(std::iter::once((ok, ON_TIME)).chain(turns.into_iter().cycle().take(80)), 60);
            got.iter().map(|(_, m)| (m.key.clone(), m.urgent)).collect::<Vec<_>>()
        };
        assert_eq!(keys([(rp, long), (rp, after)]), [("outage:router_problem:host_stalled".to_string(), false)]);
        assert_eq!(keys([(rp, LATE), (rp, ON_TIME)]), [("outage:router_problem:host_stalled".to_string(), false)]);
        // Review round 3 f1: the same freezes after the verdict was already bad on time. The tick
        // after a long tick keeps the same verdict, but it is late: the stall mark comes.
        let bad_first = std::iter::once((ok, ON_TIME)).chain([(rp, ON_TIME); 3]);
        let got = alerts(bad_first.chain([(rp, long), (rp, after)].into_iter().cycle().take(80)), 60);
        let got: Vec<_> = got.iter().map(|(_, m)| (m.key.as_str(), m.urgent)).collect();
        assert_eq!(got, [("outage:router_problem:host_stalled", false)]);
    }

    #[test]
    fn a_live_layer_of_one_path_says_that_the_router_is_not_excluded() {
        // Task 0300 (ADR 0010): the alert of one path has the caveat of the headline.
        let caveat = lw_core::verdict::ROUTER_NOT_EXCLUDED;
        let rows = [
            (Verdict::LineProblem, true, true),
            (Verdict::Dns, true, true),
            (Verdict::LineProblem, false, false),
            (Verdict::SinglePath, true, false),
            (Verdict::WifiProblem, true, false),
        ];
        for (verdict, one_path, says) in rows {
            let live = LiveVerdict { verdict, one_path };
            let msg = OutageAlert::default().decide(live, t0(), false, t0() + Duration::seconds(60), 30).expect("an outage alert");
            assert_eq!(msg.body.ends_with(caveat), says, "{live:?}: {}", msg.body);
        }
    }
}
