//! Unit rows of [`OverrunHold`]. Each row gives the class of a tick on time as an input; it is
//! never taken from the verdict of the tick (task 0343 rule 20). The rows with the real path
//! classifiers: `stall_tests`.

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
/// Evidence on time: a path without our own activity is bad.
const E: TickClass = TickClass::Evidence;
/// No path is bad on time (also when the debounced verdict still is).
const G: TickClass = TickClass::Good;

#[test]
fn a_late_tick_does_not_change_the_live_verdict() {
    // The host stalled: every probe of this tick timed out and the paths look dead.
    let stalled = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::LanDown)], true);
    assert_eq!(stalled, Verdict::RouterProblem);
    let stalled = lv(stalled);
    assert_eq!(hold().verdict(lv(Verdict::AllOk), stalled, LATE, G, t0()), lv(Verdict::AllOk), "late tick: the held verdict stays");
    assert_eq!(hold().verdict(lv(Verdict::Unknown), stalled, LATE, G, t0()), lv(Verdict::Unknown), "also before the first verdict");
    assert_eq!(
        hold().verdict(lv(Verdict::AllOk), stalled, ON_TIME, E, t0()),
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
    assert_eq!(hold().verdict(line_of_one, lv(Verdict::WifiProblem), LATE, E, t0()), line_of_one, "late tick: held");
    assert_eq!(hold().verdict(line_of_two, line_of_one, LATE, E, t0()), line_of_two, "late tick: held");
    assert_eq!(hold().verdict(line_of_two, line_of_one, ON_TIME, E, t0()), line_of_one, "on time: the pair of the tick");
}

#[test]
fn an_outage_is_not_hidden_when_every_tick_is_late() {
    let limit = classify::limits::MAX_HELD_OVERRUN_TICKS;
    let (ok, rp) = (lv(Verdict::AllOk), lv(Verdict::RouterProblem));
    let mut hold = hold();
    for i in 0..limit {
        assert_eq!(hold.verdict(ok, rp, LATE, G, t0()), ok, "late tick {i}: held");
    }
    assert_eq!(hold.verdict(ok, rp, LATE, G, t0()), rp, "too many late ticks: the tick's verdict");
    // A tick on time starts the count again.
    assert_eq!(hold.verdict(ok, ok, ON_TIME, G, t0()), ok);
    assert_eq!(hold.verdict(ok, rp, LATE, G, t0()), ok, "held again after a tick on time");
}

/// What a hold and an outage alert make of some ticks, as `tick_loop` does.
struct Fed {
    /// The shown verdict and the stall mark after each tick.
    shown: Vec<(LiveVerdict, bool)>,
    /// The alerts with the index of their tick.
    alerts: Vec<(i64, notify::AlertMsg)>,
}

/// Feeds ticks (`(verdict of the tick, late, class)`, one per second) to a hold and an outage
/// alert, from a shown `Unknown`.
fn feed(ticks: impl IntoIterator<Item = (LiveVerdict, Late, TickClass)>, min_outage_s: u64) -> Fed {
    let (mut hold, mut alert) = (hold(), OutageAlert::default());
    let (mut live, mut since) = (lv(Verdict::Unknown), t0());
    let mut fed = Fed { shown: vec![], alerts: vec![] };
    for (i, (of_tick, late, class)) in (0i64..).zip(ticks) {
        let at = t0() + Duration::seconds(i);
        let v = hold.verdict(live, of_tick, late, class, at);
        if v.verdict != live.verdict {
            since = at;
        }
        live = v;
        fed.alerts.extend(alert.decide(live, hold.outage_since(since), hold.alert_gate(), at, min_outage_s).map(|m| (i, m)));
        fed.shown.push((live, hold.host_stalled()));
    }
    fed
}

/// [`feed`] for verdicts of more than one path; returns the alerts.
fn alerts(ticks: impl IntoIterator<Item = (Verdict, Late, TickClass)>, min_outage_s: u64) -> Vec<(i64, notify::AlertMsg)> {
    feed(ticks.into_iter().map(|(v, l, c)| (lv(v), l, c)), min_outage_s).alerts
}

#[test]
fn an_outage_alerts_as_a_host_stall_until_enough_ticks_are_on_time() {
    // The task 0147 hole: the host is late for the hold plus 58 ticks, then on time; the
    // verdict goes on. One tick on time used to clear the mark: the urgent "outage" alert
    // came at 60 s, of which 59 s were a stalled host.
    let late = classify::limits::MAX_HELD_OVERRUN_TICKS + 58;
    let rp = Verdict::RouterProblem;
    let ok = std::iter::once((Verdict::AllOk, ON_TIME, G));
    let stall = std::iter::repeat_n((rp, LATE, E), late as usize);
    let on_time = std::iter::repeat_n((rp, ON_TIME, E), 200);
    let recovery = std::iter::once((Verdict::AllOk, ON_TIME, G));
    let got = alerts(ok.chain(stall).chain(on_time).chain(recovery), 60);
    let sum: Vec<(i64, &str, bool)> = got.iter().map(|(i, m)| (*i, m.key.as_str(), m.urgent)).collect();
    // The verdict starts on the first late tick after the hold (tick 6); 60 s later the host
    // is not yet on time for 5 ticks: the alert names the host.
    let first_on_time = 1 + i64::from(late);
    let cleared = first_on_time + i64::from(classify::limits::STALL_CLEAR_ON_TIME_TICKS) - 1;
    let end = first_on_time + 200;
    assert_eq!(
        sum,
        [(66, "outage:router_problem:host_stalled", false), (cleared + 60, "outage:router_problem", true), (end, "outage:recovery", false),],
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
        hold.verdict(lv(Verdict::AllOk), lv(Verdict::RouterProblem), LATE, G, t0());
        assert!(!hold.host_stalled(), "held ticks keep the old verdict: nothing to mark");
    }
    let v = hold.verdict(lv(Verdict::AllOk), lv(Verdict::RouterProblem), LATE, G, t0());
    assert!(hold.host_stalled(), "the verdict came from a late tick after the hold");
    // Ticks on time, broken by one late tick: the count starts again.
    for _ in 1..need {
        hold.verdict(v, v, ON_TIME, G, t0());
    }
    hold.verdict(v, v, LATE, G, t0());
    for _ in 1..need {
        hold.verdict(v, v, ON_TIME, G, t0());
        assert!(hold.host_stalled(), "fewer than {need} ticks on time in a row");
    }
    let at = t0() + Duration::seconds(100);
    hold.verdict(v, v, ON_TIME, G, at);
    assert!(!hold.host_stalled(), "{need} ticks on time in a row clear the mark");
    assert_eq!(hold.outage_since(t0()), at, "the outage time of the alert starts again");
    assert_eq!(hold.outage_since(at + Duration::seconds(1)), at + Duration::seconds(1), "a later verdict keeps its start");
    // A late tick after that is held again: the mark does not come back.
    assert_eq!(hold.verdict(v, lv(Verdict::RouterProblem), LATE, G, t0()), lv(Verdict::RouterProblem));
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
    // The index of the first tick that shows the verdict of the ticks (`rp`): the ticks on time
    // are good, the debounced paths still keep the stall.
    let shown = |first_ticks: &[Late]| {
        let mut h = hold();
        let on_time = std::iter::repeat(ON_TIME);
        first_ticks.iter().copied().chain(on_time).take(20).position(|l| h.verdict(lv_ok, lv_rp, l, G, t0()) == lv_rp)
    };
    assert_eq!(shown(&[long, after]), Some(2 + settle), "the tick after the long tick is held, then the window");
    assert_eq!(shown(&[LATE]), Some(1 + settle), "late for another cause: the window starts on the next tick");
    // Long ticks and ticks on time in turn: the outage alert names the host, never the
    // network. Since task 0333 the same for ticks late for another cause: the settle window
    // never ends, and the cap of the hold shows the verdict with the stall mark.
    let keys = |turns: [(Verdict, Late, TickClass); 2]| {
        let got = alerts(std::iter::once((ok, ON_TIME, G)).chain(turns.into_iter().cycle().take(80)), 60);
        got.iter().map(|(_, m)| (m.key.clone(), m.urgent)).collect::<Vec<_>>()
    };
    let stall_alert = [("outage:router_problem:host_stalled".to_string(), false)];
    assert_eq!(keys([(rp, long, G), (rp, after, G)]), stall_alert);
    assert_eq!(keys([(rp, LATE, G), (rp, ON_TIME, G)]), stall_alert);
    // Review round 3 f1: the same freezes after the verdict was already bad on time. The tick
    // after a long tick keeps the same verdict, but it is late: the stall mark comes.
    let bad_first = std::iter::once((ok, ON_TIME, G)).chain([(rp, ON_TIME, E); 3]);
    let got = alerts(bad_first.chain([(rp, long, E), (rp, after, E)].into_iter().cycle().take(80)), 60);
    let got: Vec<_> = got.iter().map(|(_, m)| (m.key.as_str(), m.urgent)).collect();
    assert_eq!(got, [("outage:router_problem:host_stalled", false)]);
}

/// Task 0343 row R6b (Gemini 0340 r1 f2, the one-path fact): R11 at the hold level. The verdict
/// of the tick on time flips between the router layer of two paths and of one path; a late tick
/// every 5 ticks. The confirmed outage shows the verdict of each tick on time and holds it over
/// the late ticks: no window, no mark, the urgent alert on time.
#[test]
fn r6b_a_periodic_late_tick_holds_a_confirmed_outage_whose_one_path_fact_flips() {
    let ok = lv(Verdict::AllOk);
    let of = |i: usize| LiveVerdict { verdict: Verdict::RouterProblem, one_path: i % 2 == 1 };
    // Ticks 0 and 1: the paths fail on time, their debounced states are still good.
    let mut ticks = vec![(ok, ON_TIME, E), (ok, ON_TIME, E)];
    ticks.extend((2..5).map(|i| (of(i), ON_TIME, E)));
    ticks.extend((5..55).map(|i| if (i - 5) % 5 == 0 { (of(i), LATE, E) } else { (of(i), ON_TIME, E) }));
    let fed = feed(ticks.iter().copied(), 10);
    for (i, ((got, mark), (of_tick, late, _))) in fed.shown.iter().zip(&ticks).enumerate().skip(2) {
        assert!(!mark, "tick {i}: no mark");
        let want = if late.overrun { fed.shown[i - 1].0 } else { *of_tick };
        assert_eq!(*got, want, "tick {i}");
    }
    let got: Vec<_> = fed.alerts.iter().map(|(i, m)| (*i, m.key.as_str(), m.urgent)).collect();
    assert_eq!(got, [(12, "outage:router_problem", true)]);
}

/// Task 0343 row R15 (Opus 0340 r2 f2): good ticks on time with a bad debounced verdict (the
/// paths still keep the stall) are no evidence: the window holds them.
#[test]
fn r15_good_ticks_on_time_with_a_bad_debounced_verdict_are_held() {
    let (ok, rp) = (lv(Verdict::AllOk), lv(Verdict::RouterProblem));
    let ticks = [(rp, LATE, G); 3].into_iter().chain([(rp, ON_TIME, G); 4]);
    let mut hold = hold();
    for (i, (of_tick, late, class)) in ticks.enumerate() {
        assert_eq!(hold.verdict(ok, of_tick, late, class, t0()), ok, "tick {i}");
        assert!(!hold.host_stalled(), "tick {i}");
        assert_eq!(hold.alert_gate(), AlertGate::Closed, "tick {i}");
    }
}
