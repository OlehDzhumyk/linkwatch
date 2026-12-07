//! Task 0350: the late-tick (`overrun`) suspect explains the wall time of the late ticks, end
//! to end through the `Analyzer` with tick times. Cases: task 0350 "Cases".

use super::*;

/// One tick of the late-tick rows: time (s), Wi-Fi bad, the tick's own `overrun` flag.
type LateTick = (f64, bool, bool);

/// Good ticks of both paths every `tick_s` up to 99 s, then `ticks` (in run `run`; Ethernet
/// stays good and is late with Wi-Fi), then 30 good ticks. All samples carry tick times.
fn late_run(tick_s: f64, run: &str, ticks: &[LateTick], extra: Vec<(f64, Record)>) -> Report {
    let mut a = Analyzer::new(Opts { tick_s, ..Opts::default() });
    let at = |x: f64| t0() + Duration::milliseconds((x * 1000.0).round() as i64);
    let pre = (0..).map(|k| (f64::from(k) * tick_s, false, false)).take_while(|t| t.0 < 100.0);
    let last = ticks.last().map_or(0.0, |t| t.0);
    let post = (1..=30).map(|k| (last + f64::from(k) * tick_s, false, false));
    let all: Vec<(&str, LateTick)> = pre.map(|t| ("r", t)).chain(ticks.iter().map(|t| (run, *t))).chain(post.map(|t| (run, t))).collect();
    for (run, (x, bad, late)) in all {
        for (iface, role, b) in [("wlo1", IfaceRole::Wifi, bad), ("eth0", IfaceRole::Ethernet, false)] {
            let mut rec = samp(iface, role, if b { PathState::LanDown } else { PathState::Ok }, 2.0);
            if let Record::Sample(s) = &mut rec {
                (s.t, s.overrun) = (Some(at(x)), late);
            }
            a.push(&Envelope { run: run.into(), ..env(at(x), rec) });
        }
    }
    for (x, rec) in extra {
        a.push(&env(at(x), rec));
    }
    a.finish(&[])
}

/// `n` bad ticks every `tick_s` from `from` s, none late.
fn bad_ticks(from: f64, n: u32, tick_s: f64) -> impl Iterator<Item = LateTick> {
    (0..n).map(move |k| (from + f64::from(k) * tick_s, true, false))
}

/// One row of the late-tick table: name, tick (s), run of the custom ticks, the custom ticks,
/// events, what `overrun` explains (s), and the attribution when the row checks it.
struct LateRow {
    name: &'static str,
    tick_s: f64,
    run: &'static str,
    ticks: Vec<LateTick>,
    extra: Vec<(f64, Record)>,
    want_s: f64,
    want: Option<Attribution>,
}

fn late_row(name: &'static str, ticks: Vec<LateTick>, want_s: f64, want: Option<Attribution>) -> LateRow {
    LateRow { name, tick_s: 1.0, run: "r", ticks, extra: Vec::new(), want_s, want }
}

/// One late tick at `x` s, then `n` bad ticks every `tick_s`.
fn late_then_bad(x: f64, n: u32, tick_s: f64) -> Vec<LateTick> {
    std::iter::once((x, true, true)).chain(bad_ticks(x + tick_s, n, tick_s)).collect()
}

/// Task 0350: the `overrun` suspect explains the wall time of the late ticks, each from the gap
/// before it, at least one tick, at most 10 s or 3.5 ticks (`limits::OVERRUN_TICK_MAX_*`).
/// Before, each late tick explained one tick: a 2.8 s host freeze in a 2-tick outage was
/// `host_and_network`, half of a host fault blamed on the network. Cases: task 0350 "Cases".
#[test]
fn a_late_tick_explains_its_wall_time_up_to_the_cap() {
    let freeze = vec![(101.8, true, true), (102.8, true, false)];
    let long_then_after: Vec<LateTick> = [(100.0, true, true), (102.8, true, false)].into_iter().chain(bad_ticks(103.8, 8, 1.0)).collect();
    let rows = [
        late_row("2.8 s freeze, 2-tick outage (master: host_and_network)", freeze.clone(), 2.0, Some(Attribution::ObserverConfirmed)),
        late_row("control: a 1.6 s late tick in a 20 s outage", late_then_bad(100.6, 19, 1.0), 1.6, Some(Attribution::NetworkDespiteHost)),
        late_row("late tick after a 120 s gap: the cap", late_then_bad(219.0, 29, 1.0), 10.0, None),
        LateRow { run: "r2", ..late_row("first tick of a new run: no gap, one tick", freeze, 1.0, Some(Attribution::HostAndNetwork)) },
        LateRow { tick_s: 5.0, ..late_row("5 s tick, 7 s late tick", late_then_bad(102.0, 3, 5.0), 7.0, None) },
        late_row("long tick, then the after-long tick: its 2.8 s once", long_then_after, 3.8, Some(Attribution::HostAndNetwork)),
        LateRow {
            extra: vec![(130.0, Record::Event(EventKind::SuspendGap { secs: 25.0 }))],
            ..late_row("gap with a suspend: capped; the suspend owns the outage", late_then_bad(130.0, 29, 1.0), 10.0, None)
        },
    ];
    for row in rows {
        let name = row.name;
        let r = late_run(row.tick_s, row.run, &row.ticks, row.extra);
        let f = &ep(&r, "wlo1").finding;
        let got = f.evidence.iter().find(|e| e.suspect == Some(Suspect::Overrun)).map(|e| e.explains_s);
        assert!(got.is_some_and(|g| near(g, row.want_s)), "{name}: overrun explains {got:?}, want {}; {f:#?}", row.want_s);
        if let Some(want) = row.want {
            assert_eq!(f.attribution, want, "{name}: {f:#?}");
        }
        if name.contains("suspend") {
            assert_eq!(f.main_suspect, Some(Suspect::Suspend), "{name}: {f:#?}");
        }
    }
}
