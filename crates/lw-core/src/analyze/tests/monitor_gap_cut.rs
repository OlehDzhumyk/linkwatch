//! ADR 0011 end to end: an outage across a monitor restart gives two episodes per path; the one
//! after the gap is cut at its start, also when the coverage of the path joins across the gap.
use super::*;

/// One run of the monitor: its `start` (time, `gap_s`), its first and last tick (s).
struct Run {
    name: &'static str,
    start: Option<(i64, f64)>,
    ticks: (i64, i64),
}

/// For each eth0 episode, whether its finding is cut at its start by a monitor gap.
fn cut_marks(tick_s: i64, runs: &[Run], bad: (i64, i64)) -> Vec<(i64, bool)> {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let merge_gap_s = lw_model::classify_cfg::merge_gap_s(tick_s as u64 * 1000);
    let opts = Opts { tick_s: tick_s as f64, merge_gap_s, micro_max_s: 2.0 * tick_s as f64 + 0.5, ..Opts::default() };
    let mut a = Analyzer::new(opts);
    let at = |run: &str, s: i64, rec: Record| Envelope { v: 1, run: run.into(), seq: 0, ts: t0 + Duration::seconds(s), mono_ns: 0, rec };
    for r in runs {
        if let Some((s, gap)) = r.start {
            let ev = EventKind::Start { version: "x".into(), gap_s: Some(gap), boot_id: "b".into(), prev_boot_id: None };
            a.push(&at(r.name, s, Record::Event(ev)));
        }
        for s in (r.ticks.0..=r.ticks.1).step_by(tick_s as usize) {
            let state = if (bad.0..bad.1).contains(&s) { PathState::WanDown } else { PathState::Ok };
            a.push(&at(r.name, s, samp("eth0", IfaceRole::Ethernet, state, 1.0)));
        }
    }
    let r = a.finish(&[]);
    let cut = |e: &Episode| e.finding.blinded.iter().any(|b| b.msg.code == "b_monitor_gap_start");
    r.episodes.iter().filter(|e| e.iface == "eth0").map(|e| ((e.start - t0).num_seconds(), cut(e))).collect()
}

#[test]
fn an_outage_across_a_restart_is_cut_at_the_first_tick_after_it() {
    let run1 = |last: i64| Run { name: "r1", start: None, ticks: (0, last) };
    let run = |name, start: i64, gap: f64, last: i64| Run { name, start: Some((start, gap)), ticks: (start, last) };
    // (row, tick (s), runs, bad ticks [from, to), (start, cut) of each eth0 episode)
    type Row = (&'static str, i64, Vec<Run>, (i64, i64), Vec<(i64, bool)>);
    let rows: [Row; 3] = [
        (
            "a 6 s restart at a 1 s tick: the coverage joins",
            1,
            vec![run1(100), run("r2", 106, 6.0, 150)],
            (90, 120),
            vec![(90, false), (106, true)],
        ),
        (
            "an 8 s restart at a 5 s tick: the coverage joins",
            5,
            vec![run1(100), run("r2", 112, 8.0, 200)],
            (80, 140),
            vec![(80, false), (112, true)],
        ),
        (
            "two restarts in one outage",
            1,
            vec![run1(100), run("r2", 106, 6.0, 114), run("r3", 120, 6.0, 150)],
            (90, 130),
            vec![(90, false), (106, true), (120, true)],
        ),
    ];
    for (row, tick_s, runs, bad, want) in rows {
        assert_eq!(cut_marks(tick_s, &runs, bad), want, "{row}");
    }
}
