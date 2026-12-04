//! A Wi-Fi path without carrier yet in the run takes no part, offline as in the live loop
//! (`classify::takes_part_in_verdict`, task 0249): it is a configured path that never had link,
//! not a session-long Wi-Fi outage. One row goes through both: the report from samples, and the
//! live rule tick by tick on the same samples.
use super::*;
use crate::classify::takes_part_in_verdict;
use std::collections::HashMap;

const SECS: i64 = 300;
/// The cable outage: 30 s of `WanDown`.
const OUTAGE: std::ops::Range<i64> = 100..130;

fn t0() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

/// One sample with the given carrier.
fn sample(iface: &str, role: IfaceRole, state: PathState, carrier: bool) -> Sample {
    let Record::Sample(mut s) = samp(iface, role, state, 2.0) else { unreachable!() };
    s.link.carrier = carrier;
    s
}

/// What the Wi-Fi does at second `i` of the session (carrier, state), and the run it is in.
struct WifiRow {
    name: &'static str,
    wifi: fn(i64) -> (bool, PathState),
    run: fn(i64) -> &'static str,
}

/// The samples: eth0 measured with one 30 s `WanDown`, and wlo1 as the row says.
fn samples(row: &WifiRow) -> Vec<(DateTime<Utc>, &'static str, Sample)> {
    let mut v = vec![];
    for i in 0..SECS {
        let t = t0() + Duration::seconds(i);
        let eth = if OUTAGE.contains(&i) { PathState::WanDown } else { PathState::Ok };
        let (carrier, w) = (row.wifi)(i);
        v.push((t, (row.run)(i), sample("eth0", IfaceRole::Ethernet, eth, true)));
        v.push((t, (row.run)(i), sample("wlo1", IfaceRole::Wifi, w, carrier)));
    }
    v
}

fn report(row: &WifiRow) -> Report {
    let mut a = Analyzer::new(Opts::default());
    for (ts, run, s) in samples(row) {
        a.push(&Envelope { v: 1, run: run.into(), seq: 0, ts, mono_ns: 0, rec: Record::Sample(s) });
    }
    a.finish(&[])
}

/// The live rule on the same samples: per run, the last carrier of each path; the number of
/// ticks in which wlo1 takes part in the verdict.
fn live_wifi_ticks(row: &WifiRow) -> u64 {
    let mut seen: HashMap<(&str, String), DateTime<Utc>> = HashMap::new();
    let mut n = 0;
    for (ts, run, s) in samples(row) {
        if s.link.carrier {
            seen.insert((run, s.iface.clone()), ts);
        }
        let last = seen.get(&(run, s.iface.clone())).copied();
        n += u64::from(s.iface == "wlo1" && takes_part_in_verdict(s.role, s.link.carrier, last, ts));
    }
    n
}

/// The ticks of wlo1 in the report: measured ticks and Wi-Fi outages, not no-link ticks.
fn offline_wifi_ticks(row: &WifiRow) -> u64 {
    report(row).ifaces.iter().find(|i| i.iface == "wlo1").expect("wlo1 in the report").ticks
}

const NEVER: WifiRow = WifiRow { name: "never associated", wifi: |_| (false, PathState::LinkDown), run: |_| "r1" };
const LOST: WifiRow = WifiRow {
    name: "associated, then lost association",
    wifi: |i| if i < 50 { (true, PathState::Ok) } else { (false, PathState::LinkDown) },
    run: |_| "r1",
};
/// A new run starts at 50 s; the Wi-Fi associated in the first run only.
const NEW_RUN: WifiRow = WifiRow {
    name: "associated in an earlier run only",
    wifi: |i| if i < 50 { (true, PathState::Ok) } else { (false, PathState::LinkDown) },
    run: |i| if i < 50 { "r1" } else { "r2" },
};

#[test]
fn a_wifi_that_never_associated_is_a_path_that_never_had_link() {
    let r = report(&NEVER);
    let w = r.ifaces.iter().find(|i| i.iface == "wlo1").unwrap();
    assert!(w.never_had_link(), "{w:?}");
    assert!(r.episodes.iter().all(|e| e.iface == "eth0"), "{:#?}", r.episodes);
    let never: Vec<_> = r.findings_msg.iter().filter(|m| m.code == "f_never_link").map(|m| m.args["iface"].as_str()).collect();
    assert_eq!(never, ["wlo1"]);
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    assert_eq!(r.episodes[0].cause, Verdict::SinglePath, "the cable alone cannot name a layer");
    let h = crate::verdict::headline(&r, None);
    assert_eq!(h.code, "single_health_no_wifi", "{h:?}");
    assert_eq!(h.args.get("wifi").map(String::as_str), Some("wlo1"));
}

#[test]
fn offline_and_live_agree_on_when_the_wifi_takes_part() {
    for (row, ticks) in [(&NEVER, 0), (&LOST, SECS as u64), (&NEW_RUN, 50)] {
        assert_eq!((offline_wifi_ticks(row), live_wifi_ticks(row)), (ticks, ticks), "{}", row.name);
    }
}
