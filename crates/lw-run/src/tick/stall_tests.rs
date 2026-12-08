//! Task 0333: the live verdict after a held run of late ticks, with the real path classifiers.
//! The debounced path states take the bad states of late ticks; the hold must not show them on
//! the on-time ticks that follow, and must not hide a real outage for ever.

use super::*;

use crate::config::Classify;
use chrono::{Duration as CD, TimeZone, Utc};

/// One tick of a path: the gateway and the internet answer (`up`), or neither does (with
/// `t.gw_only` the gateway still answers). With `t.partial` one of the three internet targets
/// does not answer; with `t.scan` our Wi-Fi scan runs on `wlo1`; with `t.eth_no_ip` `eth0` has
/// carrier but no address.
fn sample(iface: &str, role: IfaceRole, up: bool, t: T) -> Sample {
    let (partial, overrun) = (t.partial, t.late.overrun);
    let probe = if up || t.gw_only { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
    Sample {
        iface: iface.into(),
        role,
        link: LinkState {
            present: true,
            up: true,
            carrier: !(t.wifi_down && role == IfaceRole::Wifi),
            ipv4: (!(t.eth_no_ip && role == IfaceRole::Ethernet)).then_some(Ipv4Addr::new(192, 0, 2, 5)),
            prefix_len: Some(24),
            gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
            rx_bytes: 0,
            tx_bytes: 0,
        },
        gw: Some(probe),
        isp: None,
        net: MultiResult { ok: if up { 3 - u8::from(partial) } else { 0 }, of: 3, rtt_ms: up.then_some(15.0) },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state: PathState::Unknown,
        speedtest_active: t.speedtest,
        overrun,
        scan_active: t.scan && role == IfaceRole::Wifi,
        t: None,
        freq_mhz: None,
        pkt_delta: None,
    }
}

/// A tick: the Wi-Fi and the Ethernet path up or dead, and the lateness of the tick.
#[derive(Clone, Copy)]
struct T {
    wifi: bool,
    eth: bool,
    /// One internet target of each path does not answer.
    partial: bool,
    /// A dead path still gets an answer from its gateway (the failure is beyond the router).
    gw_only: bool,
    /// Our Wi-Fi scan runs on `wlo1` in this tick.
    scan: bool,
    /// `eth0` has carrier but no address (`no_ip`): it takes part, but it is not comparable.
    eth_no_ip: bool,
    /// Our speed test runs (both paths).
    speedtest: bool,
    /// `wlo1` lost its carrier (`link_down`).
    wifi_down: bool,
    late: Late,
}

const ON_TIME: Late = Late { overrun: false, after_long_run: false };
const LATE: Late = Late { overrun: true, after_long_run: false };
/// The tick on time right after a long tick: it counts as late.
const AFTER_LONG: Late = Late { overrun: false, after_long_run: true };

const OK: T = T {
    wifi: true,
    eth: true,
    partial: false,
    gw_only: false,
    scan: false,
    eth_no_ip: false,
    speedtest: false,
    wifi_down: false,
    late: ON_TIME,
};
const DEAD: T = OK.dead();
/// A late tick of a stalled host: every probe timed out.
const STALL: T = DEAD.late(LATE);
const LATE_OK: T = OK.late(LATE);
/// The Wi-Fi path dead, the Ethernet path up, on time.
const WIFI_DEAD: T = T { wifi: false, ..OK };
/// A tick on time on which one internet target of each path did not answer.
const PARTIAL: T = T { partial: true, ..OK };
/// The same, late.
const LATE_PARTIAL: T = PARTIAL.late(LATE);
/// A long tick (its probes ran long): late, both paths dead.
const LONG: T = STALL;
/// The tick on time after [`LONG`]: late for the hold, both paths dead.
const AFTER: T = DEAD.late(AFTER_LONG);
/// On time: the gateways answer, the internet is dead on both paths (`UpstreamProblem`).
const UP_DEAD: T = T { gw_only: true, ..DEAD };
/// On time: our speed test runs, both paths dead (class own).
const SPEEDTEST_DEAD: T = T { speedtest: true, ..DEAD };
/// On time: `eth0` dead, `wlo1` up.
const ETH_DEAD: T = T { eth: false, ..OK };
/// On time: our speed test runs, `wlo1` dead, `eth0` up (class own).
const SPEEDTEST_WIFI_DEAD: T = T { speedtest: true, ..WIFI_DEAD };
/// On time: our scan runs on `wlo1`, and `wlo1` lost its carrier; `eth0` has no address.
const SCAN_LINK_DOWN: T = T { scan: true, wifi_down: true, ..OK }.eth_no_ip();
/// On time: `wlo1` scans and is dead, `eth0` is up.
const SCAN: T = T { scan: true, ..WIFI_DEAD };

impl T {
    const fn dead(self) -> T {
        T { wifi: false, eth: false, ..self }
    }

    const fn late(self, late: Late) -> T {
        T { late, ..self }
    }

    /// The same tick with `eth0` without an address.
    const fn eth_no_ip(self) -> T {
        T { eth_no_ip: true, ..self }
    }
}

/// The live loop of two paths over `ticks`, after ten good ticks.
struct Run {
    /// The shown verdict and the stall mark after each tick.
    shown: Vec<(Verdict, bool)>,
    /// The outage alerts: key and urgency.
    alerts: Vec<(String, bool)>,
    /// After each tick: the debounced state of a path is `Degraded`.
    degraded: Vec<bool>,
    /// The outage alerts with the index of their tick: key and urgency.
    alerts_at: Vec<(usize, String, bool)>,
    /// After each tick: the headline of the live verdict is the stall view (code
    /// `live_host_stalled`, task 0364), from `verdict::headline` over an empty report.
    stall_view: Vec<bool>,
    /// After each tick: the index of the tick where the outage time of the alert starts
    /// ([`OverrunHold::outage_since`]; negative: in the ten good ticks before).
    outage_since: Vec<i64>,
}

/// The live verdict after each tick, as `tick_loop` makes it: the real classifiers and on-time
/// states of two paths, the verdicts and the class of the tick (`Paths::record`) and the step of the tick loop
/// ([`VerdictTrack::step`]: the hold and the outage alert; `min_outage_s` 10).
fn live(debounce_ticks: u32, ticks: &[T]) -> Run {
    live_with(debounce_ticks, ticks, 10)
}

/// [`live`] with the alert after `min_outage_s`.
fn live_with(debounce_ticks: u32, ticks: &[T], min_outage_s: u64) -> Run {
    live_on(&[("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)], debounce_ticks, ticks, min_outage_s)
}

/// [`live_with`] on other paths. A wired path takes the `eth` fields of a tick.
fn live_on(paths: &[(&str, IfaceRole)], debounce_ticks: u32, ticks: &[T], min_outage_s: u64) -> Run {
    let t0 = Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap();
    let cfg = Classify { debounce_ticks, ..Classify::default() };
    let mut cs: Vec<_> = paths.iter().map(|_| (PathClassifier::new(cfg.clone(), t0), OnTimePath::new(debounce_ticks))).collect();
    let (mut hop, mut track, mut had_link) = (IspHop::new(None), VerdictTrack::new(debounce_ticks, min_outage_s, t0), HashMap::new());
    let mut run = Run { shown: vec![], alerts: vec![], degraded: vec![], alerts_at: vec![], stall_view: vec![], outage_since: vec![] };
    for (i, t) in (0i64..).zip(std::iter::repeat_n(OK, 10).chain(ticks.iter().copied())) {
        let at = t0 + CD::seconds(i);
        let mut tp = TickPaths::default();
        for ((name, role), (c, on_time)) in paths.iter().zip(cs.iter_mut()) {
            let up = if *role == IfaceRole::Wifi { t.wifi } else { t.eth };
            let s = sample(name, *role, up, t);
            let (inst, _) = classify_sample(c, &mut hop, &s, at);
            on_time.feed(inst, c.own_activity(), t.late.host_late());
            if note_link(&mut had_link, name, *role, s.link.carrier, at) {
                tp.take_part(c, on_time, *role, inst);
            }
        }
        let step = track.step(tp.of_tick(hop.known()), tp.on_time(hop.known()), t.late, tp.class(), at);
        let msg = step.alert;
        if let Some(m) = &msg
            && i >= 10
        {
            run.alerts_at.push((i as usize - 10, m.key.clone(), m.urgent));
        }
        run.alerts.extend(msg.map(|m| (m.key, m.urgent)));
        if i >= 10 {
            run.outage_since.push((track.outage_since() - t0).num_seconds() - 10);
            run.shown.push((step.live.verdict, track.host_stalled()));
            let headline = lw_core::verdict::headline(&lw_core::analyze::Report::default(), Some(step.live));
            run.stall_view.push(headline.code == "live_host_stalled");
            run.degraded.push(tp.states().iter().any(|p| p.state == PathState::Degraded));
        }
    }
    run
}

/// The shown verdicts of `ticks`.
fn verdicts(debounce_ticks: u32, ticks: &[T]) -> Vec<Verdict> {
    live(debounce_ticks, ticks).shown.into_iter().map(|(v, _)| v).collect()
}

/// The index of the first tick that shows `v`.
fn first(got: &[Verdict], v: Verdict) -> Option<usize> {
    got.iter().position(|g| *g == v)
}

/// The parts in order: `n` copies of `t` each.
fn ticks(parts: &[(T, usize)]) -> Vec<T> {
    parts.iter().flat_map(|(t, n)| std::iter::repeat_n(*t, *n)).collect()
}

const RP: Verdict = Verdict::RouterProblem;
const LIGHT_TO_DETAILED: [u32; 5] = [1, 2, 3, 5, 6];
const LIMIT: usize = classify::limits::MAX_HELD_OVERRUN_TICKS as usize;

/// The debounces of [`LIGHT_TO_DETAILED`] whose `debounce` late ticks stay inside the hold: only
/// there can late ticks alone make the debounced paths bad. With more, the `debounce`-th late
/// tick is past the hold and shows its verdict with the stall mark
/// (`a_late_tick_past_the_hold_shows_with_the_mark_and_ends_the_window`); fewer late ticks leave
/// the paths good. For a row that needs bad paths after the stall alone.
fn held_debounces() -> impl Iterator<Item = u32> {
    LIGHT_TO_DETAILED.into_iter().filter(|d| *d as usize <= LIMIT)
}

#[test]
fn a_held_stall_does_not_show_on_the_on_time_ticks_after_it() {
    for debounce in LIGHT_TO_DETAILED {
        for late in 1..=LIMIT {
            let got = verdicts(debounce, &ticks(&[(STALL, late), (OK, 12)]));
            assert_eq!(first(&got, RP), None, "debounce {debounce}, {late} late ticks: {got:?}");
        }
    }
}

/// Control: the router fails on time after the stall. It shows on the `debounce`-th tick on time,
/// as without the stall (task 0343 D1, row R17: `debounce` failures on time in a row confirm it),
/// without the stall mark. Before task 0343 it showed on the `2 * debounce - 1`-th.
#[test]
fn an_outage_on_time_after_a_stall_shows_after_the_settle_window() {
    for debounce in LIGHT_TO_DETAILED {
        let d = debounce as usize;
        let alone = verdicts(debounce, &[DEAD; 12]);
        assert_eq!(first(&alone, RP), Some(d - 1), "an outage without a stall: {alone:?}");
        for late in 1..=LIMIT {
            let run = live(debounce, &ticks(&[(STALL, late), (DEAD, 12)]));
            let got: Vec<_> = run.shown.iter().map(|(v, _)| *v).collect();
            let at = late + d - 1;
            assert_eq!(first(&got, RP), Some(at), "debounce {debounce}, {late} late ticks: {got:?}");
            assert!(!run.shown[at].1, "no stall mark: {:?}", run.shown);
        }
    }
}

/// Review 1 row A: one late tick inside the window starts the recovery count of the paths again.
#[test]
fn a_late_tick_in_the_window_starts_it_again() {
    let got = verdicts(3, &[STALL, STALL, STALL, OK, STALL, OK, OK, OK, OK]);
    assert_eq!(first(&got, RP), None, "{got:?}");
}

/// Review 1 row C: two ticks on time, a late tick, then ticks on time.
#[test]
fn a_late_tick_after_two_ticks_on_time_starts_the_window_again() {
    let got = verdicts(3, &[STALL, STALL, STALL, OK, OK, STALL, OK, OK, OK, OK]);
    assert_eq!(first(&got, RP), None, "{got:?}");
}

/// Review 1 row D: two late ticks and one bad tick on time make a debounced outage; the ticks on
/// time after it are good.
#[test]
fn a_bad_tick_on_time_that_ends_a_late_run_does_not_show() {
    for debounce in LIGHT_TO_DETAILED.into_iter().filter(|d| *d > 1) {
        let d = debounce as usize;
        for bad in 1..d {
            let got = verdicts(debounce, &ticks(&[(STALL, d - bad), (DEAD, bad), (OK, 2 * d)]));
            assert_eq!(first(&got, RP), None, "debounce {debounce}, {bad} bad ticks on time: {got:?}");
        }
    }
}

/// Review 1 row B: a stall, then good ticks on time and late ticks in turn. The debounced paths
/// never recover; the hold ends at its cap with the stall mark: no urgent alert.
#[test]
fn late_and_good_ticks_in_turn_end_the_hold_with_the_stall_mark() {
    let mut t = vec![STALL; 3];
    t.extend([OK, STALL].iter().copied().cycle().take(40));
    let run = live(3, &t);
    assert!(run.alerts.iter().all(|(_, urgent)| !urgent), "{:?}", run.alerts);
    assert_eq!(run.alerts, [("outage:router_problem:host_stalled".to_string(), false)]);
    assert!(run.shown.last().is_some_and(|(v, stalled)| *v == RP && *stalled), "{:?}", run.shown);
}

/// The router dead, late and on-time ticks in turn: the outage shows at the cap of the hold with
/// the stall mark, and stays.
#[test]
fn an_outage_shows_when_late_and_bad_ticks_come_in_turn() {
    let t: Vec<T> = [STALL, DEAD].into_iter().cycle().take(30).collect();
    let run = live(3, &t);
    let got: Vec<_> = run.shown.iter().map(|(v, _)| *v).collect();
    let from = first(&got, RP).expect("the outage shows");
    // The first tick on time shows `AllOk` (the paths are not bad yet), then nine held ticks: the
    // cap of debounce 3 (5 + 4).
    assert_eq!(from, LIMIT + 5, "the cap: {got:?}");
    assert!(run.shown[from..].iter().all(|(v, stalled)| *v == RP && *stalled), "{:?}", run.shown);
}

/// Review 0333 r2 f4 (task 0333 Decisions, a broken stall reaches the cap): with debounce 3,
/// `STALL, OK, STALL x5` holds 6 ticks, so the cap (9) comes one tick earlier than after a clean
/// stall. The mark names the host: no urgent alert.
#[test]
fn a_broken_stall_reaches_the_cap_one_tick_earlier() {
    let broken = [STALL, OK, STALL, STALL, STALL, STALL, STALL];
    // Task 0343 D1 (row R18): an outage on time shows on its 3rd failure on time, without the
    // mark. Before task 0343 it showed on the 4th, at the cap, with the mark.
    let run = live(3, &[&broken[..], &[DEAD; 4]].concat());
    let got: Vec<_> = run.shown.iter().map(|(v, _)| *v).collect();
    assert_eq!(first(&got, RP), Some(9), "{got:?}");
    assert_eq!(run.shown[9..], [(RP, false), (RP, false)], "{:?}", run.shown);
    // A stall that ends on time shows for one tick (the 4th on time), with the stall mark.
    let run = live(3, &[&broken[..], &[DEAD, DEAD, OK, OK, OK]].concat());
    let rp: Vec<_> = run.shown.iter().enumerate().filter(|(_, s)| s.0 == RP).collect();
    assert_eq!(rp, [(10, &(RP, true))], "{:?}", run.shown);
    assert!(run.alerts.iter().all(|(_, urgent)| !urgent), "{:?}", run.alerts);
}

/// Gemini f1: a recovery across a late tick shows on the first tick on time whose verdict is
/// `AllOk`; a held bad verdict on good ticks would lengthen the outage of the alert.
#[test]
fn a_recovery_across_a_late_tick_is_not_held() {
    for debounce in LIGHT_TO_DETAILED {
        let d = debounce as usize;
        // The paths recover on the late tick (the `debounce`-th good tick); the next tick shows it.
        let got = verdicts(debounce, &ticks(&[(DEAD, 12), (OK, d - 1), (LATE_OK, 1), (OK, 1)]));
        assert_eq!(first(&got[12..], Verdict::AllOk), Some(d), "debounce {debounce}: {got:?}");
        // A long tick, the tick after it (late), then good ticks on time.
        let got = verdicts(debounce, &ticks(&[(DEAD, 12), (DEAD.late(LATE), 1), (OK.late(AFTER_LONG), 1), (OK, d)]));
        assert_eq!(first(&got[12..], Verdict::AllOk), Some(d.max(2)), "debounce {debounce}: {got:?}");
    }
}

/// Gemini f3: one late tick past the hold shows the verdict with the stall mark and ends the
/// settle window. A change on time after it (the Ethernet path recovers) is not held.
#[test]
fn a_late_tick_past_the_hold_shows_with_the_mark_and_ends_the_window() {
    let wifi_layer = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
    for debounce in LIGHT_TO_DETAILED {
        let d = debounce as usize;
        let run = live(debounce, &ticks(&[(STALL, LIMIT + 1), (WIFI_DEAD, 2 * d + 2)]));
        let at = run.shown.get(LIMIT).copied();
        assert_eq!(at, Some((RP, true)), "debounce {debounce}: the tick past the hold: {:?}", run.shown);
        let got: Vec<_> = run.shown.iter().map(|(v, _)| *v).collect();
        assert_eq!(first(&got, wifi_layer), Some(LIMIT + d), "debounce {debounce}: {got:?}");
    }
}

/// Review 0333 r2 f2: on-time flapping after a stall (`OK x (debounce - 1), DEAD` again and
/// again). The paths never get `debounce` good ticks in a row, so their debounced state stays
/// bad, as on master. After the settle window the hold shows it without the stall mark, with the
/// same verdicts as the same flapping after an outage on time; the same flapping alone stays
/// `AllOk` (task 0333 Decisions: no flap rule). From debounce 2: with debounce 1 the input is
/// `DEAD` on every tick, not flapping. Task 0371 (spec case C15): after the stall no path is bad
/// on time (each path is bad on one tick of `debounce`), so no urgent alert goes, and no other
/// outage alert (spec question 1). After the outage on time the urgent alert goes as before.
#[test]
fn on_time_flapping_after_a_stall_shows_as_after_an_outage_on_time() {
    for debounce in held_debounces().filter(|d| *d >= 2) {
        let d = debounce as usize;
        let flap: Vec<T> = ticks(&[(OK, d - 1), (DEAD, 1)]).repeat(12);
        assert_eq!(first(&verdicts(debounce, &flap), RP), None, "debounce {debounce}: flapping alone");
        let run = live(debounce, &[ticks(&[(STALL, d)]), flap.clone()].concat());
        let got: Vec<_> = run.shown.iter().map(|(v, _)| *v).collect();
        let after_outage = live(debounce, &[ticks(&[(DEAD, d)]), flap].concat());
        let window_end = d + 2 * d - 2;
        assert_eq!(first(&got, RP), Some(window_end), "debounce {debounce}: {got:?}");
        assert_eq!(run.shown[window_end..], after_outage.shown[window_end..], "debounce {debounce}");
        assert!(run.shown[window_end..].iter().all(|s| *s == (RP, false)), "debounce {debounce}: {:?}", run.shown);
        assert!(run.alerts.is_empty(), "debounce {debounce}: after the stall: {:?}", run.alerts);
        assert_eq!(after_outage.alerts, [("outage:router_problem".to_string(), true)], "debounce {debounce}");
    }
}

/// Review 0333 r2 f5, f6: the stall that needs the whole settle window. `STALL x d`, then
/// `d - 1` bad ticks on time and `d` good ticks: the tick verdicts on time are bad up to the
/// `2d - 2`-th, the same as for an outage on time (task 0333 Decisions, the tight pair). A window
/// of `2d - 3` ticks shows the stall. The pair needs at least one late tick, not `d`: with
/// `k = min(d, MAX_HELD_OVERRUN_TICKS)` late ticks the paths are bad from the `max(d - k, 1)`-th
/// tick on time (an `AllOk` tick before it shows at once), and the last bad verdict on time is
/// still the `2d - 2`-th. So every profile, `Detailed` (d = 6) too.
#[test]
fn the_longest_stall_on_time_ends_inside_the_settle_window() {
    for debounce in LIGHT_TO_DETAILED {
        let d = debounce as usize;
        let got = verdicts(debounce, &ticks(&[(STALL, d.min(LIMIT)), (DEAD, d - 1), (OK, d)]));
        assert_eq!(first(&got, RP), None, "debounce {debounce}: {got:?}");
    }
}

/// Review 0333 r2 f7, task 0340: two ticks with partial loss in the window of 30 ticks cross
/// `degraded_loss_pct` (2 / 30 x the partial weight 0.5 = 3.3 % > 2 %). On time they make the
/// paths `degraded`. Late, they do not enter the loss window of the path classifier: no path is
/// `degraded`, the live verdict stays `AllOk`, without the stall mark and without an alert.
#[test]
fn late_ticks_with_partial_loss_do_not_change_the_live_verdict() {
    for debounce in LIGHT_TO_DETAILED {
        for late in [2, LIMIT] {
            let on_time = live(debounce, &ticks(&[(OK, 20), (PARTIAL, late), (OK, 40)]));
            assert!(on_time.degraded.iter().any(|d| *d), "debounce {debounce}, {late} on time: no degraded path");
            let run = live(debounce, &ticks(&[(OK, 20), (LATE_PARTIAL, late), (OK, 40)]));
            assert!(!run.degraded.iter().any(|d| *d), "debounce {debounce}, {late} late: a degraded path");
            assert!(run.shown.iter().all(|s| *s == (Verdict::AllOk, false)), "debounce {debounce}, {late} late: {:?}", run.shown);
            assert!(run.alerts.is_empty(), "debounce {debounce}, {late} late: {:?}", run.alerts);
        }
    }
    // Review 0340 r1 Gemini f7: late ticks without loss do not shrink the loss window. One
    // partial tick in 30 is 1.7 % weighed; with 6 late ticks in the window it would be 1 in 24,
    // 2.1 %. It guards the round-1 variant (late ticks pushed as uncounted); it passes on base.
    let run = live(3, &ticks(&[(OK, 29), (PARTIAL, 1), (LATE_OK, 6), (OK, 23)]));
    assert!(!run.degraded.iter().any(|d| *d), "late ticks shrank the window");
}

/// Task 0343: the rows of the state table.
mod table;

/// Task 0364: the view of the live verdict per tick (the stall caveat).
mod views;
