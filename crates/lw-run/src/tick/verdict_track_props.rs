//! Property test of the live step (task 0178, task 0365): random late, on-time and own tick
//! sequences through [`VerdictTrack::step`], the step of the tick loop. The hand-made rows stay in
//! `overrun_tests` and `stall_tests`; this test checks the invariants for any sequence.

use super::*;
use proptest::prelude::*;

/// Many short cases: a case is a few hundred cheap steps.
fn config() -> ProptestConfig {
    ProptestConfig { cases: 512, failure_persistence: None, ..ProptestConfig::default() }
}

/// One tick: the verdict of the tick, its lateness and its class on time.
#[derive(Clone, Copy, Debug)]
struct Tick {
    of_tick: LiveVerdict,
    late: Late,
    class: TickClass,
}

/// The lateness: mostly on time, so that windows end and marks clear; late for each cause.
fn late() -> impl Strategy<Value = Late> {
    prop_oneof![
        6 => Just(Late { overrun: false, after_long_run: false }),
        2 => Just(Late { overrun: true, after_long_run: false }),
        1 => Just(Late { overrun: false, after_long_run: true }),
    ]
}

fn class() -> impl Strategy<Value = TickClass> {
    prop_oneof![5 => Just(TickClass::Evidence), 3 => Just(TickClass::Good), 2 => Just(TickClass::Own)]
}

/// A verdict of the tick: good, unknown, or a failing layer (two layers, so a layer change and a
/// held layer of another kind both come).
fn verdict() -> impl Strategy<Value = Verdict> {
    prop_oneof![
        3 => Just(Verdict::AllOk),
        1 => Just(Verdict::Unknown),
        4 => Just(Verdict::RouterProblem),
        2 => Just(Verdict::WifiProblem),
    ]
}

fn tick() -> impl Strategy<Value = Tick> {
    (verdict(), any::<bool>(), late(), class()).prop_map(|(verdict, one_path, late, class)| Tick {
        of_tick: LiveVerdict::new(verdict, one_path),
        late,
        class,
    })
}

/// A sequence: a few runs, each one tick kind repeated, so long stalls, periodic stalls and long
/// outages on time all come (pure random ticks rarely make a run of six late ticks).
fn ticks() -> impl Strategy<Value = Vec<Tick>> {
    prop::collection::vec((tick(), 1usize..8), 1..60)
        .prop_map(|runs| runs.into_iter().flat_map(|(t, n)| std::iter::repeat_n(t, n)).collect())
}

proptest! {
    #![proptest_config(config())]

    /// Task 0365 invariants, after every tick of any sequence, for each profile (debounce 1-6):
    /// 1. no urgent outage alert while the stall mark is set, and none from a late or own tick
    ///    (task 0343 D2);
    /// 2. the hold is pinned only with the stall mark;
    /// 3. a tick whose verdict is `AllOk` always ends a pin that was there before it (rule 28,
    ///    late or on time);
    /// 4. the live verdict carries the stall mark exactly when the alert names the host
    ///    (task 0364 rule 2);
    /// 5. after any sequence, `clear_after` good ticks on time in a row clear the mark, whatever
    ///    their verdict (task 0178 invariant 3; the rule of task 0169 item 2).
    #[test]
    fn the_live_step_keeps_the_stall_invariants(
        debounce in 1u32..=6,
        min_outage_s in 0u64..20,
        ticks in ticks(),
        tail in prop::collection::vec(verdict(), 11),
    ) {
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default();
        let mut track = VerdictTrack::new(debounce, min_outage_s, t0.into());
        for (i, t) in (0i64..).zip(&ticks) {
            let was_pinned = track.pinned();
            let step = track.step(t.of_tick, t.of_tick.verdict, t.late, t.class, (t0 + chrono::Duration::seconds(i)).into());
            let urgent = step.alert.as_ref().is_some_and(|m| m.urgent);
            prop_assert!(!(urgent && track.host_stalled()), "tick {i}: an urgent alert with the stall mark");
            let on_time_evidence = !t.late.overrun && !t.late.after_long_run && t.class == TickClass::Evidence;
            prop_assert!(!urgent || on_time_evidence, "tick {i}: an urgent alert from {t:?}");
            prop_assert!(!track.pinned() || track.host_stalled(), "tick {i}: pinned without the mark");
            // Task 0364 rule 2: the mark on the live verdict is the fact of the alert gate.
            prop_assert_eq!(step.live.host_stalled, track.alert_gate() == AlertGate::HostStalled, "tick {}", i);
            if was_pinned && t.of_tick.verdict == Verdict::AllOk {
                prop_assert!(!track.pinned(), "tick {i}: {t:?} did not end the pin");
            }
        }
        let clear_after = classify::limits::STALL_CLEAR_ON_TIME_TICKS.max(2 * (debounce - 1) + 1);
        let on_time = Late { overrun: false, after_long_run: false };
        for (i, verdict) in (ticks.len() as i64..).zip(tail.into_iter().take(clear_after as usize)) {
            let of_tick = LiveVerdict::new(verdict, false);
            track.step(of_tick, verdict, on_time, TickClass::Good, (t0 + chrono::Duration::seconds(i)).into());
        }
        prop_assert!(!track.host_stalled(), "{clear_after} good ticks on time did not clear the mark");
    }
}
