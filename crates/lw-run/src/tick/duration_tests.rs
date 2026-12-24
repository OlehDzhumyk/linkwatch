//! Task 0827: a stored `prev_duration_s` is the true time, also when the wall clock steps. The
//! ticks go through the steps of the live tick loop (`Paths::record`, `VerdictTrack::publish`)
//! and a real store.

use super::probed_tests::empty_sample;
use super::*;

const HOUR_S: i64 = 3600;
const ON_TIME: Late = Late { overrun: false, after_long_run: false };

/// The path is good until this second, then it has no internet.
const DOWN_FROM_S: i64 = 8;
/// The debounce confirms the fall here: 10 s after the first change at second 0.
const DOWN_SEEN_S: i64 = 10;

fn tick_sample(up: bool) -> Probed {
    let ip = |n| Some(Ipv4Addr::new(192, 0, 2, n));
    let link =
        LinkState { present: true, up: true, carrier: true, ipv4: ip(5), prefix_len: Some(24), gateway: ip(1), ..LinkState::default() };
    let net = |ok| if ok { ProbeResult::ok(12.0) } else { ProbeResult::fail("timeout") };
    let a = Answers { gw: Some(ProbeResult::ok(2.0)), isp: None, net: vec![net(up), net(up), net(up)], tcp: None, dns: None };
    probed(Sample { link: Some(link), ..empty_sample() }, a)
}

/// The stored `prev_duration_s` of the state changes, then of the verdict changes, and the time
/// without data in `summary.json`, of ticks at the moments that `time` gives.
async fn stored(time: impl Fn(i64) -> Moment) -> (Vec<f64>, Vec<f64>, Option<u64>) {
    let d = tempfile::tempdir().unwrap();
    let mut cfg = config::Config::default();
    cfg.classify.debounce_ticks = 3;
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(d.path(), &["wlo1"], cfg).await;
    let (mut paths, mut track) = (Paths::new(&ctx, time(0)), VerdictTrack::new(3, 600, time(0)));
    let (mut hop, mut sum) = (IspHop::new(None), Summary::default());
    for i in 0..=DOWN_SEEN_S {
        let now = time(i);
        let f = TickFacts {
            now,
            period: Duration::from_secs(1),
            overrun: false,
            host_late: false,
            speedtest_iface: None,
            scanning: HashSet::new(),
            scans: Default::default(),
        };
        paths.record(&ctx, &mut hop, &mut sum, vec![tick_sample(i < DOWN_FROM_S)], &f);
        let v = if i < DOWN_SEEN_S { Verdict::AllOk } else { Verdict::LineProblem };
        let class = if i < DOWN_SEEN_S { TickClass::Good } else { TickClass::Evidence };
        let step = track.step(LiveVerdict::new(v, false), v, ON_TIME, class, now);
        track.publish(&ctx, step, None);
    }
    let no_data_s = sum.to_json(&ctx)["coverage"]["no_data_s"].as_u64();
    (*ctx.store).clone().close(serde_json::json!({})).await.unwrap();
    let (mut states, mut verdicts) = (vec![], vec![]);
    for e in lw_store::read::iter(&d.path().join("facts"), Stream::Events) {
        match e.rec {
            Record::Event(EventKind::StateChange { prev_duration_s, .. }) => states.push(prev_duration_s),
            Record::Event(EventKind::VerdictChange { prev_duration_s, .. }) => verdicts.push(prev_duration_s),
            _ => {}
        }
    }
    (states, verdicts, no_data_s)
}

/// `true_s` after the start, with the wall clock `off_s` away from the right time.
fn live(true_s: i64, off_s: i64) -> Moment {
    let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    Moment::live(t0 + chrono::Duration::seconds(true_s + off_s), u64::try_from(500 + true_s).unwrap() * 1_000_000_000)
}

#[tokio::test]
async fn a_clock_step_does_not_change_a_stored_duration() {
    for step in [0, -HOUR_S, HOUR_S] {
        // From second 1, and (H1) in the tick of the change.
        for from in [1, DOWN_SEEN_S] {
            let got = stored(|i| live(i, if i >= from { step } else { 0 })).await;
            assert_eq!(got, (vec![0.0, 10.0], vec![0.0, 10.0], Some(0)), "step {step} at second {from}: (states, verdicts, no data)");
        }
    }
}

#[tokio::test]
async fn a_sleep_stays_in_a_stored_duration() {
    let got = stored(|i| live(if i >= 5 { i + 2 * HOUR_S } else { i }, 0)).await;
    assert_eq!(got, (vec![0.0, 7210.0], vec![0.0, 7210.0], Some(7200)), "(states, verdicts, no data)");
}

/// The tick loop reads the boot clock too, and the two clocks run together.
#[test]
fn the_moment_of_a_tick_has_both_clocks() {
    let (a, wall) = (timing::now(), chrono::Utc::now());
    let b = timing::now();
    assert!(a.boot.is_some() && b.boot >= a.boot, "{a:?} {b:?}");
    assert!((wall - a.at).num_milliseconds() < 1000, "{a:?}");
}
