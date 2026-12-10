//! The mark facts of one session, kept between the builds of the running report (review 0428 r1
//! f2, AGENTS rule 2). The running report is built about once a minute while a viewer has it open;
//! a build must not read every event and every sample of a long session again.
//!
//! - Events: the lines of the day files before the newest day are kept while those files keep
//!   their size and time; a build reads the newest day file only.
//! - Samples: a mark needs only the lines within `MARK_NEAR_S` of its time. They are read from the
//!   day of its window on and the read stops after the window; once a line after the window is
//!   seen, the facts of the mark are kept and the mark is not read again.

use super::{EventFacts, MarkRow, SampleFacts, rows_of};
use crate::analyze::Report;
use crate::model::{Envelope, EventKind, Mark, Record, Stream};
use crate::store::{StreamFile, list_stream_files, read};
use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use lw_core::classify;
use lw_core::marks::limits::MARK_NEAR_S;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The lines that the last build read, per stream.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ReadCount {
    pub events: u64,
    pub samples: u64,
}

/// A day file as the cache compares it: path, size, change time.
type FileStamp = (PathBuf, u64, Option<SystemTime>);

/// The kept event lines of the day files before the newest day.
struct OldEvents {
    stamp: Vec<FileStamp>,
    lines: Vec<Envelope>,
}

/// See the module text. One session at a time: another `dir` starts again.
#[derive(Default)]
pub struct MarkCache {
    dir: PathBuf,
    old: Option<OldEvents>,
    /// The sample facts of each mark whose window has passed, by mark id.
    settled: HashMap<String, SampleFacts>,
    read: ReadCount,
}

impl MarkCache {
    /// Each mark of the session in `dir` with what linkwatch saw at its time ([`super::mark_rows`]).
    pub fn rows(&mut self, dir: &Path, rep: &Report) -> Vec<MarkRow> {
        let ev = self.event_facts(dir);
        if ev.marks.is_empty() {
            return Vec::new();
        }
        let samples = self.sample_facts(dir, &ev.marks);
        rows_of(&ev, &samples, rep)
    }

    /// The marks of the session in `dir`, time order.
    pub fn marks(&mut self, dir: &Path) -> Vec<Mark> {
        self.event_facts(dir).marks
    }

    /// What the last call read.
    pub fn last_read(&self) -> ReadCount {
        self.read
    }

    fn event_facts(&mut self, dir: &Path) -> EventFacts {
        if self.dir != dir {
            *self = Self { dir: dir.to_path_buf(), ..Self::default() };
        }
        self.read = ReadCount::default();
        let files: Vec<StreamFile> =
            list_stream_files(dir).unwrap_or_default().into_iter().filter(|f| f.stream == Stream::Events).collect();
        let Some(newest) = files.last().map(|f| f.day) else { return EventFacts::default() };
        let stamp: Vec<FileStamp> = files.iter().filter(|f| f.day < newest).map(stamp_of).collect();
        let today = self.kept_events(read::iter_since(dir, Stream::Events, newest));
        if self.old.as_ref().is_none_or(|o| o.stamp != stamp) {
            let ids: HashSet<(&str, u64)> = today.iter().map(|e| (e.run.as_str(), e.seq)).collect();
            let all = self.kept_events(read::iter(dir, Stream::Events));
            let lines = all.into_iter().filter(|e| !ids.contains(&(e.run.as_str(), e.seq))).collect();
            self.old = Some(OldEvents { stamp, lines });
        }
        let old = self.old.as_ref().map(|o| o.lines.as_slice()).unwrap_or_default();
        EventFacts::of(old.iter().chain(&today))
    }

    /// The event lines that the facts use; counts every line read.
    fn kept_events(&mut self, lines: impl Iterator<Item = Envelope>) -> Vec<Envelope> {
        let mut out = Vec::new();
        for e in lines {
            self.read.events += 1;
            let used = matches!(
                &e.rec,
                Record::Event(
                    EventKind::Mark(_)
                        | EventKind::HostAlert { .. }
                        | EventKind::Start { .. }
                        | EventKind::Readiness { .. }
                        | EventKind::VerdictChange { .. }
                )
            );
            if used {
                out.push(e);
            }
        }
        out
    }

    /// The sample facts near every mark: the kept ones, and a read of the windows of the others.
    fn sample_facts(&mut self, dir: &Path, marks: &[Mark]) -> SampleFacts {
        let reach = TimeDelta::seconds(MARK_NEAR_S);
        let mut by_day: BTreeMap<NaiveDate, Vec<&Mark>> = BTreeMap::new();
        for m in marks.iter().filter(|m| !self.settled.contains_key(&m.id)) {
            by_day.entry((m.at - reach).date_naive()).or_default().push(m);
        }
        let mut open = Vec::new();
        for (day, group) in by_day {
            for (m, facts, passed) in self.read_windows(dir, day, &group) {
                if passed {
                    self.settled.insert(m.id.clone(), facts);
                } else {
                    open.push(facts);
                }
            }
        }
        let mut all = SampleFacts::default();
        for m in marks {
            all.add(self.settled.get(&m.id).unwrap_or(&SampleFacts::default()));
        }
        open.iter().for_each(|f| all.add(f));
        all
    }

    /// One read from the day `day` on, for the marks `group`: stops at the first line after the
    /// last window. Gives each mark its facts, and whether a line after its window was seen.
    fn read_windows<'m>(&mut self, dir: &Path, day: NaiveDate, group: &[&'m Mark]) -> Vec<(&'m Mark, SampleFacts, bool)> {
        let reach = TimeDelta::seconds(MARK_NEAR_S);
        let end = group.iter().map(|m| m.at).max().unwrap_or_default() + reach;
        let mut facts = vec![SampleFacts::default(); group.len()];
        let mut latest: Option<DateTime<Utc>> = None;
        for e in read::iter_since(dir, Stream::Samples, day) {
            self.read.samples += 1;
            let Envelope { ts, rec: Record::Sample(s), .. } = &e else { continue };
            let at = s.t.unwrap_or(*ts);
            latest = latest.max(Some(at));
            if at > end {
                break;
            }
            for (m, f) in group.iter().zip(&mut facts) {
                if (at - m.at).abs() <= reach {
                    f.seen.push(at);
                    if classify::is_bad(s.state) {
                        f.bad.push(at);
                    }
                }
            }
        }
        group.iter().zip(facts).map(|(m, f)| (*m, f, latest.is_some_and(|l| l > m.at + reach))).collect()
    }
}

fn stamp_of(f: &StreamFile) -> FileStamp {
    let meta = std::fs::metadata(&f.path).ok();
    (f.path.clone(), meta.as_ref().map_or(0, |m| m.len()), meta.and_then(|m| m.modified().ok()))
}
