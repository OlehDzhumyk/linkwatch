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

/// Task 0219 r3 f1: a `vpn_down` or `ac_power_back` event 10 s before an outage is no canary fact
/// (part a records them only); the outage stays healthy. The alert still counts in the trust line.
#[test]
fn a_vpn_or_power_alert_does_not_mark_an_outage() {
    let data = tempfile::tempdir().unwrap();
    for kind in [HostAlertKind::VpnDown, HostAlertKind::AcPowerBack] {
        let host = EventKind::host_alert(kind, "x", None);
        let events = [(0, EventKind::Readiness { level: StartReadiness::Go }), (OUTAGE_2 - 10, host)];
        let dir = session_with_events(data.path(), kind.as_str(), &events);
        let s = build(&dir, day(2)).unwrap().unwrap();
        assert_eq!(marks(&s), vec![Some((true, None)), Some((true, None))], "{}", kind.as_str());
        assert_eq!(s.trust.host_alerts, 1, "{}: the alert is still counted", kind.as_str());
    }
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

/// A session of `last_day` days of March 2026 with few lines: a good sample of each day at 00:00,
/// ten minutes of lines around each outage start (bad for 120 s from it), and the `events`. The
/// readiness tests need many days; the 10 s lines of [`session`] would take minutes.
fn sparse_session(data: &Path, name: &str, last_day: u32, outages: &[DateTime<Utc>], events: &[(DateTime<Utc>, EventKind)]) -> PathBuf {
    let start = Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap();
    let mut meta = synth::meta(name, start);
    meta.config = serde_json::json!({"intervals": {"probe_ms": TICK * 1000}});
    let mut lines: Vec<(DateTime<Utc>, Vec<Record>)> = vec![];
    let both = |bad: bool| vec![sample("wlo1", IfaceRole::Wifi, bad), sample("eth0", IfaceRole::Ethernet, false)];
    for d in 0..i64::from(last_day) {
        lines.push((start + Duration::days(d), both(false)));
    }
    for at in outages {
        for k in -30..=30 {
            lines.push((*at + Duration::seconds(k * TICK), both((0..12).contains(&k))));
        }
    }
    lines.extend(events.iter().map(|(ts, e)| (*ts, vec![Record::Event(e.clone())])));
    lines.sort_by_key(|l| l.0);
    let mut s = SynthSession::create(data, &meta, start).unwrap();
    for (ts, recs) in lines {
        s.write(ts, recs);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    dir
}

/// 10:00:00 UTC of March `d`.
fn ten(d: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, d, 10, 0, 0).unwrap()
}

fn readiness(level: StartReadiness) -> EventKind {
    EventKind::Readiness { level }
}

/// Review r1 f2: the readiness of a run is written once, at its start; an outage on day 20 of a run
/// that started on day 1 uses it (no limit of days).
#[test]
fn a_run_that_started_on_day_1_gives_its_readiness_to_an_outage_on_day_20() {
    let data = tempfile::tempdir().unwrap();
    let at = |d, h| Utc.with_ymd_and_hms(2026, 3, d, h, 0, 0).unwrap();
    let dir = sparse_session(data.path(), "long", 20, &[ten(20)], &[(at(1, 1), readiness(StartReadiness::Go))]);
    assert_eq!(marks(&build(&dir, day(20)).unwrap().unwrap()), vec![Some((true, None))]);
}

/// Review r1 f2: a restart within 12 h continues the session; its new readiness holds for the
/// outages after it, the older one before it.
#[test]
fn a_restart_that_writes_a_new_readiness_changes_the_mark_after_it() {
    let data = tempfile::tempdir().unwrap();
    let at = |d, h| Utc.with_ymd_and_hms(2026, 3, d, h, 0, 0).unwrap();
    let events = [(at(1, 1), readiness(StartReadiness::Go)), (at(5, 3), readiness(StartReadiness::NoGo))];
    let dir = sparse_session(data.path(), "restart", 6, &[ten(4), ten(5), ten(6)], &events);
    let no_go = Some((false, Some("readiness_no_go".to_string())));
    let of = |d| marks(&build(&dir, day(d)).unwrap().unwrap());
    assert_eq!((of(4), of(5), of(6)), (vec![Some((true, None))], vec![no_go.clone()], vec![no_go]));
}

/// Review r1 f2: a session that never wrote a readiness event has no mark, however many days it has.
#[test]
fn a_session_with_no_readiness_event_stays_unknown() {
    let data = tempfile::tempdir().unwrap();
    let dir = sparse_session(data.path(), "none", 20, &[ten(20)], &[]);
    assert_eq!(marks(&build(&dir, day(20)).unwrap().unwrap()), vec![None]);
}

/// Review r1 f2: the days of one session are built newest first; the first build reads the older
/// days, the next builds carry the readiness forward and read no older day again (no D x D reads).
/// The proof: the event files of the first days are gone after the first build, the marks stay.
#[test]
fn building_older_days_after_the_newest_one_reads_no_older_day_again() {
    let data = tempfile::tempdir().unwrap();
    let at = |d, h| Utc.with_ymd_and_hms(2026, 3, d, h, 0, 0).unwrap();
    let dir = sparse_session(data.path(), "carry", 20, &[ten(20), ten(19)], &[(at(1, 1), readiness(StartReadiness::Go))]);
    assert_eq!(marks(&build(&dir, day(20)).unwrap().unwrap()), vec![Some((true, None))]);
    for f in store::list_stream_files(&dir).unwrap().into_iter().filter(|f| f.stream == Stream::Events && f.day < day(19)) {
        std::fs::remove_file(f.path).unwrap();
    }
    assert_eq!(marks(&build(&dir, day(19)).unwrap().unwrap()), vec![Some((true, None))]);
}

fn start_event() -> EventKind {
    EventKind::Start { version: "x".into(), gap_s: None, boot_id: String::new(), prev_boot_id: None }
}

/// Review 0435 r2 f6: a run longer than the retention age. The daily summary of day 19 carries the
/// readiness of the run; retention deletes days 1 to 19; a new process (no memo) builds day 20 with
/// that readiness, never "unknown" from history and never "healthy" without it.
#[test]
fn a_day_built_after_retention_deleted_the_start_of_the_run_uses_the_carried_readiness() {
    let data = tempfile::tempdir().unwrap();
    let at = |d, h, s| Utc.with_ymd_and_hms(2026, 3, d, h, 0, s).unwrap();
    let events = [(at(1, 1, 0), start_event()), (at(1, 1, 5), readiness(StartReadiness::Go))];
    let dir = sparse_session(data.path(), "lost", 20, &[ten(20)], &events);
    build_and_write(&dir, day(19)).unwrap();
    assert_eq!(read_all(&dir).days[0].readiness, Some(StartReadiness::Go), "day 19 carries the readiness");
    for f in store::list_stream_files(&dir).unwrap().into_iter().filter(|f| f.day < day(20)) {
        std::fs::remove_file(f.path).unwrap();
    }
    crate::daily_canary::forget(&dir);
    assert_eq!(marks(&build(&dir, day(20)).unwrap().unwrap()), vec![Some((true, None))]);
    // The same loss with no summary to carry it: unknown.
    std::fs::remove_file(path(&dir, day(19))).unwrap();
    crate::daily_canary::forget(&dir);
    assert_eq!(marks(&build(&dir, day(20)).unwrap().unwrap()), vec![None]);
}

/// Task 0461: a run that started without a readiness event after a GO run (a check that did not
/// end) gives "unknown", not the GO of the run before.
#[test]
fn a_restart_without_readiness_does_not_take_the_level_of_the_run_before() {
    let data = tempfile::tempdir().unwrap();
    let at = |d, h| Utc.with_ymd_and_hms(2026, 3, d, h, 0, 0).unwrap();
    let events = [(at(1, 1), start_event()), (at(1, 1), readiness(StartReadiness::Go)), (at(3, 3), start_event())];
    let dir = sparse_session(data.path(), "restart_none", 4, &[ten(2), ten(3)], &events);
    let of = |d| marks(&build(&dir, day(d)).unwrap().unwrap());
    assert_eq!((of(2), of(3)), (vec![Some((true, None))], vec![None]));
}

/// Task 0481 f5 (0461 r1 f5): the summary of the day before the first day with data is missing
/// (its build failed, then retention deleted the days). An older summary holds the level of an
/// earlier run (GO); a later run started on day 10 without a level. The outage of day 20 is
/// unknown, never "healthy" with the GO of the run before.
#[test]
fn a_missing_summary_before_the_first_day_does_not_carry_an_older_run() {
    let data = tempfile::tempdir().unwrap();
    let at = |d, h, s| Utc.with_ymd_and_hms(2026, 3, d, h, 0, s).unwrap();
    let events = [(at(1, 1, 0), start_event()), (at(1, 1, 5), readiness(StartReadiness::Go)), (at(10, 1, 0), start_event())];
    let dir = sparse_session(data.path(), "gap", 20, &[ten(20)], &events);
    build_and_write(&dir, day(5)).unwrap();
    assert_eq!(read_all(&dir).days[0].readiness, Some(StartReadiness::Go), "day 5 carries the GO of the first run");
    for f in store::list_stream_files(&dir).unwrap().into_iter().filter(|f| f.day < day(20)) {
        std::fs::remove_file(f.path).unwrap();
    }
    crate::daily_canary::forget(&dir);
    assert_eq!(marks(&build(&dir, day(20)).unwrap().unwrap()), vec![None]);
}

/// Task 0432: an incident keeps the blinds of the episode that names it, by name and each once
/// (the busy channel blinds the router and the line: one name); an incident without a blind has
/// none, so the file has no `blinds` key for it.
#[test]
fn an_outage_keeps_the_blinds_of_the_episode_that_names_it() {
    use crate::analyze::attribution::{Attribution, Blind, BlindCause, Element, Finding};
    let ep = |start: DateTime<Utc>, blinds: &[(Element, BlindCause)]| {
        let mut finding = Finding::network();
        finding.attribution = if blinds.is_empty() { Attribution::Network } else { Attribution::Inconclusive };
        finding.blinded = blinds.iter().map(|(element, by)| Blind { element: *element, by: *by, msg: Default::default() }).collect();
        Episode {
            iface: "wlo1".into(),
            role: IfaceRole::Wifi,
            start,
            end: start + Duration::seconds(60),
            duration_s: 60.0,
            ticks: 60,
            state: PathState::LanDown,
            onset_state: PathState::LanDown,
            cause: Verdict::WifiProblem,
            origin: IncidentOrigin::default(),
            band: None,
            speedtest_active: false,
            context: vec![],
            context_msg: vec![],
            finding,
            one_path: false,
            part_proven: false,
        }
    };
    let at = |h| Utc.with_ymd_and_hms(2026, 3, 2, h, 0, 0).unwrap();
    let busy = [(Element::Router, BlindCause::BusyChannel), (Element::Line, BlindCause::BusyChannel)];
    let r = Report { tick_s: 1.0, episodes: vec![ep(at(8), &busy), ep(at(12), &[])], ..Default::default() };
    let start = at(0);
    let (outages, _) = outages(&r, (start, start + Duration::days(1)), &crate::daily_canary::DayFacts::default());
    let got: Vec<(String, Vec<String>)> = outages.iter().map(|o| (o.attribution.clone(), o.blinds.clone())).collect();
    assert_eq!(got, vec![("inconclusive".into(), vec!["busy_channel".into()]), ("network".into(), vec![])]);
    let json = serde_json::to_string(&outages[1]).unwrap();
    assert!(!json.contains("blinds"), "{json}");
}
