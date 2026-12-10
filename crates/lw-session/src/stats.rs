//! The statistics view (task 0429, docs/design/canary-mark-and-stats.md §2): one function adds the
//! numbers of the daily summaries (ADR 0013 D6) of a period. It sums seconds and counts rows; it
//! never classifies again. The web, the digest and the tests call [`stats`].

use crate::model::{DailySummary, Verdict};
use chrono::{DateTime, NaiveDate, Utc};
use std::path::Path;

mod body;
pub use body::{Stats, StatsBlame, StatsChange, StatsDays, StatsHour, StatsOutage, StatsPath, StatsPathChange};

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

/// The daily summaries of every session, and the files of a newer format that were skipped.
#[derive(Debug, Clone, Default)]
pub struct Summaries {
    pub days: Vec<DailySummary>,
    pub newer: u32,
}

/// The summaries of every session in `data_dir`.
pub fn load(_data_dir: &Path) -> Summaries {
    Summaries::default()
}

/// The numbers of `period` ending on `end`.
pub fn stats(_all: &Summaries, _period: Period, _end: NaiveDate) -> Stats {
    let _: Option<(DateTime<Utc>, Verdict)> = None;
    Stats::default()
}

#[cfg(test)]
mod tests;
