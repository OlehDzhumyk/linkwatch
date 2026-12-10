//! Daily summaries (ADR 0013 D6): one UTC day of a session, read alone and analysed by the
//! existing analyzer, written as `<session>/daily/YYYYMMDD.json`. A summary formats the report
//! of that day: no rule of availability, outages or blame is made here.
//!
//! The day is read alone (no hour before it: coordinator 2026-12-09, owner question D10). The
//! report totals cover all the lines that were read, so an hour of the day before would go into
//! the availability of the day. Older days of the session are cut by the kept-data cut (`kept`,
//! ADR 0011): an outage that runs at midnight is `cut_at_end` on its first day and `cut_at_start`
//! on the next.
//!
//! The scheduler (`lw-run`, `daily_task`) runs [`build_and_write`] as one job of the heavy queue.

use crate::acc::Acc;
use crate::analyze::{BLIND_DATA_KEPT_FROM, Episode, Report, incident_spans};
use crate::by_time::ByTime;
use crate::cap::Capped;
use crate::daily_canary::DayFacts;
use crate::limits::DAILY_EDGE_SLACK_S;
use crate::model::daily_summary::{
    DAILY_OUTAGES_MAX, DAILY_SCHEMA_VERSION, DAILY_WORST_HOURS, DailyBlame, DailyHour, DailyOutage, DailyPath, DailyTrust,
};
use crate::model::{DailyRead, DailySummary, Envelope, IncidentOrigin, Stream};
use crate::{LoadOpts, SessionResult, store};
use chrono::{DateTime, Duration, NaiveDate, Timelike, Utc};
use std::path::{Path, PathBuf};

/// The folder of the daily summaries in a session folder.
pub use crate::model::daily_summary::DAILY_DIR;

/// A time span: start, end.
type Span = (DateTime<Utc>, DateTime<Utc>);

/// The file of the summary of `day` in the session folder `dir`.
pub fn path(dir: &Path, day: NaiveDate) -> PathBuf {
    crate::model::daily_summary::daily_file(dir, day)
}

/// One day read alone.
struct DayLoad {
    result: SessionResult,
    /// What the events say about the health of the canary (task 0435).
    facts: DayFacts,
}

/// Lines of `st` from the day file of `day` only.
fn day_lines(dir: &Path, st: Stream, day: NaiveDate) -> Capped {
    Capped::open(dir, st, None, Some(day))
}

/// Reads the lines of `day` (the day files of that day: the writer puts a line in the file of its
/// own UTC day) and analyses them. `None` when the day has no sample line.
fn load_day(dir: &Path, day: NaiveDate) -> anyhow::Result<Option<DayLoad>> {
    let opts = LoadOpts::default();
    let mut acc = Acc::from_day(dir, &opts, Some(day))?;
    let in_day = move |e: &Envelope| e.ts.date_naive() <= day;
    let (mut samples, mut events) = (day_lines(dir, Stream::Samples, day), day_lines(dir, Stream::Events, day));
    let (mut n_samples, mut facts) = (0u32, DayFacts::default());
    {
        let s = samples.by_ref().take_while(in_day).inspect(|_| n_samples += 1);
        let e = events.by_ref().take_while(in_day).inspect(|e| facts.push(e));
        ByTime::new(s, e).for_each(|env| acc.push(env));
    }
    if n_samples == 0 {
        return Ok(None);
    }
    for it in [&samples, &events] {
        acc.skipped += it.skipped();
        acc.newer += it.newer();
    }
    for st in Stream::ALL.into_iter().filter(|s| !matches!(s, Stream::Samples | Stream::Events)) {
        let mut it = day_lines(dir, st, day);
        it.by_ref().take_while(in_day).for_each(|env| acc.push(env));
        acc.skipped += it.skipped();
        acc.newer += it.newer();
    }
    Ok(Some(DayLoad { result: acc.result(&opts), facts }))
}

/// The summary of `day` of the session in `dir`; `None` when the day has no data (no file, ADR
/// 0013 D6 rule 5).
pub fn build(dir: &Path, day: NaiveDate) -> anyhow::Result<Option<DailySummary>> {
    let Some(DayLoad { result, mut facts }) = load_day(dir, day)? else { return Ok(None) };
    let r = &result.report;
    let start = day.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc();
    let span = (start, start + Duration::days(1));
    let monitor_gaps_s = gaps_s(&result, span);
    let days = data_days(dir);
    facts.add_earlier_readiness(dir, day, &days);
    let first = result.meta.as_ref().map_or(days.first() == Some(&day), |m| m.started.date_naive() >= day);
    let last = days.last().is_none_or(|d| *d <= day);
    let (outages, more) = outages(r, span, &facts);
    Ok(Some(DailySummary {
        v: DAILY_SCHEMA_VERSION,
        day,
        session: result.id.clone(),
        generator: env!("CARGO_PKG_VERSION").into(),
        complete: monitor_gaps_s == 0 && !first && !last,
        paths: paths(r),
        outages,
        outages_more: more,
        blame: blame(&r.episodes),
        worst_hours: worst_hours(&r.episodes, start),
        trust: DailyTrust { observer_trust: name(&r.observer_trust.level), host_alerts: facts.host_alert_count() },
        monitor_gaps_s,
        readiness: facts.readiness_at(span.1),
    }))
}

/// The days of the session that have sample or event lines, oldest first.
fn data_days(dir: &Path) -> Vec<NaiveDate> {
    let mut days: Vec<NaiveDate> = store::list_stream_files(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|f| matches!(f.stream, Stream::Samples | Stream::Events))
        .map(|f| f.day)
        .collect();
    days.sort_unstable();
    days.dedup();
    days
}

/// The snake_case name of a value as the report JSON writes it.
fn name<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v).ok().and_then(|j| j.as_str().map(str::to_string)).unwrap_or_default()
}

/// Per path, from the report totals (availability rule of stage `iface_report`).
fn paths(r: &Report) -> Vec<DailyPath> {
    r.ifaces
        .iter()
        .map(|i| {
            let bad_ticks = (i.ticks as f64 * (1.0 - i.availability_pct / 100.0)).round().max(0.0);
            DailyPath {
                iface: i.iface.clone(),
                measured_s: i.ticks as f64 * r.tick_s,
                bad_s: bad_ticks * r.tick_s,
                outages: i.episodes,
                longest_s: i.longest_s,
                no_link_s: Some(i.coverage.no_link_s as f64),
                no_result_s: Some(i.coverage.no_result_s as f64),
                observer_s: Some(i.coverage.observer_s as f64),
            }
        })
        .collect()
}

/// The end of an episode: its start plus its length.
fn end_of(e: &Episode) -> DateTime<Utc> {
    e.start + Duration::milliseconds((e.duration_s * 1000.0).round() as i64)
}

/// The incidents that start on the day (`analyze::incident_spans`, the one overlap rule), at most
/// [`DAILY_OUTAGES_MAX`], and how many more.
fn outages(r: &Report, (start, end): Span, facts: &DayFacts) -> (Vec<DailyOutage>, u32) {
    let near_end = end - Duration::milliseconds((2.0 * r.tick_s * 1000.0) as i64);
    let all: Vec<DailyOutage> = incident_spans(&r.episodes)
        .into_iter()
        .filter_map(|s| {
            let eps = &r.episodes[s.episodes.clone()];
            let named = &r.episodes[s.named_by];
            let from = eps.iter().map(|e| e.start).min()?;
            let to = eps.iter().map(|e| e.end.max(end_of(e))).max()?;
            let mut paths: Vec<String> = eps.iter().map(|e| e.iface.clone()).collect();
            paths.sort();
            paths.dedup();
            (from >= start && from < end).then(|| DailyOutage {
                start: from,
                end: to,
                kind: s.kind.as_str().into(),
                verdict: named.cause,
                attribution: name(&named.finding.attribution),
                confidence: name(&named.finding.confidence),
                paths,
                cut_at_start: eps.iter().any(|e| e.finding.blinded.iter().any(|b| b.msg.code == BLIND_DATA_KEPT_FROM)),
                cut_at_end: to >= near_end,
                canary: facts.mark(from, to, r.observer_trust.level),
                blinds: blinds(named),
            })
        })
        .collect();
    let more = all.len().saturating_sub(DAILY_OUTAGES_MAX) as u32;
    (all.into_iter().take(DAILY_OUTAGES_MAX).collect(), more)
}

/// The blinds of the episode that names an incident, by name, each once (task 0432): the masking
/// of `attribution` as the report has it, never made again here.
fn blinds(named: &Episode) -> Vec<String> {
    let _ = named; // RED stub (task 0432)
    Vec::new()
}

#[allow(dead_code)]
fn blinds_full(named: &Episode) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for b in &named.finding.blinded {
        let n = name(&b.by);
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// Bad path-seconds by the one attribution rules of `Episode`. A load-provoked episode (our own
/// speed test) is in none of the three.
fn blame(episodes: &[Episode]) -> DailyBlame {
    let mut b = DailyBlame::default();
    for e in episodes {
        if e.is_network_caused() {
            b.network_s += e.duration_s;
        } else if e.is_inconclusive() {
            b.inconclusive_s += e.duration_s;
        } else if e.origin == IncidentOrigin::Observer || e.finding.attribution.is_observer() {
            b.observer_s += e.duration_s;
        }
    }
    b
}

/// The UTC hours with the most bad path-seconds of non-observer episodes (the episodes that the
/// availability counts), most first.
fn worst_hours(episodes: &[Episode], day_start: DateTime<Utc>) -> Vec<DailyHour> {
    let mut by_hour = [0.0f64; 24];
    for e in episodes.iter().filter(|e| e.origin != IncidentOrigin::Observer) {
        let (mut t, stop) = (e.start.max(day_start), end_of(e).min(day_start + Duration::days(1)));
        while t < stop {
            let next_hour = (t + Duration::hours(1)).with_minute(0).and_then(|x| x.with_second(0)).and_then(|x| x.with_nanosecond(0));
            let upto = next_hour.unwrap_or(stop).min(stop);
            by_hour[t.hour() as usize] += (upto - t).num_milliseconds() as f64 / 1000.0;
            t = upto;
        }
    }
    let mut hours: Vec<DailyHour> =
        by_hour.iter().enumerate().filter(|(_, s)| **s > 0.0).map(|(h, s)| DailyHour { hour: h as u8, bad_s: *s }).collect();
    hours.sort_by(|a, b| b.bad_s.total_cmp(&a.bad_s).then(a.hour.cmp(&b.hour)));
    hours.truncate(DAILY_WORST_HOURS);
    hours
}

/// Seconds of the day with no data: the session gaps (the loader's gap rule), and the time before
/// the first and after the last line of the day.
fn gaps_s(res: &SessionResult, (start, end): Span) -> u64 {
    let r = &res.report;
    let tick = Duration::milliseconds((r.tick_s * 1000.0) as i64);
    let mut spans = res.gaps.clone();
    let slack = Duration::milliseconds((DAILY_EDGE_SLACK_S * 1000.0) as i64);
    if let Some(f) = r.from.filter(|f| *f - start > slack) {
        spans.push((start, f));
    }
    if let Some(t) = r.to.map(|t| t + tick).filter(|t| end - *t > slack) {
        spans.push((t, end));
    }
    let mut spans: Vec<_> = spans.into_iter().map(|(a, b)| (a.max(start), b.min(end))).filter(|(a, b)| b > a).collect();
    spans.sort();
    let (mut total, mut cur): (i64, Option<Span>) = (0, None);
    for (a, b) in spans {
        match cur {
            Some((ca, cb)) if a <= cb => cur = Some((ca, cb.max(b))),
            Some((ca, cb)) => {
                total += (cb - ca).num_milliseconds();
                cur = Some((a, b));
            }
            None => cur = Some((a, b)),
        }
    }
    total += cur.map_or(0, |(a, b)| (b - a).num_milliseconds());
    (total / 1000) as u64
}

/// Writes `s` into the session folder `dir` atomically (no half file after a crash).
pub fn write(dir: &Path, s: &DailySummary) -> std::io::Result<()> {
    std::fs::create_dir_all(dir.join(DAILY_DIR))?;
    let json = serde_json::to_vec_pretty(s).map_err(std::io::Error::other)?;
    store::write_atomic(&path(dir, s.day), &json)
}

/// Builds and writes the summary of `day`; `false` when the day has no data (no file).
pub fn build_and_write(dir: &Path, day: NaiveDate) -> anyhow::Result<bool> {
    match build(dir, day)? {
        Some(s) => {
            write(dir, &s)?;
            Ok(true)
        }
        None => Ok(false),
    }
}

/// The readable summaries of a session, oldest first, and the files that were skipped.
#[derive(Debug, Default)]
pub struct DailyList {
    pub days: Vec<DailySummary>,
    /// Files of a newer format version (skipped, ADR 0013 D6 rule 4).
    pub newer: u32,
    pub malformed: u32,
}

/// Reads every summary of the session in `dir`.
pub fn read_all(dir: &Path) -> DailyList {
    let mut out = DailyList::default();
    let Ok(rd) = std::fs::read_dir(dir.join(DAILY_DIR)) else { return out };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    for f in files {
        match std::fs::read(&f).map(|b| DailySummary::from_json(&b)) {
            Ok(DailyRead::Read(s)) => out.days.push(*s),
            Ok(DailyRead::Newer(_)) => out.newer += 1,
            Ok(DailyRead::Malformed) | Err(_) => out.malformed += 1,
        }
    }
    out
}

/// Whether `day` needs a (new) summary: none, a broken one, or an older `v`. A newer `v` is kept.
fn needs_build(dir: &Path, day: NaiveDate) -> bool {
    match std::fs::read(path(dir, day)) {
        Err(_) => true,
        Ok(b) => match DailySummary::from_json(&b) {
            DailyRead::Read(s) => s.v < DAILY_SCHEMA_VERSION,
            DailyRead::Newer(_) => false,
            DailyRead::Malformed => true,
        },
    }
}

/// Days before `today` of every session in `data_dir` that have day files and need a summary,
/// newest day first (ADR 0013 D6 rule 2). Reads directory entries and the small summary files.
pub fn missing(data_dir: &Path, today: NaiveDate) -> Vec<(PathBuf, NaiveDate)> {
    let mut out: Vec<(PathBuf, NaiveDate)> = store::read::sessions(data_dir)
        .into_iter()
        .flat_map(|(dir, _)| data_days(&dir).into_iter().filter(|d| *d < today).map(move |d| (dir.clone(), d)))
        .filter(|(dir, d)| needs_build(dir, *d))
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

#[cfg(test)]
#[path = "daily_tests.rs"]
mod tests;

/// Task 0470: a day path says why its time was not measured, from the coverage of the report.
#[cfg(test)]
mod coverage_tests {
    use super::*;
    use crate::analyze::{Coverage, IfaceReport};

    #[test]
    fn a_day_path_carries_the_reasons_of_its_unmeasured_time() {
        let coverage = Coverage { span_s: 100_800, measured_s: 86_400, no_link_s: 14_400, ..Default::default() };
        let iface = IfaceReport { iface: "eth0".into(), ticks: 86_400, availability_pct: 100.0, coverage, ..Default::default() };
        let r = Report { tick_s: 1.0, ifaces: vec![iface], ..Default::default() };
        let p = &paths(&r)[0];
        assert_eq!((p.measured_s, p.no_link_s, p.no_result_s, p.observer_s), (86_400.0, Some(14_400.0), Some(0.0), Some(0.0)));
    }
}
