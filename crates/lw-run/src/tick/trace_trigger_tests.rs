//! Spec §2 and §4: the level gate, one trace per outage, the per-path gap, the day cap, the
//! baseline and the PMTU triggers.

use super::*;
use chrono::{TimeDelta, TimeZone};
use std::net::Ipv4Addr;
use std::time::Duration;

fn t(s: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap() + TimeDelta::seconds(s)
}

/// The monotonic clock of the tick at second `s`.
fn m(s: i64) -> Duration {
    Duration::from_secs(s.unsigned_abs())
}

fn link(gw: [u8; 4]) -> LinkState {
    LinkState {
        v6: Default::default(),
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(Ipv4Addr::new(192, 168, 0, 42)),
        prefix_len: Some(24),
        gateway: Some(gw.into()),
        rx_bytes: 0,
        tx_bytes: 0,
    }
}

fn path(iface: &str, inst: PathState, gw_ok: bool) -> PathFacts {
    PathFacts::new(iface, inst, gw_ok, Some(&link([192, 168, 0, 1])))
}

fn traces(reqs: &[TraceRequest]) -> Vec<(String, TraceTrigger)> {
    reqs.iter()
        .filter_map(|r| match &r.job {
            TraceJob::Trace { trigger, .. } => Some((r.iface.clone(), *trigger)),
            TraceJob::Pmtu(_) => None,
        })
        .collect()
}

fn incidents(reqs: &[TraceRequest]) -> usize {
    traces(reqs).iter().filter(|(_, tr)| *tr == TraceTrigger::Incident).count()
}

/// Spec §9 item 3: at `basic` and `diagnose` (no `deep`) nothing is ever due, also in a long outage
/// and a long healthy time.
#[test]
fn no_request_without_deep() {
    let mut tr = TraceTriggers::default();
    for s in 0..4000 {
        let state = if s < 2000 { PathState::IspDown } else { PathState::Ok };
        assert!(tr.step_at(false, &[path("eth0", state, true)], t(s), m(s)).is_empty(), "tick {s}");
    }
}

/// An incident trace after exactly 3 bad ticks, with the onset and the state; one per outage, also
/// when the outage is longer than the gap.
#[test]
fn one_incident_trace_per_outage_after_3_ticks() {
    let mut tr = TraceTriggers::default();
    let mut got = Vec::new();
    for s in 0..1000 {
        let state = if s >= 10 { PathState::WanDown } else { PathState::Degraded };
        for r in tr.step_at(true, &[path("wlo1", state, false)], t(s), m(s)) {
            got.push((s, r));
        }
    }
    let inc: Vec<_> = got.iter().filter(|(_, r)| matches!(r.job, TraceJob::Trace { trigger: TraceTrigger::Incident, .. })).collect();
    assert_eq!(inc.len(), 1, "{got:?}");
    let (at, r) = inc[0];
    assert_eq!(*at, 12, "the third bad tick");
    assert_eq!(r.job, TraceJob::Trace { trigger: TraceTrigger::Incident, onset: Some(t(10)), state: Some(PathState::WanDown) });
}

/// Spec §2.2 item 1 and §2.3: which states trigger.
#[test]
fn only_failures_beyond_the_router_trigger() {
    let cases = [
        (PathState::IspDown, false, true),
        (PathState::WanDown, false, true),
        (PathState::Degraded, true, true),
        (PathState::Degraded, false, false),
        (PathState::LinkDown, false, false),
        (PathState::NoIp, false, false),
        (PathState::LanDown, false, false),
        (PathState::DnsDown, true, false),
    ];
    for (state, gw_ok, want) in cases {
        let mut tr = TraceTriggers::default();
        let n: usize = (0..20).map(|s| incidents(&tr.step_at(true, &[path("eth0", state, gw_ok)], t(s), m(s)))).sum();
        assert_eq!(n == 1, want, "{state:?} gw_ok {gw_ok}");
    }
}

/// Spec §7 "flapping outage": bad 3 ticks, ok 1 tick, again: at most one trace per 300 s per path.
#[test]
fn a_flapping_outage_gives_at_most_one_trace_per_300_s() {
    let mut tr = TraceTriggers::default();
    let mut at = Vec::new();
    for s in 0..1200 {
        let state = if s % 4 == 3 { PathState::Ok } else { PathState::IspDown };
        if incidents(&tr.step_at(true, &[path("eth0", state, true)], t(s), m(s))) > 0 {
            at.push(s);
        }
    }
    assert_eq!(at, vec![2, 302, 602, 902], "the gap holds, then the next outage traces");
    assert!(at.windows(2).all(|w| w[1] - w[0] >= TRACE_MIN_GAP_S));
}

/// The gap is per path: the other path traces in the same second (spec §7 "both paths fail").
#[test]
fn the_gap_is_per_path() {
    let mut tr = TraceTriggers::default();
    let mut n = 0;
    for s in 0..10 {
        n += incidents(&tr.step_at(true, &[path("eth0", PathState::IspDown, true), path("wlo1", PathState::IspDown, true)], t(s), m(s)));
    }
    assert_eq!(n, 2);
}

/// Spec §2.2 item 4: at most 96 traces of a path per UTC day (incidents and baselines together);
/// the next day counts again.
#[test]
fn at_most_96_traces_per_path_per_utc_day() {
    let mut tr = TraceTriggers::default();
    let mut per_day = [0usize; 2];
    // An outage every 301 s for two days: 287 outages per day would each get a trace without the cap.
    for k in 0..574i64 {
        let base = k * 301;
        for (d, state) in [(0, PathState::IspDown), (1, PathState::IspDown), (2, PathState::IspDown), (3, PathState::Ok)] {
            let now = t(base + d);
            let n = traces(&tr.step_at(true, &[path("eth0", state, true)], now, m(base + d))).len();
            per_day[(now - t(0)).num_days() as usize] += n;
        }
    }
    assert_eq!(per_day, [96, 96]);
}

/// Spec §2.4: the baseline 60 s after `deep` starts, then once per 3600 s while the path is ok.
#[test]
fn the_baseline_runs_60_s_after_deep_starts_then_hourly() {
    let mut tr = TraceTriggers::default();
    let mut at = Vec::new();
    for s in 0..7400 {
        let r = tr.step_at(true, &[path("eth0", PathState::Ok, true)], t(s), m(s));
        if traces(&r).iter().any(|(_, x)| *x == TraceTrigger::Baseline) {
            at.push(s);
        }
    }
    assert_eq!(at, vec![61, 3661, 7261], "the PMTU probe takes the tick at 60 s");
}

/// Spec §4.1: PMTU once 60 s after `deep` starts, once after a link change with link up, never more
/// than once per 300 s per path; `deep` off and on again starts it again.
#[test]
fn pmtu_after_deep_start_and_after_a_link_change() {
    let mut tr = TraceTriggers::default();
    let mut pmtu = Vec::new();
    let mut step = |tr: &mut TraceTriggers, deep: bool, s: i64, gw: [u8; 4]| {
        let f = PathFacts::new("eth0", PathState::Ok, true, Some(&link(gw)));
        for r in tr.step_at(deep, &[f], t(s), m(s)) {
            if let TraceJob::Pmtu(p) = r.job {
                pmtu.push((s, p));
            }
        }
    };
    for s in 0..100 {
        step(&mut tr, true, s, [192, 168, 0, 1]);
    }
    // A new gateway at 200 s: within 300 s of the first probe, so it waits for the gap.
    for s in 100..500 {
        step(&mut tr, true, s, if s < 200 { [192, 168, 0, 1] } else { [192, 168, 0, 254] });
    }
    // `deep` ends at 500 s and starts again at 600 s.
    for s in 500..600 {
        step(&mut tr, false, s, [192, 168, 0, 254]);
    }
    for s in 600..700 {
        step(&mut tr, true, s, [192, 168, 0, 254]);
    }
    assert_eq!(pmtu, vec![(60, PmtuTrigger::DeepStart), (360, PmtuTrigger::LinkChange), (660, PmtuTrigger::DeepStart)]);
}

/// Spec §4.1: what the link of the ticks 400 to 499 asks. Down: no probe then, one when it is up
/// again. Unread (task 0628): not a link change, on both sides.
#[test]
fn only_a_read_link_change_asks_a_pmtu_probe() {
    let up = link([192, 168, 0, 1]);
    let down = LinkState { carrier: false, ..up.clone() };
    let deep_start = (60, PmtuTrigger::DeepStart);
    for (middle, state, want) in
        [(Some(down), PathState::LinkDown, vec![deep_start, (500, PmtuTrigger::LinkChange)]), (None, PathState::Unknown, vec![deep_start])]
    {
        let mut tr = TraceTriggers::default();
        let mut kinds = Vec::new();
        for s in 0..1000 {
            let (l, st) = if (400..500).contains(&s) { (middle.as_ref(), state) } else { (Some(&up), PathState::Ok) };
            for r in tr.step_at(true, &[PathFacts::new("eth0", st, false, l)], t(s), m(s)) {
                if let TraceJob::Pmtu(p) = r.job {
                    kinds.push((s, p));
                }
            }
        }
        assert_eq!(kinds, want, "{state:?}");
    }
}

/// Review 0226 f8 (spec §7 "clock step"): the wall clock steps back 1 h between two outages; the
/// second outage traces when 300 s passed on the boot clock (the wall-clock gap would block it for
/// 1 h). The ok gap is too short for a baseline.
#[test]
fn a_wall_clock_step_back_does_not_block_the_next_trace() {
    let mut tr = TraceTriggers::default();
    let mut at = Vec::new();
    for s in 0..700 {
        let state = if (200..205).contains(&s) { PathState::Ok } else { PathState::IspDown };
        // The same UTC day before and after the step.
        let wall = if s < 203 { t(s + 7200) } else { t(s + 7200 - 3600) };
        if incidents(&tr.step_at(true, &[path("eth0", state, true)], wall, m(s))) > 0 {
            at.push(s);
        }
    }
    assert_eq!(at, vec![2, 302], "the second outage traces 300 s after the first trace");
}
