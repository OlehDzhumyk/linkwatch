//! Task 0429: the statistics come from the daily summaries only, so they outlive the day files.

use super::*;
use crate::model::Verdict;
use crate::model::daily_summary::{DAILY_SCHEMA_VERSION, DailyBlame, DailyCanary, DailyHour, DailyOutage, DailyPath, DailyTrust};
use chrono::Utc;
use chrono::{Duration, TimeZone};
use std::path::{Path, PathBuf};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn outage(day: NaiveDate, secs: i64, canary: Option<DailyCanary>) -> DailyOutage {
    let start = Utc.from_utc_datetime(&day.and_hms_opt(10, 0, 0).unwrap());
    DailyOutage {
        start,
        end: start + Duration::seconds(secs),
        kind: "network".into(),
        verdict: Verdict::WifiProblem,
        attribution: "network".into(),
        confidence: "high".into(),
        paths: vec!["wlo1".into()],
        cut_at_start: false,
        cut_at_end: false,
        canary,
        blinds: Vec::new(),
    }
}

/// One full day of `wlo1` with `bad_s` bad seconds, and one outage of `bad_s` with `canary`.
fn summary(day: NaiveDate, bad_s: f64, canary: Option<DailyCanary>) -> DailySummary {
    DailySummary {
        v: DAILY_SCHEMA_VERSION,
        day,
        session: "s1".into(),
        generator: "test".into(),
        complete: true,
        paths: vec![DailyPath {
            iface: "wlo1".into(),
            measured_s: 86_400.0,
            bad_s,
            outages: 1,
            longest_s: bad_s,
            no_link_s: None,
            no_result_s: None,
            observer_s: None,
        }],
        outages: vec![outage(day, bad_s as i64, canary)],
        outages_more: 0,
        blame: DailyBlame { network_s: bad_s, ..Default::default() },
        worst_hours: vec![DailyHour { hour: 10, bad_s }],
        trust: DailyTrust::default(),
        monitor_gaps_s: 0,
        readiness: None,
    }
}

fn healthy() -> Option<DailyCanary> {
    Some(DailyCanary { healthy: true, reason: None })
}

/// A session dir with only `meta.json` and `daily/`: retention deleted every day file.
fn session_with(data: &Path, days: &[DailySummary]) {
    let dir = data.join("s1");
    std::fs::create_dir_all(&dir).unwrap();
    let meta = crate::store::synth::meta("s1", Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap());
    std::fs::write(dir.join(crate::store::META_FILE), serde_json::to_vec(&meta).unwrap()).unwrap();
    for s in days {
        crate::daily::write(&dir, s).unwrap();
    }
}

/// 70 days from 2026-01-01: January 864 s bad a day (99 %), February 1 728 s (98 %), March 0.
fn seventy_days() -> Vec<DailySummary> {
    (0..70)
        .map(|i| {
            let day = d(2026, 1, 1) + Duration::days(i);
            let bad = match day.format("%m").to_string().as_str() {
                "01" => 864.0,
                "02" => 1_728.0,
                _ => 0.0,
            };
            summary(day, bad, healthy())
        })
        .collect()
}

#[test]
fn seventy_summaries_without_day_files_give_a_month_and_its_change() {
    let data = tempfile::tempdir().unwrap();
    session_with(data.path(), &seventy_days());
    assert!(crate::store::list_stream_files(&data.path().join("s1")).unwrap().is_empty(), "no day file is left");
    let all = load(data.path());
    assert_eq!(all.days.len(), 70);
    let s = stats(&all, Period::Month, d(2026, 2, 28));
    assert_eq!((s.from, s.to, s.days.total, s.days.measured), (d(2026, 2, 1), d(2026, 2, 28), 28, 28));
    let wlo1 = &s.paths[0];
    assert_eq!(wlo1.iface, "wlo1");
    assert!((wlo1.availability_pct.unwrap() - 98.0).abs() < 1e-9, "{wlo1:?}");
    let change = s.change.expect("both months are measured");
    assert_eq!((change.prev_from, change.prev_to), (d(2026, 1, 1), d(2026, 1, 31)));
    let p = &change.paths[0];
    assert!((p.before_pct - 99.0).abs() < 1e-9 && (p.now_pct - 98.0).abs() < 1e-9, "{p:?}");
    assert_eq!((change.outages_before, change.outages_now), (31, 28));
    assert!((s.blame.network_s - 28.0 * 1_728.0).abs() < 1e-9);
}

#[test]
fn an_outage_with_a_canary_that_is_not_healthy_is_no_network_downtime() {
    let bad = Some(DailyCanary { healthy: false, reason: Some("host_alert".into()) });
    let days = vec![summary(d(2026, 3, 1), 300.0, healthy()), summary(d(2026, 3, 2), 600.0, bad), summary(d(2026, 3, 3), 60.0, None)];
    let s = stats(&Summaries { days, newer: 0, ..Default::default() }, Period::Week, d(2026, 3, 3));
    assert_eq!((s.blame.network_s, s.blame.canary_not_healthy_s, s.blame.canary_unknown_s), (300.0, 600.0, 60.0));
    let canaries: Vec<_> = s.outages.iter().map(|o| (o.canary.as_str(), o.canary_reason.as_deref())).collect();
    assert_eq!(canaries, vec![("unknown", None), ("not_healthy", Some("host_alert")), ("healthy", None)], "newest first");
}

#[test]
fn a_period_with_little_measured_time_has_no_change() {
    // A week with 2 measured days (docs/design/canary-mark-and-stats.md §4): no change line.
    let days: Vec<_> = (0..9).filter(|i| *i < 7 || *i == 8).map(|i| summary(d(2026, 3, 1) + Duration::days(i), 0.0, healthy())).collect();
    let s = stats(&Summaries { days: days.clone(), newer: 0, ..Default::default() }, Period::Week, d(2026, 3, 14));
    assert_eq!((s.days.measured, s.days.not_measured), (1, 6));
    assert_eq!(s.change, None, "not enough data");
    let s = stats(&Summaries { days, newer: 2, ..Default::default() }, Period::All, d(2026, 3, 9));
    assert_eq!((s.from, s.days.total, s.days.measured, s.newer_skipped), (d(2026, 3, 1), 9, 8, 2));
}

#[test]
fn the_digest_is_short_and_holds_numbers_of_the_stats_only() {
    let all = Summaries { days: seventy_days(), newer: 0, ..Default::default() };
    let s = stats(&all, Period::Month, d(2026, 2, 28));
    let en = digest::digest(&s, lw_core::verdict::text::Lang::En);
    assert!(en.body.len() <= digest::DIGEST_MAX_BYTES, "{}", en.body.len());
    assert!(en.body.contains("wlo1: available 98.00%") && en.body.contains("wlo1: was 99.00%, now 98.00%."), "{}", en.body);
    assert!(en.body.contains("Outages: 28 (Wi-Fi 28)."), "{}", en.body);
    let uk = digest::digest(&s, lw_core::verdict::text::Lang::Uk);
    assert!(uk.body.contains("wlo1: доступність 98.00%") && uk.body.contains("Обривів: 28"), "{}", uk.body);
    assert!(!uk.body.contains("http") && !en.body.contains("http"), "no web link");
}

/// Task 0487 (quality review should 2): a day with more outages than its summary lists
/// (`outages_more`) adds no seconds of the others, so the API and the digest say "at least".
#[test]
fn a_day_with_more_outages_than_listed_marks_network_downtime_as_a_lower_bound() {
    let mut busy = summary(d(2026, 3, 2), 600.0, healthy());
    busy.outages_more = 3;
    let days = vec![summary(d(2026, 3, 1), 300.0, healthy()), busy];
    let all = Summaries { days, newer: 0, ..Default::default() };
    let api = |s: &Stats| serde_json::to_value(s).unwrap()["blame"]["network_s_lower_bound"].clone();
    let s = stats(&all, Period::Week, d(2026, 3, 2));
    assert_eq!(s.blame.network_s, 900.0);
    assert_eq!(api(&s), serde_json::Value::Bool(true), "the API marks the sum");
    let en = digest::digest(&s, lw_core::verdict::text::Lang::En).body;
    assert!(en.contains("Network downtime: at least 900 s"), "{en}");
    let uk = digest::digest(&s, lw_core::verdict::text::Lang::Uk).body;
    assert!(uk.contains("Простій мережі: щонайменше 900 с"), "{uk}");

    let s = stats(&all, Period::Day, d(2026, 3, 1));
    assert_eq!(api(&s), serde_json::Value::Bool(false), "a day with every outage listed");
    let en = digest::digest(&s, lw_core::verdict::text::Lang::En).body;
    assert!(en.contains("Network downtime: 300 s.") && !en.contains("at least"), "{en}");
}

/// One sample line of `iface`: good, or with its LAN down when `bad`.
fn sample(iface: &str, role: crate::model::IfaceRole, bad: bool) -> crate::model::Record {
    use crate::model::{LinkState, PathState, Record};
    let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
    let s = serde_json::json!({
        "iface": iface, "role": role, "link": link, "net": {"ok": if bad { 0 } else { 3 }, "of": 3},
        "gw": {"ok": !bad}, "rx_delta": 0, "tx_delta": 0, "speedtest_active": false,
        "state": if bad { PathState::LanDown } else { PathState::Ok },
    });
    Record::Sample(serde_json::from_value(s).unwrap())
}

/// One day of 10 s lines of `wlo1` (Wi-Fi) and `eth0` (good) on 2026-03-02, with `n` Wi-Fi outages
/// of 120 s, one every 20 minutes from 00:10.
fn day_with_outages(data: &Path, n: i64) -> PathBuf {
    use crate::model::IfaceRole;
    const TICK: i64 = 10;
    let start = Utc.with_ymd_and_hms(2026, 3, 2, 0, 0, 0).unwrap();
    let mut meta = crate::store::synth::meta(&format!("n{n}"), start);
    meta.config = serde_json::json!({"intervals": {"probe_ms": TICK * 1000}});
    let mut s = crate::store::synth::SynthSession::create(data, &meta, start).unwrap();
    for second in (0..86_400).step_by(TICK as usize) {
        let bad = (0..n).any(|i| (600 + i * 1_200..600 + i * 1_200 + 120).contains(&second));
        s.write(start + Duration::seconds(second), vec![sample("wlo1", IfaceRole::Wifi, bad), sample("eth0", IfaceRole::Ethernet, false)]);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    dir
}

/// Review f5: the daily build lists at most 50 outages. A day of 50 outages lists all of them and
/// the sum is exact; a day of 51 has one more than listed, so the sum is a lower bound.
#[test]
fn a_built_day_of_51_outages_marks_the_sum_as_a_lower_bound_and_50_does_not() {
    let data = tempfile::tempdir().unwrap();
    for (n, listed, more, bound) in [(50, 50, 0, false), (51, 50, 1, true)] {
        let dir = day_with_outages(data.path(), n);
        let day = crate::daily::build(&dir, d(2026, 3, 2)).unwrap().expect("a day with lines");
        assert_eq!((day.outages.len(), day.outages_more), (listed, more), "{n} outages");
        let s = stats(&Summaries { days: vec![day], newer: 0, ..Default::default() }, Period::Day, d(2026, 3, 2));
        assert_eq!(s.blame.network_s_lower_bound, bound, "{n} outages");
    }
}

/// Task 0522: a session dir `name` with one good Wi-Fi line at each of `at`. `stats` reads only
/// the stream file names, so `finish` (which closes the writer) does not matter: the files of the
/// last day are the ones of a running service.
fn open_session(data: &Path, name: &str, at: &[chrono::DateTime<Utc>]) {
    let meta = crate::store::synth::meta(name, at[0]);
    let mut s = crate::store::synth::SynthSession::create(data, &meta, at[0]).unwrap();
    for t in at {
        s.write(*t, vec![sample("wlo1", crate::model::IfaceRole::Wifi, false)]);
    }
    s.finish().unwrap();
}

/// The `days` object of the API for `period` ending on `end`, at `now`.
fn days_json(data: &Path, now: chrono::DateTime<Utc>, period: Period, end: NaiveDate) -> serde_json::Value {
    serde_json::to_value(stats(&load_at(data, now), period, end).days).unwrap()
}

/// Case, minutes after midnight, lines on disk, days with a summary, period and its end, and the
/// days wanted: measured, not measured, today.
type EarlyCase<'a> = (&'a str, i64, &'a [chrono::DateTime<Utc>], &'a [NaiveDate], Period, NaiveDate, [u32; 3]);

/// Task 0599: the summary of a day comes about 10 minutes after the day ends. Until 30 minutes the
/// day is not `not_measured`; a day with no lines is, at once.
#[test]
fn yesterday_waits_for_its_summary_just_after_midnight() {
    let (mar1, mar2, mar3) = (d(2026, 3, 1), d(2026, 3, 2), d(2026, 3, 3));
    let midnight = Utc.with_ymd_and_hms(2026, 3, 3, 0, 0, 0).unwrap();
    // The service ran on March 1 and 2, went on into March 3, or was off on March 2.
    let on = [midnight - Duration::hours(30), midnight - Duration::hours(4), midnight];
    let off = [midnight - Duration::hours(30), midnight];
    let rows: [EarlyCase; 13] = [
        ("yesterday, 0 min", 0, &on, &[mar1], Period::Day, mar2, [0, 0, 0]),
        ("yesterday, 9 min", 9, &on, &[mar1], Period::Day, mar2, [0, 0, 0]),
        ("yesterday, 10 min: the build starts", 10, &on, &[mar1], Period::Day, mar2, [0, 0, 0]),
        ("yesterday, 11 min: the build runs", 11, &on, &[mar1], Period::Day, mar2, [0, 0, 0]),
        ("yesterday, 29 min", 29, &on, &[mar1], Period::Day, mar2, [0, 0, 0]),
        ("yesterday, 30 min: no summary came", 30, &on, &[mar1], Period::Day, mar2, [0, 1, 0]),
        ("yesterday, 60 min", 60, &on, &[mar1], Period::Day, mar2, [0, 1, 0]),
        ("yesterday with a summary, 11 min", 11, &on, &[mar1, mar2], Period::Day, mar2, [1, 0, 0]),
        ("the service was off yesterday", 9, &off, &[mar1], Period::Day, mar2, [0, 1, 0]),
        ("the day before yesterday has no summary", 9, &on, &[], Period::Day, mar1, [0, 1, 0]),
        ("today, 9 min", 9, &on, &[mar1], Period::Day, mar3, [0, 0, 1]),
        ("today, 60 min", 60, &on, &[mar1], Period::Day, mar3, [0, 0, 1]),
        // 7 days: 4 without data, March 1 measured, March 2 waits, today.
        ("the week that ends today, 9 min", 9, &on, &[mar1], Period::Week, mar3, [1, 4, 1]),
    ];
    for (case, minutes, lines, summaries, period, end, [measured, not_measured, today]) in rows {
        let data = tempfile::tempdir().unwrap();
        open_session(data.path(), "s1", lines);
        for day in summaries {
            crate::daily::write(&data.path().join("s1"), &summary(*day, 0.0, healthy())).unwrap();
        }
        let got = days_json(data.path(), midnight + Duration::minutes(minutes), period, end);
        let total = if period == Period::Day { 1 } else { 7 };
        let want = serde_json::json!({"total": total, "measured": measured, "incomplete": 0, "not_measured": not_measured, "today": today});
        assert_eq!(got, want, "{case}");
    }
}

/// Task 0522 (decision a): today has no summary until its UTC day ends. When a session writes
/// lines today, today is the third class "today, in progress": in `total`, not `measured`, and
/// never `not_measured`. A day that ended with no data stays `not_measured`.
#[test]
fn today_with_lines_and_no_summary_is_in_progress_not_not_measured() {
    use serde_json::json;
    let at = |day: u32, h: u32| Utc.with_ymd_and_hms(2026, 3, day, h, 0, 0).unwrap();
    let today = d(2026, 3, 3);
    // (name, line times, period, end, summaries of earlier days, expected days)
    let cases = [
        (
            "service started today",
            vec![at(3, 9)],
            Period::Day,
            today,
            0,
            json!({"total": 1, "measured": 0, "incomplete": 0, "not_measured": 0, "today": 1}),
        ),
        (
            "session of yesterday, still open",
            vec![at(2, 20), at(3, 1)],
            Period::Week,
            today,
            1,
            json!({"total": 7, "measured": 1, "incomplete": 0, "not_measured": 5, "today": 1}),
        ),
        (
            "no line today",
            vec![at(2, 20)],
            Period::Day,
            today,
            0,
            json!({"total": 1, "measured": 0, "incomplete": 0, "not_measured": 1, "today": 0}),
        ),
        (
            "week ending today",
            vec![at(3, 9)],
            Period::Week,
            today,
            0,
            json!({"total": 7, "measured": 0, "incomplete": 0, "not_measured": 6, "today": 1}),
        ),
        (
            "month ending today",
            vec![at(3, 9)],
            Period::Month,
            today,
            0,
            json!({"total": 3, "measured": 0, "incomplete": 0, "not_measured": 2, "today": 1}),
        ),
        (
            "period that ends yesterday",
            vec![at(3, 9)],
            Period::Day,
            d(2026, 3, 2),
            0,
            json!({"total": 1, "measured": 0, "incomplete": 0, "not_measured": 1, "today": 0}),
        ),
    ];
    for (name, lines, period, end, summaries, want) in cases {
        let data = tempfile::tempdir().unwrap();
        open_session(data.path(), "s1", &lines);
        if summaries > 0 {
            crate::daily::write(&data.path().join("s1"), &summary(d(2026, 3, 2), 0.0, healthy())).unwrap();
        }
        let got = days_json(data.path(), at(3, 12), period, end);
        assert_eq!(got["today"], want["today"], "{name}: {got}");
        assert_eq!(got, want, "{name}");
    }
}

/// A summary of today (a late build) wins: the day is measured, not in progress.
#[test]
fn a_day_with_a_summary_is_measured_even_when_it_is_the_clock_day() {
    let all = Summaries { days: vec![summary(d(2026, 3, 3), 0.0, healthy())], newer: 0, in_progress: Some(d(2026, 3, 3)), waiting: None };
    let s = stats(&all, Period::Day, d(2026, 3, 3));
    assert_eq!((s.days.total, s.days.measured, s.days.not_measured, s.days.today), (1, 1, 0, 0));
}

/// The end of the default view, as the web route takes it.
fn default_end_of(all: &Summaries, period: Period) -> Option<NaiveDate> {
    all.default_end(period)
}

fn running(days: &[NaiveDate], today: Option<NaiveDate>) -> Summaries {
    Summaries { days: days.iter().map(|day| summary(*day, 60.0, healthy())).collect(), newer: 0, in_progress: today, waiting: None }
}

/// Task 0522 r3 (review f1): the default end is today only when the period that ends today still
/// holds the last summary day; else the last summary day. So every period of the UI shows real
/// numbers by default while today is in progress.
#[test]
fn the_default_end_is_today_only_when_that_period_still_holds_the_last_summary_day() {
    let (feb28, mar1, mar2, mar3) = (d(2026, 2, 28), d(2026, 3, 1), d(2026, 3, 2), d(2026, 3, 3));
    // (name, summary days, day in progress, period, expected end)
    let cases = [
        ("day 2, Day: the last full day", vec![mar2], Some(mar3), Period::Day, Some(mar2)),
        ("day 2, Week: today", vec![mar2], Some(mar3), Period::Week, Some(mar3)),
        ("day 2 of the month, Month: today", vec![mar1], Some(mar2), Period::Month, Some(mar2)),
        ("1st of the month, Month: the last month", vec![feb28], Some(mar1), Period::Month, Some(feb28)),
        ("last summary 7 days ago, Week: last day", vec![d(2026, 2, 24)], Some(mar3), Period::Week, Some(d(2026, 2, 24))),
        ("last summary 6 days ago, Week: today", vec![d(2026, 2, 25)], Some(mar3), Period::Week, Some(mar3)),
        ("All: today", vec![mar2], Some(mar3), Period::All, Some(mar3)),
        ("no line today: last day", vec![mar2], None, Period::Day, Some(mar2)),
        ("no summary yet: today", vec![], Some(mar3), Period::Day, Some(mar3)),
        ("nothing", vec![], None, Period::Week, None),
    ];
    for (name, days, today, period, want) in cases {
        assert_eq!(default_end_of(&running(&days, today), period), want, "{name}");
    }
}

/// The first of the month with today in progress: the Month view shows the last month with its numbers.
#[test]
fn month_on_the_first_shows_the_last_month_by_default() {
    let days: Vec<_> = (1..=28).map(|n| d(2026, 2, n)).collect();
    let all = running(&days, Some(d(2026, 3, 1)));
    let s = stats(&all, Period::Month, default_end_of(&all, Period::Month).unwrap());
    assert_eq!((s.from, s.to, s.days.total, s.days.measured, s.days.today), (d(2026, 2, 1), d(2026, 2, 28), 28, 28, 0));
    assert!(!s.paths.is_empty(), "real numbers, not an empty today");
}

/// Task 0522 r3 (review f2): the day in progress has no numbers, so it is left out of the change:
/// a steady 1 outage a day shows the same count on both sides, with or without today in progress.
#[test]
fn the_day_in_progress_does_not_bias_the_change_against_the_previous_period() {
    let days: Vec<_> = (1..=20).map(|n| d(2026, 3, n)).collect();
    let steady = |all: &Summaries, end| stats(all, Period::Week, end).change.expect("both periods are measured");
    let without = steady(&running(&days, None), d(2026, 3, 20));
    assert_eq!((without.outages_before, without.outages_now), (7, 7));
    let with = steady(&running(&days, Some(d(2026, 3, 21))), d(2026, 3, 21));
    assert_eq!(with.outages_before, with.outages_now, "today in progress must not look better: {with:?}");
    assert_eq!(with.prev_to + Duration::days(1), d(2026, 3, 15), "the previous period ends the day before the days compared");
    let p = &with.paths[0];
    assert!((p.before_pct - p.now_pct).abs() < 1e-9, "{p:?}");
}

/// Task 0599: just after midnight neither today nor yesterday has a summary. Both are left out of
/// the change, so a steady 1 outage a day shows the same count on both sides.
#[test]
fn a_day_that_waits_for_its_summary_does_not_bias_the_change() {
    let days: Vec<_> = (1..=20).map(|n| d(2026, 3, n)).collect();
    let waits = |today| Summaries { waiting: Some(d(2026, 3, 21)), ..running(&days, today) };
    let all = waits(Some(d(2026, 3, 22)));
    // Review r1 f6: the service stopped before midnight, so today has no lines and is not in progress.
    let stopped = waits(None);
    for (name, all, end) in
        [("yesterday", &all, d(2026, 3, 21)), ("today", &all, d(2026, 3, 22)), ("today with no lines", &stopped, d(2026, 3, 22))]
    {
        let c = stats(all, Period::Week, end).change.expect("both periods are measured");
        assert_eq!(c.outages_before, c.outages_now, "{name}: {c:?}");
    }
    assert_eq!(stats(&all, Period::Day, d(2026, 3, 21)).change, None, "a day with no numbers has no change");
}
