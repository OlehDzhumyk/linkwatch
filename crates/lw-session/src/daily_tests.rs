//! Daily summaries (task 0326 round 2c, ADR 0013 D6): built from the report of one day.

use super::*;
use crate::model::*;
use crate::store::synth::{self, SynthSession};
use chrono::TimeZone;

/// Tick of the synthetic sessions (s): 10 s keeps a full day at 8 640 ticks per path.
const TICK: i64 = 10;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 23, 0, 0).unwrap()
}

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, d).unwrap()
}

fn sample(iface: &str, role: IfaceRole, bad: bool) -> Record {
    sample_load(iface, role, bad, false)
}

/// A sample; `load`: during our own speed test.
fn sample_load(iface: &str, role: IfaceRole, bad: bool, load: bool) -> Record {
    let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
    let s = serde_json::json!({
        "iface": iface, "role": role, "link": link, "net": {"ok": if bad { 0 } else { 3 }, "of": 3},
        "gw": {"ok": !bad}, "rx_delta": 0, "tx_delta": 0, "speedtest_active": load,
        "state": if bad { PathState::LanDown } else { PathState::Ok },
    });
    Record::Sample(serde_json::from_value(s).unwrap())
}

/// Seconds after `t0` (2026-03-01 23:00 UTC) where the Wi-Fi path is bad: 23:30 for 60 s; 23:59
/// to 00:01 across midnight; 03-02 10:00 for 120 s.
const BAD: [(i64, i64); 3] = [(1_800, 60), (3_540, 120), (3_600 + 36_000, 120)];

/// Two paths, from 03-01 23:00 to 03-03 01:00 (26 h), the Wi-Fi outages of [`BAD`]; `hole`: no
/// line for these seconds.
fn session(data: &Path, name: &str, hole: Option<(i64, i64)>) -> PathBuf {
    session_with_load(data, name, hole, None)
}

/// [`session`] with one more Wi-Fi outage `load` (start, seconds) during our own speed test.
fn session_with_load(data: &Path, name: &str, hole: Option<(i64, i64)>, load: Option<(i64, i64)>) -> PathBuf {
    session_full(data, name, hole, load, &[])
}

/// [`session`] with the events `extra` (second after `t0`, event); the second is a multiple of [`TICK`].
fn session_with_events(data: &Path, name: &str, extra: &[(i64, EventKind)]) -> PathBuf {
    session_full(data, name, None, None, extra)
}

fn session_full(data: &Path, name: &str, hole: Option<(i64, i64)>, load: Option<(i64, i64)>, extra: &[(i64, EventKind)]) -> PathBuf {
    let mut meta = synth::meta(name, t0());
    meta.config = serde_json::json!({"intervals": {"probe_ms": TICK * 1000}});
    let mut s = SynthSession::create(data, &meta, t0()).unwrap();
    for second in (0..26 * 3_600).step_by(TICK as usize) {
        if hole.is_some_and(|(from, len)| (from..from + len).contains(&second)) {
            continue;
        }
        let in_load = load.is_some_and(|(from, len)| (from..from + len).contains(&second));
        let bad = in_load || BAD.iter().any(|(from, len)| (*from..from + len).contains(&second));
        let wifi = sample_load("wlo1", IfaceRole::Wifi, bad, in_load);
        let mut recs = vec![wifi, sample("eth0", IfaceRole::Ethernet, false)];
        recs.extend(extra.iter().filter(|(at, _)| *at == second).map(|(_, e)| Record::Event(e.clone())));
        s.write(t0() + Duration::seconds(second), recs);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    dir
}

/// (iface, measured_s, bad_s) per path.
fn totals(s: &DailySummary) -> Vec<(String, f64, f64)> {
    s.paths.iter().map(|p| (p.iface.clone(), p.measured_s, p.bad_s)).collect()
}

fn row(iface: &str, measured: f64, bad: f64) -> (String, f64, f64) {
    (iface.into(), measured, bad)
}

/// (start, cut_at_start, cut_at_end) per outage.
fn cuts(s: &DailySummary) -> Vec<(String, bool, bool)> {
    s.outages.iter().map(|o| (o.start.format("%m-%d %H:%M:%S").to_string(), o.cut_at_start, o.cut_at_end)).collect()
}

fn cut(start: &str, at_start: bool, at_end: bool) -> (String, bool, bool) {
    (start.into(), at_start, at_end)
}

#[test]
fn a_three_day_session_gives_three_files_with_the_availability_and_outages_of_each_day() {
    let data = tempfile::tempdir().unwrap();
    let dir = session(data.path(), "three", None);
    let todo = missing(data.path(), day(4));
    assert_eq!(todo.iter().map(|(_, d)| *d).collect::<Vec<_>>(), vec![day(3), day(2), day(1)], "newest day first");
    for (d, s) in &todo {
        assert!(build_and_write(d, *s).unwrap());
    }
    assert!(missing(data.path(), day(4)).is_empty());
    let list = read_all(&dir);
    assert_eq!((list.days.len(), list.newer, list.malformed), (3, 0, 0));
    let [d1, d2, d3] = [&list.days[0], &list.days[1], &list.days[2]];

    // 03-01: one hour, the 23:30 outage and the first half of the midnight outage.
    assert_eq!(totals(d1), vec![row("eth0", 3_600.0, 0.0), row("wlo1", 3_600.0, 120.0)]);
    assert_eq!(cuts(d1), vec![cut("03-01 23:30:00", false, false), cut("03-01 23:59:00", false, true)]);
    assert!(!d1.complete, "the first day of data");
    assert_eq!(d1.monitor_gaps_s, 23 * 3_600);

    // 03-02: a full day; the second half of the midnight outage is cut at its start.
    assert_eq!(totals(d2), vec![row("eth0", 86_400.0, 0.0), row("wlo1", 86_400.0, 180.0)]);
    assert_eq!(cuts(d2), vec![cut("03-02 00:00:00", true, false), cut("03-02 10:00:00", false, false)]);
    assert!(d2.complete);
    assert_eq!(d2.monitor_gaps_s, 0);
    assert_eq!(d2.worst_hours.iter().map(|h| (h.hour, h.bad_s)).collect::<Vec<_>>(), vec![(10, 120.0), (0, 60.0)]);
    assert_eq!(d2.outages[0].paths, vec!["wlo1".to_string()]);
    assert_eq!(d2.v, 2);
    assert!(d2.outages.iter().all(|o| o.canary.is_none()), "no readiness event: the canary health is unknown");

    // 03-03: the last hour, no outage.
    assert_eq!(totals(d3), vec![row("eth0", 3_600.0, 0.0), row("wlo1", 3_600.0, 0.0)]);
    assert!(d3.outages.is_empty());
    assert!(!d3.complete, "the last day of data");

    // A day with no data has no file.
    assert!(!build_and_write(&dir, day(5)).unwrap());
    assert!(!path(&dir, day(5)).exists());
}

#[test]
fn a_day_with_a_gap_is_not_complete() {
    let data = tempfile::tempdir().unwrap();
    // 03-02 12:00 to 12:10: no line.
    let dir = session(data.path(), "gap", Some((3_600 + 12 * 3_600, 600)));
    let s = build(&dir, day(2)).unwrap().unwrap();
    assert!(!s.complete);
    assert_eq!(s.monitor_gaps_s, 600);
    assert_eq!(totals(&s), vec![row("eth0", 85_800.0, 0.0), row("wlo1", 85_800.0, 180.0)], "unmeasured time is not good time");
}

#[test]
fn a_newer_summary_is_skipped_counted_and_never_rebuilt() {
    let data = tempfile::tempdir().unwrap();
    let dir = session(data.path(), "newer", None);
    for d in [day(1), day(2), day(3)] {
        build_and_write(&dir, d).unwrap();
    }
    let text = std::fs::read_to_string(path(&dir, day(2))).unwrap();
    assert!(text.contains("\"v\": 2"), "{text}");
    std::fs::write(path(&dir, day(2)), text.replacen("\"v\": 2", "\"v\": 3", 1)).unwrap();
    std::fs::write(path(&dir, day(1)), "{ broken").unwrap();
    let list = read_all(&dir);
    assert_eq!((list.days.len(), list.newer, list.malformed), (1, 1, 1));
    // The broken file is built again; the newer one is kept.
    assert_eq!(missing(data.path(), day(4)), vec![(dir.clone(), day(1))]);
}

/// Review r2 f1: the written file names how each incident counts. A Wi-Fi outage with the other
/// path fine is a network incident; a 30 s drop during our own speed test has an observer
/// attribution, so it is an observer incident, never a network outage. The pair fails if the
/// writer always writes `network` or if `IncidentKind::as_str` swaps the two names.
#[test]
fn the_written_file_names_the_kind_of_each_outage() {
    let data = tempfile::tempdir().unwrap();
    // 03-02 15:00 for 30 s, during our own speed test.
    let dir = session_with_load(data.path(), "kinds", None, Some((3_600 + 15 * 3_600, 30)));
    assert!(build_and_write(&dir, day(2)).unwrap());
    let list = read_all(&dir);
    let kinds: Vec<(String, String)> =
        list.days[0].outages.iter().map(|o| (o.start.format("%H:%M:%S").to_string(), o.kind.clone())).collect();
    let row = |t: &str, k: &str| (t.to_string(), k.to_string());
    assert_eq!(kinds, vec![row("00:00:00", "network"), row("10:00:00", "network"), row("15:00:00", "observer")]);
}

/// 03-02 10:00:00 is the start of the outage of [`BAD`] that has a host alert 10 s before it.
const OUTAGE_2: i64 = 3_600 + 36_000;

fn alert() -> EventKind {
    EventKind::HostAlert { alert: HostAlertKind::DriverReset, detail: "x".into(), iface: Some("wlo1".into()), cause: None }
}

/// The canary mark of each outage of 03-02 (the outage at 00:00 and the one at 10:00), as
/// (healthy, reason).
fn marks(s: &DailySummary) -> Vec<Option<(bool, Option<String>)>> {
    s.outages.iter().map(|o| o.canary.as_ref().map(|c| (c.healthy, c.reason.clone()))).collect()
}

/// Task 0435: the readiness of the run is written on day 1 and read on day 2; a host alert
/// inside the near window of one outage marks that outage only.
#[test]
fn an_outage_near_a_host_alert_is_not_healthy_and_a_quiet_one_is() {
    let data = tempfile::tempdir().unwrap();
    let events = [(0, EventKind::Readiness { level: StartReadiness::GoWithCaveats }), (OUTAGE_2 - 10, alert())];
    let dir = session_with_events(data.path(), "alert", &events);
    let s = build(&dir, day(2)).unwrap().unwrap();
    assert_eq!(s.trust.host_alerts, 1);
    let alert_mark = Some((false, Some("host_alert".to_string())));
    assert_eq!(marks(&s), vec![Some((true, None)), alert_mark.clone()]);
    // 31 s before the outage is outside the window.
    let events = [(0, EventKind::Readiness { level: StartReadiness::Go }), (OUTAGE_2 - 40, alert())];
    let dir = session_with_events(data.path(), "outside", &events);
    assert_eq!(marks(&build(&dir, day(2)).unwrap().unwrap()), vec![Some((true, None)), Some((true, None))]);
}

/// Task 0435: readiness `NO-GO` at the start marks every outage; no readiness event gives no mark
/// (unknown), and a host alert still marks the outage when the readiness is unknown.
#[test]
fn a_no_go_run_marks_every_outage_and_a_session_without_readiness_is_unknown() {
    let data = tempfile::tempdir().unwrap();
    let dir = session_with_events(data.path(), "nogo", &[(0, EventKind::Readiness { level: StartReadiness::NoGo })]);
    let s = build(&dir, day(2)).unwrap().unwrap();
    let no_go = Some((false, Some("readiness_no_go".to_string())));
    assert_eq!(marks(&s), vec![no_go.clone(), no_go]);
    let dir = session_with_events(data.path(), "old", &[(OUTAGE_2 - 10, alert())]);
    let s = build(&dir, day(2)).unwrap().unwrap();
    assert_eq!(marks(&s), vec![None, Some((false, Some("host_alert".to_string())))]);
}

/// Task 0435: a host stall that the live verdict showed at the start of an outage marks it.
#[test]
fn an_outage_in_a_host_stall_is_not_healthy() {
    let data = tempfile::tempdir().unwrap();
    let stall = |on| EventKind::VerdictChange { from: Verdict::AllOk, to: Verdict::WifiProblem, prev_duration_s: 1.0, host_stalled: on };
    let events = [(0, EventKind::Readiness { level: StartReadiness::Go }), (OUTAGE_2 - 100, stall(true)), (OUTAGE_2 + 60, stall(false))];
    let dir = session_with_events(data.path(), "stall", &events);
    let s = build(&dir, day(2)).unwrap().unwrap();
    assert_eq!(marks(&s), vec![Some((true, None)), Some((false, Some("host_stalled".to_string())))]);
}

/// Task 0435: a v1 file is built again (the version step), a v2 file is kept.
#[test]
fn a_v1_summary_is_built_again_and_a_v2_one_is_kept() {
    let data = tempfile::tempdir().unwrap();
    let dir = session(data.path(), "step", None);
    build_and_write(&dir, day(2)).unwrap();
    assert!(!missing(data.path(), day(4)).contains(&(dir.clone(), day(2))));
    let text = std::fs::read_to_string(path(&dir, day(2))).unwrap();
    std::fs::write(path(&dir, day(2)), text.replacen("\"v\": 2", "\"v\": 1", 1)).unwrap();
    assert!(missing(data.path(), day(4)).contains(&(dir, day(2))));
}
