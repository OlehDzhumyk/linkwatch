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
    /// After each tick: the index of the tick where the outage time of the alert starts
    /// ([`OverrunHold::outage_since`]; negative: in the ten good ticks before).
    outage_since: Vec<i64>,
}

/// The live verdict after each tick, as `tick_loop` makes it: the real classifiers of two paths,
/// `verdict_of_tick`, the class of the tick (`Paths::record`), the hold and the outage alert
/// (`min_outage_s` 10).
fn live(debounce_ticks: u32, ticks: &[T]) -> Run {
    live_with(debounce_ticks, ticks, 10)
}

/// [`live`] with the alert after `min_outage_s`.
fn live_with(debounce_ticks: u32, ticks: &[T], min_outage_s: u64) -> Run {
    live_on([("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)], debounce_ticks, ticks, min_outage_s)
}

/// [`live_with`] on other paths. A wired path takes the `eth` fields of a tick.
fn live_on(paths: [(&str, IfaceRole); 2], debounce_ticks: u32, ticks: &[T], min_outage_s: u64) -> Run {
    let t0 = Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap();
    let cfg = Classify { debounce_ticks, ..Classify::default() };
    let mut cs: Vec<_> = paths.iter().map(|_| PathClassifier::new(cfg.clone(), t0)).collect();
    let (mut hop, mut hold, mut alert) = (IspHop::new(None), OverrunHold::new(debounce_ticks), OutageAlert::default());
    let mut shown = LiveVerdict { verdict: Verdict::Unknown, one_path: false };
    let (mut since, mut had_link) = (t0, HashMap::new());
    let mut run = Run { shown: vec![], alerts: vec![], degraded: vec![], alerts_at: vec![], outage_since: vec![] };
    for (i, t) in (0i64..).zip(std::iter::repeat_n(OK, 10).chain(ticks.iter().copied())) {
        let at = t0 + CD::seconds(i);
        let (mut states, mut class) = (vec![], ClassOf::default());
        for ((name, role), c) in paths.iter().zip(cs.iter_mut()) {
            let up = if *role == IfaceRole::Wifi { t.wifi } else { t.eth };
            let s = sample(name, *role, up, t);
            let (inst, _) = classify_sample(c, &mut hop, &s, at);
            if note_link(&mut had_link, name, *role, s.link.carrier, at) {
                super::paths::take_part(&mut states, &mut class, c, *role, inst);
            }
        }
        let v = hold.verdict(shown, verdict_of_tick(&states, hop.known()), t.late, class.class(), at);
        if v.verdict != shown.verdict {
            since = at;
        }
        shown = v;
        let msg = alert.decide(shown, hold.outage_since(since), hold.alert_gate(), at, min_outage_s);
        if let Some(m) = &msg
            && i >= 10
        {
            run.alerts_at.push((i as usize - 10, m.key.clone(), m.urgent));
        }
        run.alerts.extend(msg.map(|m| (m.key, m.urgent)));
        if i >= 10 {
            run.outage_since.push((hold.outage_since(since) - t0).num_seconds() - 10);
            run.shown.push((shown.verdict, hold.host_stalled()));
            run.degraded.push(states.iter().any(|p| p.state == PathState::Degraded));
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
/// same verdicts and alerts (urgent) as the same flapping after an outage on time; the same
/// flapping alone stays `AllOk` (task 0333 Decisions: no flap rule). From debounce 2: with
/// debounce 1 the input is `DEAD` on every tick, not flapping.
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
        assert_eq!(run.alerts, after_outage.alerts, "debounce {debounce}");
        assert_eq!(run.alerts, [("outage:router_problem".to_string(), true)], "debounce {debounce}");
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

/// Task 0343: the rows of the state table (`tasks/0343-overrun-hold-on-a-shown-outage.md`).
/// Debounce 3 (settle 4, cap 9), `min_outage_s` 10 unless a row says otherwise.
mod table {
    use super::*;

    const OK_V: Verdict = Verdict::AllOk;
    const UP: Verdict = Verdict::UpstreamProblem;
    const HS: &str = "outage:router_problem:host_stalled";
    const U: &str = "outage:router_problem";
    const REC: &str = "outage:recovery";

    /// `parts` in order, each part `n` times over.
    fn seq(parts: &[(&[T], usize)]) -> Vec<T> {
        parts.iter().flat_map(|(p, n)| p.repeat(*n)).collect()
    }

    /// Checks the shown verdict and stall mark of every tick: `spans` are `(from, verdict, mark)`,
    /// each up to the next span or the end.
    fn shown(id: &str, run: &Run, spans: &[(usize, Verdict, bool)]) {
        let want: Vec<(Verdict, bool)> = (0..run.shown.len())
            .map(|i| spans.iter().rev().find(|(from, ..)| *from <= i).map_or((OK_V, false), |(_, v, m)| (*v, *m)))
            .collect();
        for (i, (got, want)) in run.shown.iter().zip(&want).enumerate() {
            assert_eq!(got, want, "{id}: tick {i}: {:?}", run.shown);
        }
    }

    fn alerts(id: &str, run: &Run, want: &[(usize, &str, bool)]) {
        let got: Vec<(usize, &str, bool)> = run.alerts_at.iter().map(|(i, k, u)| (*i, k.as_str(), *u)).collect();
        assert_eq!(got, want, "{id}");
    }

    #[test]
    fn r1_a_stall_after_an_outage_on_time_reaches_the_cap_with_the_mark() {
        let run = live(3, &seq(&[(&[DEAD], 3), (&[STALL, OK, OK], 10)]));
        shown("R1", &run, &[(0, OK_V, false), (2, RP, false), (15, RP, true)]);
        alerts("R1", &run, &[(15, HS, false)]);
    }

    #[test]
    fn r2_good_ticks_and_late_ticks_in_turn_after_an_outage_send_no_urgent_alert() {
        let run = live(3, &seq(&[(&[OK], 10), (&[DEAD], 3), (&[OK, STALL], 15)]));
        shown("R2", &run, &[(0, OK_V, false), (12, RP, false), (23, RP, true)]);
        alerts("R2", &run, &[(23, HS, false)]);
    }

    #[test]
    fn r3_a_periodic_outage_after_a_late_good_tick_shows_on_time() {
        for n in [10, 8] {
            let run = live(3, &seq(&[(&[LATE_OK], 1), (&[DEAD, DEAD, DEAD, DEAD, STALL], n)]));
            shown("R3", &run, &[(0, OK_V, false), (3, RP, false)]);
            alerts("R3", &run, &[(13, U, true)]);
        }
    }

    #[test]
    fn r4_late_good_ticks_do_not_fill_the_cap_for_a_later_outage() {
        let run = live(3, &seq(&[(&[LATE_OK, OK, OK, OK], 12), (&[DEAD, DEAD, DEAD, DEAD, STALL], 8)]));
        shown("R4", &run, &[(0, OK_V, false), (50, RP, false)]);
        alerts("R4", &run, &[(60, U, true)]);
    }

    #[test]
    fn r5_a_long_tick_and_the_tick_after_it_do_not_hide_an_outage() {
        let run = live(3, &seq(&[(&[LONG, AFTER, DEAD, DEAD, DEAD, DEAD], 12)]));
        shown("R5", &run, &[(0, OK_V, false), (4, RP, false)]);
        alerts("R5", &run, &[(14, U, true)]);
    }

    #[test]
    fn r6_a_layer_change_inside_a_periodic_outage_keeps_the_urgent_alert() {
        let run = live(3, &seq(&[(&[DEAD], 6), (&[STALL, UP_DEAD, UP_DEAD, UP_DEAD, UP_DEAD], 6)]));
        shown("R6", &run, &[(0, OK_V, false), (2, RP, false), (9, UP, false)]);
        alerts("R6", &run, &[(19, "outage:upstream_problem", true)]);
    }

    /// Since review 0343 r1 neon f3 the scan tick does not end the run of late ticks (D3): the
    /// 6th late tick (tick 6) is past the hold and gets the mark. Approved table: mark from 9,
    /// hs @19.
    #[test]
    fn r7_failures_of_our_own_scan_between_late_ticks_are_no_evidence() {
        let run = live(3, &seq(&[(&[STALL, STALL, STALL, SCAN], 10)]));
        shown("R7", &run, &[(0, OK_V, false), (6, RP, true)]);
        alerts("R7", &run, &[(16, HS, false)]);
    }

    #[test]
    fn r8_one_bad_tick_on_time_in_an_open_window_sends_no_alert() {
        let input = [DEAD, DEAD, DEAD, STALL, OK, OK, STALL, OK, OK, STALL, OK, DEAD];
        let run = live(3, &[&input[..], &[OK; 10]].concat());
        shown("R8", &run, &[(0, OK_V, false), (2, RP, false), (14, OK_V, false)]);
        alerts("R8", &run, &[]);
    }

    #[test]
    fn r9_one_bad_tick_on_time_in_a_marked_stall_sends_no_urgent_alert() {
        let run = live(3, &seq(&[(&[STALL, STALL, STALL, OK, OK], 6), (&[STALL], 3), (&[DEAD], 1), (&[OK], 10)]));
        shown("R9", &run, &[(0, OK_V, false), (9, RP, true), (36, OK_V, true), (37, OK_V, false)]);
        alerts("R9", &run, &[(19, HS, false), (36, REC, false)]);
    }

    #[test]
    fn r10_two_sparse_late_ticks_keep_an_outage_on_time_and_its_start() {
        let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL], 1), (&[DEAD], 4), (&[STALL], 1), (&[DEAD], 20)]));
        shown("R10", &run, &[(0, OK_V, false), (2, RP, false)]);
        alerts("R10", &run, &[(12, U, true)]);
        assert!(run.outage_since[2..].iter().all(|s| *s == 2), "R10: {:?}", run.outage_since);
    }

    #[test]
    fn r11_a_periodic_late_tick_does_not_mark_an_outage_on_time() {
        let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL, DEAD, DEAD, DEAD, DEAD], 10)]));
        shown("R11", &run, &[(0, OK_V, false), (2, RP, false)]);
        alerts("R11", &run, &[(12, U, true)]);
    }

    #[test]
    fn r12_the_mark_of_a_long_stall_clears_inside_a_periodic_outage() {
        let run = live(3, &seq(&[(&[STALL], 6), (&[DEAD, DEAD, DEAD, DEAD, STALL], 10)]));
        shown("R12", &run, &[(0, OK_V, false), (5, RP, true), (11, RP, false)]);
        alerts("R12", &run, &[(21, U, true)]);
        assert_eq!(run.outage_since[11], 11, "R12: {:?}", run.outage_since);
    }

    #[test]
    fn r13_a_long_stall_inside_a_confirmed_outage_gets_the_mark() {
        let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL], 8), (&[DEAD], 20)]));
        shown("R13", &run, &[(0, OK_V, false), (2, RP, false), (10, RP, true), (17, RP, false)]);
        alerts("R13", &run, &[(12, HS, false), (27, U, true)]);
    }

    #[test]
    fn r14_no_urgent_alert_from_late_ticks_or_from_good_ticks_after_them() {
        let run = live_with(3, &seq(&[(&[DEAD], 3), (&[STALL], 5), (&[OK], 6)]), 5);
        shown("R14", &run, &[(0, OK_V, false), (2, RP, false), (10, OK_V, false)]);
        alerts("R14", &run, &[]);
    }

    const WIFI: &str = "outage:wifi_problem";

    /// Review 0343 r1 Opus f1: a stall makes the debounced `eth0` bad. The confirmed Wi-Fi outage
    /// must not show the router layer of the stall on the first ticks on time after it (fewer than
    /// `d` evidence ticks); the urgent Wi-Fi alert comes at the master tick.
    #[test]
    fn r19_a_confirmed_outage_does_not_show_a_layer_that_a_stall_made() {
        let wifi = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
        let run = live(
            3,
            &seq(&[(&[WIFI_DEAD], 5), (&[STALL, STALL, STALL, WIFI_DEAD, WIFI_DEAD, WIFI_DEAD, WIFI_DEAD, WIFI_DEAD, WIFI_DEAD], 10)]),
        );
        shown("R19", &run, &[(0, OK_V, false), (2, wifi, false)]);
        alerts("R19", &run, &[(12, WIFI, true)]);
    }

    /// Review 0343 r1 neon f2: the same with fewer ticks on time between the stalls: the
    /// debounced `eth0` never recovers on time, and the router layer never shows without the
    /// mark. The ticks on time never give `d` evidence ticks in a row, so at the cap of R23
    /// (tick 12) the held Wi-Fi layer shows with the mark and stays (owner 2026-12-07): no
    /// router layer, no verdict change, one alert that names the host.
    #[test]
    fn r20_a_periodic_stall_in_a_wifi_outage_never_shows_the_router_layer() {
        let wifi = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
        let run = live(3, &seq(&[(&[WIFI_DEAD], 3), (&[STALL], 3), (&[WIFI_DEAD, WIFI_DEAD, STALL], 10)]));
        shown("R20", &run, &[(0, OK_V, false), (2, wifi, false), (12, wifi, true)]);
        alerts("R20", &run, &[(12, "outage:wifi_problem:host_stalled", false)]);
    }

    /// Review 0343 r1 neon f1: a wired path with carrier and no address takes part, but it is not
    /// comparable (`PathState::is_comparable`): it is no evidence. R14 on `wlo1`.
    #[test]
    fn r21_a_wired_path_without_an_address_is_no_evidence() {
        let input: Vec<T> = seq(&[(&[DEAD], 3), (&[STALL], 5), (&[OK], 6)]).into_iter().map(T::eth_no_ip).collect();
        let run = live_with(3, &[vec![OK.eth_no_ip(); 10], input].concat(), 5);
        assert!(run.alerts_at.iter().all(|(.., urgent)| !urgent), "R21: {:?}", run.alerts_at);
    }

    /// Review 0343 r1 neon f3: our own scan between two stalls is no tick on time (D3): the late
    /// ticks around it count as one run, and the run past the hold gets the mark. No urgent alert.
    #[test]
    fn r22_our_own_scan_does_not_break_a_run_of_late_ticks() {
        let run = live(3, &seq(&[(&[DEAD], 3), (&[STALL], 5), (&[SCAN], 1), (&[STALL], 5), (&[DEAD], 1)]));
        shown("R22", &run, &[(0, OK_V, false), (2, RP, false), (9, RP, true)]);
        alerts("R22", &run, &[(12, HS, false)]);
    }

    /// R23 (coordinator 2026-12-07, review 0343 r1 neon f3 second part): one tick on time between
    /// stalls of 5 late ticks. Late ticks hold a confirmed outage only up to the cap after its last
    /// run of `d` evidence ticks; then the mark comes, as on master.
    #[test]
    fn r23_a_confirmed_outage_held_by_stalls_reaches_the_cap_with_the_mark() {
        let run = live(3, &seq(&[(&[DEAD], 3), (&[STALL, STALL, STALL, STALL, STALL, DEAD], 10)]));
        shown("R23", &run, &[(0, OK_V, false), (2, RP, false), (12, RP, true)]);
        alerts("R23", &run, &[(12, HS, false)]);
    }

    /// R24 (rule 9, coordinator 2026-12-07, review 0343 r1 neon f4): a tick of our own speed test
    /// ends a run of evidence ticks, as it ends the candidate of `PathClassifier::feed`. Two bad
    /// ticks on time, our tick, one bad tick: no `d` evidence ticks in a row, the stall is held.
    #[test]
    fn r24_our_own_tick_ends_a_run_of_evidence_ticks() {
        let run = live(3, &seq(&[(&[STALL], 3), (&[DEAD], 2), (&[SPEEDTEST_DEAD], 1), (&[DEAD], 1), (&[OK], 4)]));
        shown("R24", &run, &[(0, OK_V, false)]);
        alerts("R24", &run, &[]);
    }

    /// R25 (coordinator 2026-12-07, review 0343 r1 neon f1 edge): two wired paths both without an
    /// address. No path is comparable, and the verdict names the router (`verdict_of`, every path
    /// lacks link): the failure on time is evidence, as on master (urgent alert @12).
    #[test]
    fn r25_every_wired_path_without_an_address_is_evidence() {
        let wired = [("eth0", IfaceRole::Ethernet), ("eth1", IfaceRole::Ethernet)];
        let run = live_on(wired, 3, &[OK.eth_no_ip(); 20], 10);
        shown("R25", &run, &[(0, OK_V, false), (2, RP, false)]);
        alerts("R25", &run, &[(12, U, true)]);
    }

    /// R26 (review 0343 r2 Opus f1 = neon f1): our own ticks hold a confirmed outage with no
    /// cap while no late tick came (D4, master): no mark, the urgent alert at the master tick.
    #[test]
    fn r26_own_ticks_without_a_late_tick_do_not_reach_the_weak_cap() {
        let wifi = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
        let run = live(3, &seq(&[(&[WIFI_DEAD], 3), (&[SCAN], 6), (&[WIFI_DEAD], 10)]));
        shown("R26 scan", &run, &[(0, OK_V, false), (2, wifi, false)]);
        alerts("R26 scan", &run, &[(12, WIFI, true)]);
        let run = live(3, &seq(&[(&[DEAD], 3), (&[SPEEDTEST_DEAD], 9), (&[DEAD], 6)]));
        shown("R26 speed test", &run, &[(0, OK_V, false), (2, RP, false)]);
        alerts("R26 speed test", &run, &[(12, U, true)]);
    }

    /// R20b (review 0343 r2 neon f3, owner 2026-12-07): a blip of evidence after the weak cap. The
    /// held Wi-Fi layer stays with the mark until `d` evidence ticks in a row confirm a layer; the
    /// router layer of the stall never shows.
    #[test]
    fn r20b_the_marked_wifi_layer_stays_until_evidence_confirms_a_layer() {
        let run = live(3, &seq(&[(&[WIFI_DEAD], 3), (&[STALL], 3), (&[WIFI_DEAD, WIFI_DEAD, STALL], 2), (&[WIFI_DEAD], 20)]));
        let wifi = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
        // The marked layer at the weak cap (12); `d` evidence ticks confirm it at 14; the mark
        // clears after 5 ticks on time (17); the urgent alert 10 s later.
        shown("R20b", &run, &[(0, OK_V, false), (2, wifi, false), (12, wifi, true), (17, wifi, false)]);
        alerts("R20b", &run, &[(12, "outage:wifi_problem:host_stalled", false), (27, WIFI, true)]);
    }

    /// R27 (review 0343 r2 neon f2): `eth0` recovers while our speed test makes `wlo1` fail. The
    /// recovery of a confirmed outage on our own tick shows at once, as in the window.
    #[test]
    fn r27_a_recovery_on_our_own_tick_shows_at_once() {
        let run = live(3, &seq(&[(&[ETH_DEAD], 3), (&[SPEEDTEST_WIFI_DEAD], 10)]));
        let wired = classify::verdict(&[(IfaceRole::Wifi, PathState::Ok), (IfaceRole::Ethernet, PathState::LanDown)], false);
        shown("R27", &run, &[(0, OK_V, false), (2, wired, false), (5, OK_V, false)]);
        alerts("R27", &run, &[]);
    }

    /// R28 (review 0343 r2 neon f4): every path lacks link, but `wlo1` lost it under our scan. An
    /// own path never makes the tick evidence: no urgent alert after the stall.
    #[test]
    fn r28_every_path_without_link_under_our_scan_is_no_evidence() {
        let run = live(3, &seq(&[(&[STALL.eth_no_ip()], 3), (&[SCAN_LINK_DOWN], 20)]));
        shown("R28", &run, &[(0, OK_V, false), (9, Verdict::SinglePath, true)]);
        alerts("R28", &run, &[(19, "outage:single_path:host_stalled", false)]);
    }

    /// R29 (review 0343 r3 neon f1): the host stays late after the weak cap pinned the Wi-Fi layer,
    /// and every path recovers. `AllOk` ends the pin (rule 28): the late recovery takes the path of
    /// a late tick without a pin, and the recovery message goes.
    #[test]
    fn r29_a_late_recovery_ends_the_pin() {
        let run =
            live(3, &seq(&[(&[WIFI_DEAD], 3), (&[STALL], 3), (&[WIFI_DEAD, WIFI_DEAD, STALL], 2), (&[WIFI_DEAD], 1), (&[LATE_OK], 100)]));
        let wifi = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
        // The late ticks start at 13; the sixth one in a row (18) passes `MAX_HELD_OVERRUN_TICKS`
        // and shows the verdict of the tick. The mark stays: no tick on time clears it.
        shown("R29", &run, &[(0, OK_V, false), (2, wifi, false), (12, wifi, true), (18, OK_V, true)]);
        alerts("R29", &run, &[(12, "outage:wifi_problem:host_stalled", false), (18, REC, false)]);
    }

    #[test]
    fn r16_the_tight_pair_after_a_stall_does_not_show() {
        let run = live(3, &seq(&[(&[STALL], 3), (&[DEAD], 2), (&[OK], 6)]));
        shown("R16", &run, &[(0, OK_V, false)]);
        alerts("R16", &run, &[]);
    }
}
