//! Task 0350: the late-tick (`overrun`) suspect explains the wall time of the late ticks, end
//! to end through the `Analyzer` with tick times and monotonic line times. Cases: task 0350
//! "Cases".

use super::*;

/// One tick of the late-tick rows: monotonic time (s), Wi-Fi bad, the tick's own `overrun` flag.
type LateTick = (f64, bool, bool);

/// One row of the late-tick table. Times are on the monotonic clock; `step` moves the wall clock
/// by `.1` s from the tick at `.0` s on (a clock step); `long_run` stamps the line of the tick at
/// `.0` s `.1` s late (its probes ran long); `no_mono` gives every line `mono_ns` 0. Events are
/// at wall times.
struct LateRow {
    name: &'static str,
    tick_s: f64,
    run: &'static str,
    ticks: Vec<LateTick>,
    extra: Vec<(f64, Record)>,
    step: Option<(f64, f64)>,
    long_run: Option<(f64, f64)>,
    no_mono: bool,
    /// What `overrun` explains (s), the attribution and the main suspect when the row checks them.
    want_s: f64,
    want: Option<Attribution>,
    main: Option<Suspect>,
}

fn late_row(name: &'static str, ticks: Vec<LateTick>, want_s: f64, want: Option<Attribution>) -> LateRow {
    LateRow { name, tick_s: 1.0, run: "r", ticks, extra: Vec::new(), step: None, long_run: None, no_mono: false, want_s, want, main: None }
}

/// Good ticks of both paths every `tick_s` up to 99 s, then the row's ticks (in its run;
/// Ethernet stays good and is late with Wi-Fi), then 30 good ticks.
fn late_run(row: &LateRow) -> Report {
    let mut a = Analyzer::new(Opts { tick_s: row.tick_s, ..Opts::default() });
    let wall = |x: f64| x + row.step.filter(|s| x >= s.0).map_or(0.0, |s| s.1);
    let at = |x: f64| t0() + Duration::milliseconds((x * 1000.0).round() as i64);
    let mono =
        |x: f64| u64::from(!row.no_mono) * ((1000.0 + x + row.long_run.filter(|l| near(l.0, x)).map_or(0.0, |l| l.1)) * 1e9).round() as u64;
    let pre = (0..).map(|k| (f64::from(k) * row.tick_s, false, false)).take_while(|t| t.0 < 100.0);
    let last = row.ticks.last().map_or(0.0, |t| t.0);
    let post = (1..=30).map(|k| (last + f64::from(k) * row.tick_s, false, false));
    let mine = row.ticks.iter().copied().chain(post).map(|t| (row.run, t));
    for (run, (x, bad, late)) in pre.map(|t| ("r", t)).chain(mine) {
        for (iface, role, b) in [("wlo1", IfaceRole::Wifi, bad), ("eth0", IfaceRole::Ethernet, false)] {
            let mut rec = samp(iface, role, if b { PathState::LanDown } else { PathState::Ok }, 2.0);
            if let Record::Sample(s) = &mut rec {
                (s.t, s.overrun) = (Some(at(wall(x))), late);
            }
            a.push(&Envelope { run: run.into(), mono_ns: mono(x), ..env(at(wall(x)), rec) });
        }
    }
    for (x, rec) in &row.extra {
        a.push(&env(at(*x), rec.clone()));
    }
    a.finish(&[])
}

/// `n` bad ticks every `tick_s` from `from` s, none late.
fn bad_ticks(from: f64, n: u32, tick_s: f64) -> impl Iterator<Item = LateTick> {
    (0..n).map(move |k| (from + f64::from(k) * tick_s, true, false))
}

/// One late tick at `x` s, then `n` bad ticks every `tick_s`.
fn late_then_bad(x: f64, n: u32, tick_s: f64) -> Vec<LateTick> {
    std::iter::once((x, true, true)).chain(bad_ticks(x + tick_s, n, tick_s)).collect()
}

fn clock_jump(at: f64, wall_delta_s: f64) -> (f64, Record) {
    (at, Record::Event(EventKind::ClockJump { wall_delta_s, mono_delta_s: 1.0 }))
}

/// The rows of the table (task 0350 "Cases", review 0350 rounds 1 and 2).
fn late_rows() -> Vec<LateRow> {
    let freeze = vec![(101.8, true, true), (102.8, true, false)];
    let long_then_after: Vec<LateTick> = [(100.0, true, true), (102.8, true, false)].into_iter().chain(bad_ticks(103.8, 8, 1.0)).collect();
    let probe_run_19: Vec<LateTick> = vec![(100.0, true, true), (101.9, true, false), (102.9, true, false)];
    let three_late: Vec<LateTick> =
        [(100.0, true, true), (101.0, true, true), (102.0, true, true)].into_iter().chain(bad_ticks(103.0, 3, 1.0)).collect();
    vec![
        late_row("2.8 s freeze, 2-tick outage (master: host_and_network)", freeze.clone(), 2.0, Some(Attribution::ObserverConfirmed)),
        late_row(
            "8 s freeze, then 1 late and 9 on-time bad ticks: 3.5 s (f2)",
            late_then_bad(107.0, 9, 1.0),
            3.5,
            Some(Attribution::HostAndNetwork),
        ),
        late_row("control: a 1.6 s late tick in a 20 s outage", late_then_bad(100.6, 19, 1.0), 1.6, Some(Attribution::NetworkDespiteHost)),
        late_row("late tick after a 120 s gap: the 3.5-tick cap", late_then_bad(219.0, 29, 1.0), 3.5, None),
        LateRow {
            run: "r2",
            ..late_row("first tick of a new run: no gap, one tick", freeze.clone(), 1.0, Some(Attribution::HostAndNetwork))
        },
        LateRow { tick_s: 5.0, ..late_row("5 s tick, 7 s late tick", late_then_bad(102.0, 3, 5.0), 7.0, None) },
        LateRow { tick_s: 5.0, ..late_row("5 s tick, 15 s late tick: under the 3.5-tick cap", late_then_bad(110.0, 3, 5.0), 15.0, None) },
        LateRow {
            long_run: Some((100.0, 2.25)),
            ..late_row("long tick (line at the end of its run), then the after-long tick: the wall span, 3.8 s", long_then_after, 3.8, None)
        },
        LateRow {
            long_run: Some((100.0, 1.88)),
            ..late_row(
                "1.9 s probe run, after-long and on-time bad ticks: no floor (r2 f1)",
                probe_run_19,
                2.9,
                Some(Attribution::HostAndNetwork),
            )
        },
        LateRow {
            long_run: Some((100.0, 1.88)),
            ..late_row(
                "good long tick, then a 1-tick failure: the floor stays (r2 f1)",
                vec![(100.0, false, true), (101.9, true, false)],
                1.0,
                Some(Attribution::ObserverConfirmed),
            )
        },
        LateRow { tick_s: 5.0, ..late_row("5 s tick, 25 s gap: the 17.5 s cap (r2 f2)", late_then_bad(120.0, 3, 5.0), 17.5, None) },
        LateRow { no_mono: true, ..late_row("no monotonic time: one tick (r2 f3)", freeze, 1.0, Some(Attribution::HostAndNetwork)) },
        LateRow {
            extra: vec![(130.0, Record::Event(EventKind::SuspendGap { secs: 25.0 }))],
            main: Some(Suspect::Suspend),
            ..late_row("gap with a suspend: capped; the suspend owns the outage", late_then_bad(130.0, 29, 1.0), 3.5, None)
        },
        LateRow {
            step: Some((100.0, 30.0)),
            extra: vec![clock_jump(130.0, 31.0)],
            main: Some(Suspect::ClockJump),
            ..late_row(
                "+30 s clock step, 12 s outage: no stall time (f1)",
                late_then_bad(100.0, 11, 1.0),
                1.0,
                Some(Attribution::HostAndNetwork),
            )
        },
        LateRow {
            step: Some((100.0, 30.0)),
            extra: vec![clock_jump(130.0, 31.0)],
            main: Some(Suspect::ClockJump),
            ..late_row("+30 s clock step, 6 s outage, 3 late ticks: the clock step is the main suspect (f1)", three_late, 3.0, None)
        },
        LateRow {
            step: Some((101.8, -30.0)),
            extra: vec![clock_jump(71.8, -28.2)],
            ..late_row("2.8 s freeze and a -30 s clock step: the freeze still counts (f1)", late_then_bad(101.8, 9, 1.0), 2.8, None)
        },
    ]
}

/// Task 0350: the `overrun` suspect explains the wall time of the late ticks, each from the
/// monotonic gap before its line, at least one tick, at most 3.5 ticks
/// (`limits::OVERRUN_TICK_MAX_TICKS`). Before, each late tick explained one tick: a 2.8 s host
/// freeze in a 2-tick outage was `host_and_network`, half of a host fault blamed on the network.
/// A step of the wall clock makes no stall time (review 0350 f1).
#[test]
fn a_late_tick_explains_its_wall_time_up_to_the_cap() {
    for row in late_rows() {
        let name = row.name;
        let r = late_run(&row);
        let f = &ep(&r, "wlo1").finding;
        let got = f.evidence.iter().find(|e| e.suspect == Some(Suspect::Overrun)).map(|e| e.explains_s);
        assert!(got.is_some_and(|g| near(g, row.want_s)), "{name}: overrun explains {got:?}, want {}; {f:#?}", row.want_s);
        if let Some(want) = row.want {
            assert_eq!(f.attribution, want, "{name}: {f:#?}");
        }
        if let Some(main) = row.main {
            assert_eq!(f.main_suspect, Some(main), "{name}: {f:#?}");
        }
    }
}
