//! Task 0461: the readiness of the run that holds a time.

use super::*;
use chrono::{Duration, TimeZone};

fn t(s: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap() + Duration::seconds(s)
}

fn env(s: i64, kind: EventKind) -> Envelope {
    Envelope { v: crate::model::SCHEMA_VERSION, run: String::new(), seq: s.unsigned_abs(), ts: t(s), mono_ns: 0, rec: Record::Event(kind) }
}

fn start(s: i64) -> Envelope {
    env(s, EventKind::Start { version: "x".into(), gap_s: None, boot_id: String::new(), prev_boot_id: None })
}

fn level(s: i64, level: StartReadiness) -> Envelope {
    env(s, EventKind::Readiness { level })
}

fn runs(lines: &[Envelope]) -> Runs {
    let mut r = Runs::default();
    lines.iter().for_each(|e| r.push(e));
    r
}

/// The hard cases of the brief, one row each: (case, lines, time asked, level).
#[test]
fn the_level_belongs_to_the_run_that_holds_the_time() {
    use StartReadiness::{Go, NoGo};
    let two_runs = [start(0), level(5, Go), start(1_000), level(1_004, NoGo)];
    let rows: [(&str, &[Envelope], i64, Option<StartReadiness>); 9] = [
        ("restart: an outage between the two runs gets the first", &two_runs, 500, Some(Go)),
        ("restart: an outage after the second readiness gets the second", &two_runs, 2_000, Some(NoGo)),
        ("restart: after the second start, before its readiness: unknown", &two_runs, 1_002, None),
        ("an outage before the first readiness event: unknown", &two_runs, 3, None),
        ("an outage before the first start: unknown", &two_runs, -10, None),
        (
            "an old run with no readiness, then an upgrade: the old run stays unknown",
            &[start(0), start(1_000), level(1_004, Go)],
            500,
            None,
        ),
        (
            "a run with no readiness after a GO run: unknown, not the GO of the run before",
            &[start(0), level(5, Go), start(1_000)],
            2_000,
            None,
        ),
        ("a repeat of the check in one run: the newer level from its time on", &[start(0), level(5, NoGo), level(300, Go)], 400, Some(Go)),
        ("the same repeat: the first level before it", &[start(0), level(5, NoGo), level(300, Go)], 200, Some(NoGo)),
    ];
    for (case, lines, at, want) in rows {
        assert_eq!(runs(lines).at(t(at)), want, "{case}");
    }
}

/// Review 0435 r2 f6: when the start of the run was deleted, the level that an earlier daily
/// summary carries holds until the next start; nothing carried is unknown.
#[test]
fn the_carried_level_holds_only_before_the_first_start_read() {
    let mut r = runs(&[start(1_000)]);
    assert_eq!(r.at(t(500)), None, "nothing carried");
    r.prior = Some(StartReadiness::Go);
    assert_eq!(r.at(t(500)), Some(StartReadiness::Go));
    assert_eq!(r.at(t(1_500)), None, "a new run without its own readiness");
    r.prepend(vec![(t(-10), Mark::Start)]);
    assert_eq!(r.at(t(500)), None, "a start read in an earlier day ends the carried level");
}

/// A session folder: a good Wi-Fi sample every 10 s for 10 min from `t(0)`, and the `events`.
fn folder(data: &std::path::Path, name: &str, events: &[Envelope]) -> std::path::PathBuf {
    use crate::model::{IfaceRole, LinkState, PathState};
    use crate::store::synth::{self, SynthSession};
    let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
    let sample = serde_json::json!({
        "iface": "wlo1", "role": IfaceRole::Wifi, "link": link, "net": {"ok": 3, "of": 3},
        "gw": {"ok": true}, "rx_delta": 0, "tx_delta": 0, "speedtest_active": false, "state": PathState::Ok,
    });
    let mut lines: Vec<(DateTime<Utc>, Record)> = events.iter().map(|e| (e.ts, e.rec.clone())).collect();
    lines.extend((1..60).map(|k| (t(k * 10), Record::Sample(serde_json::from_value(sample.clone()).unwrap()))));
    lines.sort_by_key(|l| l.0);
    let mut s = SynthSession::create(data, &synth::meta(name, t(0)), t(0)).unwrap();
    for (ts, rec) in lines {
        s.write(ts, vec![rec]);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    dir
}

/// Task 0461 item 4 (brief Rejects): the loader fills `Report.readiness` from the stored events.
/// No event is unknown, never GO; a NO-GO run anywhere in the report is NO-GO.
#[test]
fn the_loaded_report_carries_the_readiness_of_its_runs() {
    use StartReadiness::{Go, GoWithCaveats, NoGo, Other};
    let data = tempfile::tempdir().unwrap();
    let rows: [(&str, Vec<Envelope>, Option<StartReadiness>); 7] = [
        ("a NO-GO event", vec![start(0), level(5, NoGo)], Some(NoGo)),
        ("no readiness event: unknown", vec![start(0)], None),
        ("a GO event", vec![start(0), level(5, Go)], Some(Go)),
        ("a restart: GO, then NO-GO", vec![start(0), level(5, Go), start(300), level(304, NoGo)], Some(NoGo)),
        ("a restart: NO-GO, then GO", vec![start(0), level(5, NoGo), start(300), level(304, Go)], Some(NoGo)),
        ("a restart with no readiness after a GO run: unknown", vec![start(0), level(5, GoWithCaveats), start(300)], None),
        ("a level of a newer version after GO: that level, never GO", vec![start(0), level(5, Go), level(9, Other)], Some(Other)),
    ];
    for (n, (case, events, want)) in rows.into_iter().enumerate() {
        let dir = folder(data.path(), &format!("s{n}"), &events);
        let got = crate::load(&dir, &crate::LoadOpts::default()).unwrap().report.readiness;
        assert_eq!(got, want, "{case}");
    }
}
