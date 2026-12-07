//! Task 0333: the live verdict after a held run of late ticks, with the real path classifiers.
//! The debounced path states take the bad states of late ticks; the hold must not show them on
//! the on-time ticks that follow, and must not hide a real outage longer than the debounce.

use super::*;

use crate::config::Classify;
use chrono::{Duration as CD, TimeZone, Utc};

/// One tick of a path: the gateway and the internet answer (`up`), or neither does.
fn sample(iface: &str, role: IfaceRole, up: bool) -> Sample {
    let probe = if up { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
    Sample {
        iface: iface.into(),
        role,
        link: LinkState {
            present: true,
            up: true,
            carrier: true,
            ipv4: Some(Ipv4Addr::new(192, 0, 2, 5)),
            prefix_len: Some(24),
            gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
            rx_bytes: 0,
            tx_bytes: 0,
        },
        gw: Some(probe),
        isp: None,
        net: MultiResult { ok: if up { 3 } else { 0 }, of: 3, rtt_ms: up.then_some(15.0) },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state: PathState::Unknown,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        t: None,
        freq_mhz: None,
        pkt_delta: None,
    }
}

/// A tick of both paths: `up` or dead (the host stalled, or the router failed), `late` or on time.
#[derive(Clone, Copy)]
struct T {
    up: bool,
    late: bool,
}

const OK: T = T { up: true, late: false };
const DEAD: T = T { up: false, late: false };
const STALL: T = T { up: false, late: true };

/// The live verdict after each tick, as `tick_loop` makes it: the real classifiers of two paths,
/// `verdict_of_tick` and the hold. Ten good ticks first.
fn live(debounce_ticks: u32, ticks: &[T]) -> Vec<Verdict> {
    let t0 = Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap();
    let cfg = Classify { debounce_ticks, ..Classify::default() };
    let paths = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];
    let mut cs: Vec<_> = paths.iter().map(|_| PathClassifier::new(cfg.clone(), t0)).collect();
    let (mut hop, mut hold) = (IspHop::new(None), OverrunHold::new(debounce_ticks));
    let mut shown = LiveVerdict { verdict: Verdict::Unknown, one_path: false };
    let mut out = vec![];
    for (i, t) in (0i64..).zip(std::iter::repeat_n(OK, 10).chain(ticks.iter().copied())) {
        let at = t0 + CD::seconds(i);
        let mut states = vec![];
        for ((name, role), c) in paths.iter().zip(cs.iter_mut()) {
            classify_sample(c, &mut hop, &sample(name, *role, t.up), at);
            states.push(classify::VerdictPath::new(*role, c.state()));
        }
        shown = hold.verdict(shown, verdict_of_tick(&states, hop.known()), t.late, at);
        out.push(shown.verdict);
    }
    out.split_off(10)
}

/// The index of the first tick that shows `v`.
fn first(got: &[Verdict], v: Verdict) -> Option<usize> {
    got.iter().position(|g| *g == v)
}

#[test]
fn a_held_stall_does_not_show_on_the_on_time_ticks_after_it() {
    let limit = classify::limits::MAX_HELD_OVERRUN_TICKS as usize;
    let rp = Verdict::RouterProblem;
    for debounce in [2, 3, 5] {
        for late in debounce as usize..=limit {
            // A stall of `late` held ticks, then the network is fine on time: no live change.
            let ticks: Vec<T> = std::iter::repeat_n(STALL, late).chain(std::iter::repeat_n(OK, 10)).collect();
            let got = live(debounce, &ticks);
            assert_eq!(first(&got, rp), None, "debounce {debounce}, {late} late ticks: {got:?}");
            // Control: the router fails on time after the stall. It shows on the `debounce`-th
            // tick on time, as an outage without a stall does.
            let ticks: Vec<T> = std::iter::repeat_n(STALL, late).chain(std::iter::repeat_n(DEAD, 10)).collect();
            let got = live(debounce, &ticks);
            let alone = live(debounce, &[DEAD; 10]);
            assert_eq!(first(&alone, rp), Some(debounce as usize - 1), "an outage without a stall: {alone:?}");
            assert_eq!(first(&got, rp), Some(late + debounce as usize - 1), "debounce {debounce}, {late} late ticks: {got:?}");
        }
    }
}

/// Late and on-time ticks in turn, the router dead: the on-time ticks count on over the late ticks,
/// so the outage shows on the `debounce`-th tick on time and stays (no flicker).
#[test]
fn an_outage_shows_when_late_and_on_time_ticks_come_in_turn() {
    let ticks: Vec<T> = [STALL, DEAD].into_iter().cycle().take(20).collect();
    let got = live(3, &ticks);
    let from = first(&got, Verdict::RouterProblem).expect("the outage shows");
    assert_eq!(from, 5, "the third tick on time: {got:?}");
    assert!(got[from..].iter().all(|v| *v == Verdict::RouterProblem), "{got:?}");
    // One late tick, then the router fails on time: the late tick does not count in the
    // debounce of the live verdict, so the outage shows on the third tick on time.
    let got = live(3, &[STALL, DEAD, DEAD, DEAD, DEAD]);
    assert_eq!(first(&got, Verdict::RouterProblem), Some(3), "{got:?}");
}
