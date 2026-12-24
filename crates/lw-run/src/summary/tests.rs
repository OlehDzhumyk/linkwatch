//! `summary.json` (the session list) and the report must give the same availability for one
//! session (task 0192).

use super::*;
use crate::config::Classify;
use crate::model::test_util::base_sample;
use crate::tick::{IspHop, PathSet};
use chrono::{DateTime, TimeZone, Utc};
use lw_session as session;
use std::net::Ipv4Addr;
use std::path::Path;

const SESSION: &str = "20260101T120000Z";
const PERIOD: Duration = Duration::from_secs(1);

/// What one path does in one tick.
#[derive(Clone, Copy, PartialEq)]
enum Probe {
    Up,
    /// The router answers, the internet does not.
    WanDown,
    /// No carrier and no address.
    NoLink,
    /// Nobody read the link; the internet answers.
    UnreadUp,
    /// Nobody read the link, and the internet does not answer (task 0628).
    Blind,
}

/// One path of the input: name, role and what it does at tick `i`.
type Path_ = (&'static str, IfaceRole, fn(u64) -> Probe);

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap()
}

fn sample(iface: &str, role: IfaceRole, p: Probe, at: DateTime<Utc>) -> Sample {
    let linked = p != Probe::NoLink;
    let up = matches!(p, Probe::Up | Probe::UnreadUp);
    let read = !matches!(p, Probe::UnreadUp | Probe::Blind);
    let gw = linked.then(|| ProbeResult::ok(2.0));
    Sample {
        iface: iface.into(),
        role,
        link: read.then(|| LinkState {
            present: true,
            up: true,
            carrier: linked,
            ipv4: linked.then_some(Ipv4Addr::new(192, 0, 2, 10)),
            gateway: linked.then_some(Ipv4Addr::new(192, 0, 2, 1)),
            ..LinkState::default()
        }),
        gw,
        net: MultiResult { ok: if up { 3 } else { 0 }, of: 3, rtt_ms: up.then_some(15.0), host_ms: None },
        t: Some(at),
        ..base_sample()
    }
}

/// Runs `ticks` ticks through the path step of the tick loop ([`PathSet::feed`]: only the paths
/// that take part give the verdict) and the totals, and returns the totals and the recorded
/// samples.
fn record(paths: &[Path_], ticks: u64) -> (Summary, Vec<Envelope>) {
    let mut sum = Summary::default();
    let mut set = PathSet::new(&Classify::default(), paths.iter().map(|(iface, ..)| *iface), t0());
    let mut hop = IspHop::new(None);
    let mut recorded = Vec::new();
    for i in 0..ticks {
        let at = t0() + chrono::Duration::seconds(i as i64);
        set.begin_tick();
        sum.ticks += 1;
        for (iface, role, probe) in paths {
            let mut s = sample(iface, *role, probe(i), at);
            let fed = set.feed(&mut hop, &mut s, false, at).expect("a path of the run");
            sum.path_tick(&s, fed.debounced, fed.transition.is_some(), at, PERIOD);
            let seq = recorded.len() as u64 + 1;
            recorded.push(Envelope {
                v: SCHEMA_VERSION,
                run: "r1".into(),
                seq,
                ts: at,
                mono_ns: i * 1_000_000_000,
                rec: Record::Sample(s),
            });
        }
        sum.verdict_tick(set.tick().of_tick(hop.known()).verdict, PERIOD);
    }
    (sum, recorded)
}

/// Writes the session directory `<data_dir>/<SESSION>` as a closed session.
fn write_session(data_dir: &Path, sum: &Summary, recorded: &[Envelope]) -> std::path::PathBuf {
    let dir = data_dir.join(SESSION);
    std::fs::create_dir_all(&dir).unwrap();
    let meta = SessionMeta {
        v: SCHEMA_VERSION,
        session: SESSION.into(),
        started: t0(),
        host: "synthetic".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        point: None,
        label: Some("synthetic 0192".into()),
        note: None,
        config: serde_json::json!({}),
        host_id: None,
        tz_offset_s: Some(0),
        clock_synced: Some(true),
        network: None,
        targets: Vec::new(),
        signals: None,
        adapters: Vec::new(),
    };
    let lines: String = recorded.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
    let end = recorded.last().map_or_else(t0, |e| e.ts);
    let snap = LiveSnapshot { session: Some(meta.clone()), ..LiveSnapshot::default() };
    std::fs::write(dir.join("meta.json"), serde_json::to_vec_pretty(&meta).unwrap()).unwrap();
    std::fs::write(dir.join("samples-20260101.jsonl"), lines).unwrap();
    std::fs::write(dir.join("heartbeat"), serde_json::json!({"ts": end, "boot_id": "synthetic", "mono_ns": 0}).to_string()).unwrap();
    std::fs::write(dir.join("summary.json"), sum.json(&snap, recorded.len() as f64).to_string()).unwrap();
    dir
}

/// The availability of `summary.json` and of the path that the report shows first (the lowest
/// availability of the measured paths), with the report's two decimals.
fn both(dir: &Path) -> (String, String) {
    let list = crate::store::read::summary(dir).unwrap()["availability_pct"].as_f64().unwrap();
    let report = session::load(dir, &session::LoadOpts::default()).unwrap().report;
    let first = lw_core::analyze::availability::session_pct(&report).unwrap();
    (format!("{list:.2}"), format!("{first:.2}"))
}

fn up(_: u64) -> Probe {
    Probe::Up
}

/// Five drops: a better path than [`blips`].
fn few_blips(i: u64) -> Probe {
    if i % 2000 == 1000 { Probe::WanDown } else { Probe::Up }
}

/// No link for half of the run, then 20 isolated drops.
fn late_link(i: u64) -> Probe {
    match i {
        0..5000 => Probe::NoLink,
        _ if i % 250 == 100 => Probe::WanDown,
        _ => Probe::Up,
    }
}

/// The link is lost once, for 10 s.
fn lost_link(i: u64) -> Probe {
    if (5000..5010).contains(&i) { Probe::NoLink } else { Probe::Up }
}

/// Nobody reads the link in the second half: it answers for a while, then not.
fn unread_half(i: u64) -> Probe {
    match i {
        0..5000 => {
            if i % 250 == 100 {
                Probe::WanDown
            } else {
                Probe::Up
            }
        }
        5000..6000 => Probe::UnreadUp,
        _ => Probe::Blind,
    }
}

/// 20 isolated 1 s drops in 10 000 ticks: the debounce of 3 ticks hides every one.
fn blips(i: u64) -> Probe {
    if i % 500 == 250 { Probe::WanDown } else { Probe::Up }
}

#[test]
fn isolated_drops_count_in_the_session_list_as_in_the_report() {
    let (sum, recorded) = record(&[("wlan0", IfaceRole::Wifi, blips)], 10_000);
    let tmp = tempfile::tempdir().unwrap();
    let (list, report) = both(&write_session(tmp.path(), &sum, &recorded));
    assert_eq!((list.as_str(), report.as_str()), ("99.80", "99.80"), "(summary.json, report)");
}

#[test]
fn the_session_list_follows_the_rule_of_the_report() {
    use IfaceRole::{Ethernet, Wifi};
    let cases: [(&str, &[Path_], &str); 7] = [
        ("no bad tick", &[("eth0", Ethernet, up), ("wlan0", Wifi, up)], "100.00"),
        ("two paths: the lower one", &[("eth0", Ethernet, few_blips), ("wlan0", Wifi, blips)], "99.80"),
        ("a cable plugged late is not measured before", &[("eth0", Ethernet, late_link)], "99.60"),
        ("a Wi-Fi that joins late is not measured before", &[("wlan0", Wifi, late_link)], "99.60"),
        ("a lost Wi-Fi link is downtime", &[("wlan0", Wifi, lost_link)], "99.90"),
        ("a pulled cable is not downtime", &[("eth0", Ethernet, lost_link)], "100.00"),
        // 20 drops of 6000 measured ticks: a blind tick is neither good nor bad (task 0628).
        ("a link that nobody reads is not good time", &[("eth0", Ethernet, unread_half)], "99.67"),
    ];
    for (name, paths, want) in cases {
        let (sum, recorded) = record(paths, 10_000);
        let tmp = tempfile::tempdir().unwrap();
        let (list, report) = both(&write_session(tmp.path(), &sum, &recorded));
        println!("{name}: summary.json {list} %, report {report} %");
        assert_eq!((list.as_str(), report.as_str()), (want, want), "{name}: (summary.json, report)");
    }
}

/// Task 0383 r1 f2: a session whose verdict was only `unknown` (no path had link) is not listed
/// as "All OK"; one with healthy ticks still is.
#[test]
fn the_session_list_verdict_is_not_all_ok_without_a_healthy_tick() {
    use IfaceRole::{Ethernet, Wifi};
    fn no_link(_: u64) -> Probe {
        Probe::NoLink
    }
    let cases: [(&str, &[Path_], &str); 3] = [
        ("no path had link", &[("eth0", Ethernet, no_link)], "unknown"),
        ("no bad tick", &[("eth0", Ethernet, up), ("wlan0", Wifi, up)], "all_ok"),
        ("a Wi-Fi without link takes no part", &[("wlan0", Wifi, no_link)], "unknown"),
    ];
    for (name, paths, want) in cases {
        let (sum, _) = record(paths, 60);
        assert_eq!(sum.json(&LiveSnapshot::default(), 60.0)["verdict"], want, "{name}");
    }
}

/// A cable with link for the first `N` ticks only.
fn up_for<const N: u64>(i: u64) -> Probe {
    if i < N { Probe::Up } else { Probe::NoLink }
}

/// Task 0390: a run that measured almost nothing is not listed as "All OK". The report of the same
/// samples says `little_measured` or `little_read` exactly for the rows that the list gives as `unknown`.
#[test]
fn the_session_list_is_not_all_ok_when_almost_nothing_was_measured() {
    use IfaceRole::{Ethernet, Wifi};
    fn no_link(_: u64) -> Probe {
        Probe::NoLink
    }
    fn failed_first_minute(i: u64) -> Probe {
        if i < 60 { Probe::WanDown } else { Probe::NoLink }
    }
    fn blind_after_a_minute(i: u64) -> Probe {
        if i < 60 { Probe::Up } else { Probe::Blind }
    }
    let cases: [(&str, &[Path_], u64, &str); 7] = [
        ("one minute of a 20 h run", &[("eth0", Ethernet, up_for::<60>)], 72_000, "unknown"),
        ("one minute, then nobody can read the path (task 0628)", &[("wlan0", Wifi, blind_after_a_minute)], 72_000, "unknown"),
        ("the same, exactly at the limit", &[("wlan0", Wifi, blind_after_a_minute)], 1200, "all_ok"),
        ("exactly at the limit", &[("eth0", Ethernet, up_for::<60>)], 1200, "all_ok"),
        ("one tick under the limit", &[("eth0", Ethernet, up_for::<59>)], 1200, "unknown"),
        ("a Wi-Fi without link does not pull down", &[("eth0", Ethernet, up_for::<100>), ("wlan0", Wifi, no_link)], 1200, "all_ok"),
        ("a failure keeps its verdict", &[("eth0", Ethernet, failed_first_minute)], 72_000, "upstream_problem"),
    ];
    let (mut got, mut want) = (Vec::new(), Vec::new());
    for (name, paths, ticks, listed) in cases {
        let (sum, recorded) = record(paths, ticks);
        let tmp = tempfile::tempdir().unwrap();
        let dir = write_session(tmp.path(), &sum, &recorded);
        let verdict = crate::store::read::summary(&dir).unwrap()["verdict"].as_str().unwrap().to_string();
        let report = session::load(&dir, &session::LoadOpts::default()).unwrap().report;
        let little = ["little_measured", "little_read"].contains(&lw_core::verdict::headline(&report, None).code);
        got.push((name, verdict, little));
        want.push((name, listed.to_string(), listed == "unknown"));
    }
    assert_eq!(got, want, "(row, summary.json verdict, report says that little was measured)");
}

/// A row: name, each tick verdict with its count, the listed verdict and `verdict_seconds`.
type SecondsCase = (&'static str, &'static [(Verdict, u64)], &'static str, serde_json::Value);

/// Task 0384: the verdict and the seconds of `summary.json` for given tick verdicts. The seconds
/// are keyed by verdict name, and of two failing verdicts with equal time the later name wins.
#[test]
fn the_session_list_verdict_from_the_seconds_of_each_verdict() {
    use Verdict::{AllOk, Dns, Unknown, WifiProblem};
    let cases: [SecondsCase; 4] = [
        ("unknown does not hide a healthy tick", &[(Unknown, 9), (AllOk, 1)], "all_ok", serde_json::json!({"all_ok": 1.0, "unknown": 9.0})),
        ("a short failure beats healthy ticks", &[(AllOk, 9), (Dns, 1)], "dns", serde_json::json!({"all_ok": 9.0, "dns": 1.0})),
        ("the most time wins", &[(WifiProblem, 2), (Dns, 3)], "dns", serde_json::json!({"dns": 3.0, "wifi_problem": 2.0})),
        ("equal time: the later name", &[(WifiProblem, 2), (Dns, 2)], "wifi_problem", serde_json::json!({"dns": 2.0, "wifi_problem": 2.0})),
    ];
    for (name, ticks, want, seconds) in cases {
        let mut sum = Summary::default();
        for &(v, n) in ticks {
            (0..n).for_each(|_| sum.verdict_tick(v, PERIOD));
        }
        let json = sum.json(&LiveSnapshot::default(), 0.0);
        assert_eq!((&json["verdict"], &json["verdict_seconds"]), (&serde_json::json!(want), &seconds), "{name}");
    }
}

/// Task 0770: v1.1.1 does not know `router_or_beyond`, so the file has `mixed`; the reader of the
/// session list gets the full name and the exact seconds back.
#[test]
fn the_file_has_a_verdict_that_an_old_version_knows_and_the_list_has_the_full_name() {
    let mut sum = Summary::default();
    for (v, n) in [(Verdict::AllOk, 9), (Verdict::Mixed, 1), (Verdict::RouterOrBeyond, 5)] {
        (0..n).for_each(|_| sum.verdict_tick(v, PERIOD));
    }
    let tmp = tempfile::tempdir().unwrap();
    let stored = sum.json(&LiveSnapshot::default(), 0.0);
    std::fs::write(tmp.path().join("summary.json"), stored.to_string()).unwrap();
    assert_eq!((&stored["verdict"], &stored["verdict_seconds"]["mixed"]), (&serde_json::json!("mixed"), &serde_json::json!(6.0)));
    assert!(stored["verdict_seconds"].get("router_or_beyond").is_none(), "{stored}");
    let read = crate::store::read::summary(tmp.path()).unwrap();
    assert_eq!(read["verdict"], "router_or_beyond");
    assert_eq!(read["verdict_seconds"], serde_json::json!({"all_ok": 9.0, "mixed": 1.0, "router_or_beyond": 5.0}));
}

/// Task 0297 item 1 (owner 2026-12-08): a run in which no path was measured lists no
/// availability (null), never 0.00; the report of the same samples has no measured path either.
#[test]
fn a_run_without_a_measured_path_lists_no_availability() {
    use IfaceRole::{Ethernet, Wifi};
    fn no_link(_: u64) -> Probe {
        Probe::NoLink
    }
    let cases: [(&str, &[Path_]); 2] =
        [("a cable without link", &[("eth0", Ethernet, no_link)]), ("a Wi-Fi that never joined", &[("wlan0", Wifi, no_link)])];
    for (name, paths) in cases {
        let (sum, recorded) = record(paths, 600);
        let tmp = tempfile::tempdir().unwrap();
        let dir = write_session(tmp.path(), &sum, &recorded);
        let list = &crate::store::read::summary(&dir).unwrap()["availability_pct"];
        let report = session::load(&dir, &session::LoadOpts::default()).unwrap().report;
        let first = lw_core::analyze::availability::session_pct(&report);
        assert_eq!((list, first), (&serde_json::Value::Null, None), "{name}: (summary.json, report)");
    }
}

/// Task 0470: `summary.json` says how much of the run its availability path measured, with the
/// percent of the report's coverage of the same samples, and the seconds without link per path.
#[test]
fn the_session_list_measured_share_follows_the_coverage_of_the_report() {
    use IfaceRole::{Ethernet, Wifi};
    let cases: [(&str, &[Path_], u64, serde_json::Value); 4] = [
        ("all measured", &[("eth0", Ethernet, up)], 100, serde_json::json!({})),
        ("a cable plugged late", &[("eth0", Ethernet, late_link)], 50, serde_json::json!({"eth0": 5000.0})),
        ("10 s pulled: 99.9 % is 99, never 100", &[("eth0", Ethernet, lost_link)], 99, serde_json::json!({"eth0": 10.0})),
        (
            "the lower path (eth0, 99.6 %) names it",
            &[("eth0", Ethernet, late_link), ("wlan0", Wifi, blips)],
            50,
            serde_json::json!({"eth0": 5000.0}),
        ),
    ];
    for (name, paths, want, no_link_s) in cases {
        let (sum, recorded) = record(paths, 10_000);
        let tmp = tempfile::tempdir().unwrap();
        let dir = write_session(tmp.path(), &sum, &recorded);
        let json = crate::store::read::summary(&dir).unwrap();
        let report = session::load(&dir, &session::LoadOpts::default()).unwrap().report;
        let first = lw_core::analyze::availability::lowest_path(&report).expect("a measured path");
        assert_eq!(json["measured_pct"].as_u64(), Some(want), "{name}: summary.json");
        assert_eq!(first.coverage.measured_pct(), want, "{name}: report");
        assert_eq!(json["no_link_s"], no_link_s, "{name}");
        let not_measured = no_link_s.as_object().map_or(0.0, |m| m.get("eth0").and_then(serde_json::Value::as_f64).unwrap_or(0.0));
        assert_eq!(json["not_measured_s"].as_f64(), Some(not_measured), "{name}: the seconds of the named path");
    }
}

/// Task 0599: of paths with the same availability the run totals name the Wi-Fi path, as the report
/// does, and of two Wi-Fi paths the first name. The link time tells which path was named.
#[test]
fn the_session_list_names_the_wifi_path_of_a_tie_as_the_report() {
    use IfaceRole::{Ethernet, Wifi};
    fn no_link(_: u64) -> Probe {
        Probe::NoLink
    }
    /// The link comes after 5000 ticks; then no drop.
    fn joins_late(i: u64) -> Probe {
        if i < 5000 { Probe::NoLink } else { Probe::Up }
    }
    // (case, paths, the measured share of the named path: 50 % is the one that joins late)
    let cases: [(&str, &[Path_], u64); 6] = [
        ("cable and Wi-Fi that joins late", &[("eth0", Ethernet, up), ("wlan0", Wifi, joins_late)], 50),
        ("cable that joins late, and Wi-Fi", &[("eth0", Ethernet, joins_late), ("wlan0", Wifi, up)], 100),
        ("two Wi-Fi paths: the first name", &[("wlan0", Wifi, joins_late), ("wlan1", Wifi, up)], 50),
        ("two cables: the first name", &[("eth0", Ethernet, joins_late), ("eth1", Ethernet, up)], 50),
        ("a Wi-Fi that was never measured", &[("eth0", Ethernet, joins_late), ("wlan0", Wifi, no_link)], 50),
        ("no tie: the lower cable", &[("eth0", Ethernet, late_link), ("wlan0", Wifi, up)], 50),
    ];
    for (name, paths, want) in cases {
        let (sum, recorded) = record(paths, 10_000);
        let tmp = tempfile::tempdir().unwrap();
        let dir = write_session(tmp.path(), &sum, &recorded);
        let json = crate::store::read::summary(&dir).unwrap();
        let report = session::load(&dir, &session::LoadOpts::default()).unwrap().report;
        let first = lw_core::analyze::availability::lowest_path(&report).expect("a measured path");
        assert_eq!((json["measured_pct"].as_u64(), first.coverage.measured_pct()), (Some(want), want), "{name}: (summary.json, report)");
    }
}

/// Task 0470 r1 f3: a host suspend of 3 h inside one run (the wall clock jumps, no tick) is not
/// measured in `summary.json`, as in the report: the session list fallback shows its coverage.
#[test]
fn time_inside_a_run_with_no_tick_is_not_measured_in_summary_json() {
    let mut sum = Summary::default();
    let mut recorded = Vec::new();
    for i in 0..1200u64 {
        let at = t0() + chrono::Duration::seconds(if i < 600 { i } else { i + 10_800 } as i64);
        let mut s = sample("wlo1", IfaceRole::Wifi, Probe::Up, at);
        s.state = PathState::Ok;
        sum.ticks += 1;
        sum.path_tick(&s, PathState::Ok, false, at, PERIOD);
        sum.verdict_tick(Verdict::AllOk, PERIOD);
        recorded.push(Envelope {
            v: SCHEMA_VERSION,
            run: "r1".into(),
            seq: i + 1,
            ts: at,
            mono_ns: i * 1_000_000_000,
            rec: Record::Sample(s),
        });
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = write_session(tmp.path(), &sum, &recorded);
    let json = crate::store::read::summary(&dir).unwrap();
    let report = session::load(&dir, &session::LoadOpts::default()).unwrap().report;
    let first = lw_core::analyze::availability::lowest_path(&report).expect("a measured path");
    assert_eq!(json["coverage"]["no_data_s"], 10_800, "summary.json: no data 3:00:00");
    assert_eq!(first.coverage.no_data_s, 10_800, "the report: no data 3:00:00");
    // 1200 measured of 12 000 s.
    assert_eq!((json["measured_pct"].as_u64(), json["not_measured_s"].as_u64()), (Some(10), Some(10_800)));
    assert_eq!(serde_json::from_value::<lw_core::analyze::Coverage>(json["coverage"].clone()).unwrap(), first.coverage);
}

/// Task 0827: a step of the wall clock is no time without a tick; a sleep is. The boot clock says which.
#[test]
fn a_clock_step_is_no_time_without_data_in_summary_json() {
    let coverage = |wall_off: i64, slept: u64| {
        let mut sum = Summary::default();
        for i in 0..1200u64 {
            let (off, slept) = if i < 600 { (0, 0) } else { (wall_off, slept) };
            let at = t0() + chrono::Duration::seconds((i + slept) as i64 + off);
            let s = Sample { state: PathState::Ok, ..sample("wlo1", IfaceRole::Wifi, Probe::Up, at) };
            sum.path_tick(&s, PathState::Ok, false, Moment::live(at, (500 + i + slept) * 1_000_000_000), PERIOD);
        }
        let c = sum.time["wlo1"].coverage();
        (c.measured_s, c.no_data_s)
    };
    assert_eq!(coverage(0, 0), (1200, 0), "control");
    assert_eq!(coverage(3600, 0), (1200, 0), "1 h forward");
    assert_eq!(coverage(-3600, 0), (1200, 0), "1 h back");
    assert_eq!(coverage(-3600, 10_800), (1200, 10_800), "a sleep of 3 h with a step back");
}
