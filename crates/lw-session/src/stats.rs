//! The statistics view (task 0429, docs/design/canary-mark-and-stats.md §2): one function adds the
//! numbers of the daily summaries (ADR 0013 D6) of a period. It sums seconds and counts rows; it
//! never classifies again. The web, the digest and the tests call [`stats`].
//!
//! Network downtime is only the time of `network` outages with a healthy canary (task 0435): an
//! outage with a canary that is not healthy, or of unknown health, is shown with its mark and
//! never counted as network downtime (unknown, never good).
//!
//! Today (task 0522): the summary of a UTC day exists only after the day ends. A day of the period
//! that has lines on disk and no summary, and is the clock day, is "today, in progress": a third
//! class beside measured and not measured. A live summary of today is not made (owner decision).
//!
//! Yesterday just after midnight (task 0599): its summary is built some minutes after the day ends.
//! Until [`STATS_SUMMARY_WAIT_MIN`] such a day waits: it is in `total`, but it is not "not
//! measured", and the change leaves it out as it leaves out today.

use crate::model::DailySummary;
use crate::model::daily_summary::DailyOutage;
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod body;
pub mod digest;
mod limits;
pub use body::{Stats, StatsBlame, StatsChange, StatsDays, StatsHour, StatsOutage, StatsPath, StatsPathChange};
pub use limits::{STATS_MIN_COVERAGE, STATS_OUTAGES_MAX, STATS_SUMMARY_WAIT_MIN};

/// A period of whole UTC days, the unit of the summaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Day,
    /// 7 days ending on the end day.
    Week,
    /// The calendar month of the end day, up to the end day.
    Month,
    /// The whole kept range.
    All,
}

impl Period {
    pub const fn as_str(self) -> &'static str {
        match self {
            Period::Day => "day",
            Period::Week => "week",
            Period::Month => "month",
            Period::All => "all",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [Period::Day, Period::Week, Period::Month, Period::All].into_iter().find(|p| p.as_str() == s)
    }
}

/// The daily summaries of every session, and the files of a newer format that were skipped.
#[derive(Debug, Clone, Default)]
pub struct Summaries {
    pub days: Vec<DailySummary>,
    pub newer: u32,
    /// The clock day (UTC) when a session has lines of it on disk: its summary is not built yet.
    pub in_progress: Option<NaiveDate>,
    /// The day before the clock day, while its summary can still be on its way
    /// ([`STATS_SUMMARY_WAIT_MIN`]) and a session has lines of it on disk.
    pub waiting: Option<NaiveDate>,
}

impl Summaries {
    /// The last day with a summary.
    pub fn last_day(&self) -> Option<NaiveDate> {
        self.days.iter().map(|s| s.day).max()
    }

    /// Whether `day` has no summary only because it is too early for one.
    fn is_pending(&self, day: NaiveDate) -> bool {
        [self.in_progress, self.waiting].contains(&Some(day)) && !self.days.iter().any(|s| s.day == day)
    }

    /// The first day with a summary.
    fn first_day(&self) -> Option<NaiveDate> {
        self.days.iter().map(|s| s.day).min()
    }

    /// The default end of `period` (task 0522 r3): today while today is in progress and the period
    /// that ends today still holds the last summary day; else the last summary day. So Day shows
    /// the last full day, Month on the 1st shows the last month, and Week shows 6 days and today.
    /// `None` when there is no summary and no day in progress.
    pub fn default_end(&self, period: Period) -> Option<NaiveDate> {
        let (last, today) = (self.last_day(), self.in_progress);
        let (Some(last), Some(today)) = (last, today) else { return last.or(today) };
        let (from, to) = span(period, today, self.first_day());
        Some(if (from..=to).contains(&last) { today } else { last })
    }
}

/// The summaries of every session in `data_dir`, with the clock as now. Broken files are left out
/// (the reader counts them); files of a newer format are counted in `newer`.
pub fn load(data_dir: &Path) -> Summaries {
    load_at(data_dir, Utc::now())
}

/// [`load`] with `now` given: its UTC day can be in progress, and the day before can wait for its
/// summary.
pub fn load_at(data_dir: &Path, now: DateTime<Utc>) -> Summaries {
    let mut out = Summaries::default();
    let today = now.date_naive();
    let early = now.time().signed_duration_since(NaiveTime::MIN) < Duration::minutes(STATS_SUMMARY_WAIT_MIN);
    let yesterday = today.pred_opt().filter(|_| early);
    for (dir, _) in crate::store::read::sessions(data_dir) {
        let list = crate::daily::read_all(&dir);
        out.days.extend(list.days);
        out.newer += list.newer;
        if has_lines_on(&dir, today) {
            out.in_progress = Some(today);
        }
        if let Some(day) = yesterday.filter(|d| has_lines_on(&dir, *d)) {
            out.waiting = Some(day);
        }
    }
    out
}

/// Whether the session in `dir` has sample or event lines of `day` (the same files that a daily
/// summary is built from).
fn has_lines_on(dir: &Path, day: NaiveDate) -> bool {
    let files = crate::store::list_stream_files(dir).unwrap_or_default();
    files.iter().any(|f| f.day == day && matches!(f.stream, crate::model::Stream::Samples | crate::model::Stream::Events))
}

/// Whether some session in `data_dir` has the summary of `day` (the digest waits for it).
pub fn summarized(data_dir: &Path, day: NaiveDate) -> bool {
    crate::store::read::sessions(data_dir).iter().any(|(dir, _)| crate::daily::path(dir, day).is_file())
}

/// The digest of the week (`week`) or the month ending on `end`, from [`stats`] only.
pub fn digest_text(data_dir: &Path, week: bool, end: NaiveDate, lang: lw_core::verdict::text::Lang) -> digest::DigestText {
    let period = if week { Period::Week } else { Period::Month };
    digest::digest(&stats(&load(data_dir), period, end), lang)
}

/// The first and the last day of `period` ending on `end` (both included).
fn span(period: Period, end: NaiveDate, first: Option<NaiveDate>) -> (NaiveDate, NaiveDate) {
    let from = match period {
        Period::Day => end,
        Period::Week => end - Duration::days(6),
        Period::Month => end.with_day(1).unwrap_or(end),
        Period::All => first.unwrap_or(end).min(end),
    };
    (from, end)
}

/// The period just before `from..=to`: the day or the 7 days before, or the calendar month before.
fn previous(period: Period, from: NaiveDate, to: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let len = (to - from).num_days() + 1;
    match period {
        Period::All => None,
        Period::Month => {
            let prev_to = from.pred_opt()?;
            Some((prev_to.with_day(1)?, prev_to))
        }
        Period::Day | Period::Week => Some((from - Duration::days(len), from - Duration::days(1))),
    }
}

/// The numbers of `period` ending on `end`.
pub fn stats(all: &Summaries, period: Period, end: NaiveDate) -> Stats {
    let (from, to) = span(period, end, all.first_day());
    let now = Part::of(all, from, to);
    let change = period_change(all, period, from, to);
    let (outages, outages_more) = now.outage_rows();
    Stats {
        period: period.as_str().into(),
        from,
        to,
        days: now.days(),
        paths: now.paths(),
        outages,
        outages_more,
        blame: now.blame(),
        worst_hours: now.worst_hours(),
        change,
        newer_skipped: all.newer,
    }
}

/// The change of `period` against the one before. A day in progress, or one that waits for its
/// summary, has no numbers: the period ends the day before it, and the previous period gets the
/// same length, so the change does not look better by the missing day (tasks 0522 r3, 0599). `None`
/// when either side is too little measured.
fn period_change(all: &Summaries, period: Period, from: NaiveDate, to: NaiveDate) -> Option<StatsChange> {
    let pending = [all.waiting, all.in_progress.filter(|d| *d == to)].into_iter().flatten();
    let first = pending.filter(|d| (from..=to).contains(d) && all.is_pending(*d)).min();
    let to = first.map_or(Some(to), |d| d.pred_opt().filter(|d| *d >= from))?;
    let (pf, pt) = previous(period, from, to)?;
    let (now, before) = (Part::of(all, from, to), Part::of(all, pf, pt));
    let enough = before.coverage() >= STATS_MIN_COVERAGE && now.coverage() >= STATS_MIN_COVERAGE;
    enough.then(|| change(&before, &now, pf, pt))
}

/// The summaries of one span of days.
struct Part<'a> {
    from: NaiveDate,
    to: NaiveDate,
    days: Vec<&'a DailySummary>,
    /// The day in progress, when it lies in the span.
    today: Option<NaiveDate>,
    /// The day that waits for its summary, when it lies in the span.
    waiting: Option<NaiveDate>,
}

impl<'a> Part<'a> {
    fn of(all: &'a Summaries, from: NaiveDate, to: NaiveDate) -> Self {
        let pending = |day: Option<NaiveDate>| day.filter(|d| *d >= from && *d <= to && all.is_pending(*d));
        let (today, waiting) = (pending(all.in_progress), pending(all.waiting));
        Self { from, to, days: all.days.iter().filter(|s| s.day >= from && s.day <= to).collect(), today, waiting }
    }

    fn total_days(&self) -> u32 {
        u32::try_from((self.to - self.from).num_days() + 1).unwrap_or(0)
    }

    fn days(&self) -> StatsDays {
        let measured: BTreeSet<NaiveDate> = self.days.iter().map(|s| s.day).collect();
        let incomplete: BTreeSet<NaiveDate> = self.days.iter().filter(|s| !s.complete).map(|s| s.day).collect();
        let total = self.total_days();
        let measured_n = measured.len() as u32;
        let (today, waiting) = (u32::from(self.today.is_some()), u32::from(self.waiting.is_some()));
        StatsDays {
            total,
            measured: measured_n,
            incomplete: incomplete.len() as u32,
            not_measured: total.saturating_sub(measured_n + today + waiting),
            today,
        }
    }

    /// Measured share of the span: per day the most measured path, over the whole span.
    fn coverage(&self) -> f64 {
        let mut per_day: BTreeMap<(NaiveDate, &str), f64> = BTreeMap::new();
        for s in &self.days {
            for p in &s.paths {
                *per_day.entry((s.day, p.iface.as_str())).or_default() += p.measured_s;
            }
        }
        let mut best: BTreeMap<NaiveDate, f64> = BTreeMap::new();
        for ((day, _), secs) in per_day {
            let b = best.entry(day).or_default();
            *b = b.max(secs.min(limits::DAY_S));
        }
        let span = f64::from(self.total_days()) * limits::DAY_S;
        if span > 0.0 { best.values().sum::<f64>() / span } else { 0.0 }
    }

    fn paths(&self) -> Vec<StatsPath> {
        let mut by: BTreeMap<&str, StatsPath> = BTreeMap::new();
        for p in self.days.iter().flat_map(|s| &s.paths) {
            let e = by.entry(p.iface.as_str()).or_insert_with(|| StatsPath { iface: p.iface.clone(), ..Default::default() });
            e.measured_s += p.measured_s;
            e.bad_s += p.bad_s;
            e.outages += p.outages;
        }
        by.into_values()
            .map(|mut p| {
                p.availability_pct = (p.measured_s > 0.0).then(|| (1.0 - p.bad_s / p.measured_s) * 100.0);
                p
            })
            .collect()
    }

    fn outages(&self) -> impl Iterator<Item = &'a DailyOutage> + '_ {
        self.days.iter().flat_map(|s| &s.outages)
    }

    fn outage_count(&self) -> u32 {
        self.outages().count() as u32 + self.days.iter().map(|s| s.outages_more).sum::<u32>()
    }

    fn outage_rows(&self) -> (Vec<StatsOutage>, u32) {
        let mut rows: Vec<StatsOutage> = self.outages().map(row).collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.start));
        let over = rows.len().saturating_sub(STATS_OUTAGES_MAX) as u32;
        rows.truncate(STATS_OUTAGES_MAX);
        (rows, over + self.days.iter().map(|s| s.outages_more).sum::<u32>())
    }

    fn blame(&self) -> StatsBlame {
        let mut b = StatsBlame { network_s_lower_bound: self.days.iter().any(|s| s.outages_more > 0), ..Default::default() };
        for o in self.outages() {
            let secs = secs(o);
            match (o.kind.as_str(), o.canary.as_ref().map(|c| c.healthy)) {
                ("network", Some(true)) => b.network_s += secs,
                ("network", Some(false)) => b.canary_not_healthy_s += secs,
                ("network", None) => b.canary_unknown_s += secs,
                ("observer", _) => b.observer_s += secs,
                ("inconclusive", _) => b.inconclusive_s += secs,
                _ => {}
            }
        }
        b
    }

    fn worst_hours(&self) -> Vec<StatsHour> {
        let mut by = [0.0f64; 24];
        for h in self.days.iter().flat_map(|s| &s.worst_hours) {
            if let Some(slot) = by.get_mut(usize::from(h.hour)) {
                *slot += h.bad_s;
            }
        }
        let mut hours: Vec<StatsHour> =
            by.iter().enumerate().filter(|(_, s)| **s > 0.0).map(|(h, s)| StatsHour { hour: h as u8, bad_s: *s }).collect();
        hours.sort_by(|a, b| b.bad_s.total_cmp(&a.bad_s).then(a.hour.cmp(&b.hour)));
        hours.truncate(limits::STATS_WORST_HOURS);
        hours
    }
}

fn secs(o: &DailyOutage) -> f64 {
    (o.end - o.start).num_milliseconds() as f64 / 1000.0
}

fn row(o: &DailyOutage) -> StatsOutage {
    let canary = match o.canary.as_ref().map(|c| c.healthy) {
        Some(true) => "healthy",
        Some(false) => "not_healthy",
        None => "unknown",
    };
    StatsOutage {
        start: o.start,
        end: o.end,
        duration_s: secs(o),
        kind: o.kind.clone(),
        verdict: o.verdict,
        paths: o.paths.clone(),
        canary: canary.into(),
        canary_reason: o.canary.as_ref().filter(|c| !c.healthy).and_then(|c| c.reason.clone()),
        cut_at_start: o.cut_at_start,
        cut_at_end: o.cut_at_end,
    }
}

/// Availability of the paths measured in both periods, and the outage counts.
fn change(before: &Part<'_>, now: &Part<'_>, prev_from: NaiveDate, prev_to: NaiveDate) -> StatsChange {
    let old: BTreeMap<String, f64> = before.paths().into_iter().filter_map(|p| Some((p.iface, p.availability_pct?))).collect();
    let paths = now
        .paths()
        .into_iter()
        .filter_map(|p| Some(StatsPathChange { before_pct: *old.get(&p.iface)?, now_pct: p.availability_pct?, iface: p.iface }))
        .collect();
    StatsChange { prev_from, prev_to, paths, outages_before: before.outage_count(), outages_now: now.outage_count() }
}

#[cfg(test)]
mod tests;
