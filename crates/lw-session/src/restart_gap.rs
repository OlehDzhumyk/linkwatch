//! The gap of a restart in a recorded session (task 0331).
//!
//! A `start` event carries `gap_s`. Writers before task 0331 counted it from the last heartbeat
//! of the run before, and a heartbeat comes only every `heartbeat_s`: the gap was up to that much
//! too long. The store now counts from the later of the heartbeat and the line with the highest
//! `seq` of all its stream files (`store::OpenInfo::gap_s`). For the sessions on disk, the reader
//! cuts `gap_s` to the time since the last sample or event line (heartbeats too) of the run
//! written before the `start`; a `start` without `gap_s` gets that time. The reader counts only
//! these two streams: the other streams come after them in a full load. So old and new sessions
//! give nearly the same gap; a store gap can be shorter by a line of another stream.
//!
//! "The run written before" is the other run with the highest `seq` below the `seq` of the
//! `start`, and its last line is its line with the highest `seq`: the clock can step back, `seq`
//! does not. So the result does not depend on the order in which a reader pushes the lines of
//! other runs. Both readers push a `start` at the same place among the lines of its own run:
//! `load` merges them by `analyze::hop::event_first`, and `LiveSession` holds a `start` as it holds
//! the hop notes. Lines with `seq` 0 (tests) are ordered by time.

use crate::by_time::ByTime;
use crate::cap::Capped;
use crate::model::{Envelope, EventKind, Record, Stream};
use chrono::{DateTime, Days, Duration, NaiveDate, Utc};
use std::collections::HashMap;
use std::path::Path;

/// `(seq, ts)` of a line: the tuple order takes the higher `seq`, then the later `ts`.
type LineKey = (u64, DateTime<Utc>);

/// The last line of the sample and event streams (heartbeats too) of each run pushed so far.
#[derive(Default)]
pub(super) struct RunEnds {
    last: HashMap<String, LineKey>,
}

impl RunEnds {
    /// Cuts the `gap_s` of a `start` in `env` to the time since the last line of the run written
    /// before it, then notes `env`. Call it for every envelope, before the analyzer takes it.
    pub(super) fn take(&mut self, env: &mut Envelope) {
        let Envelope { run, seq, ts, rec, .. } = env;
        if !matches!(rec.stream(), Stream::Samples | Stream::Events) {
            return;
        }
        let line: LineKey = (*seq, *ts);
        if let Record::Event(EventKind::Start { gap_s, .. }) = rec
            && let Some(end) = self.end_before(run, line)
            && end <= *ts
        {
            let since = (*ts - end).num_milliseconds() as f64 / 1000.0;
            *gap_s = Some(gap_s.map_or(since, |g| g.min(since)));
        }
        match self.last.get_mut(run.as_str()) {
            Some(last) => *last = (*last).max(line),
            None => {
                self.last.insert(run.clone(), line);
            }
        }
    }

    /// The time of the last line of the other run written last before `start`.
    fn end_before(&self, run: &str, start: LineKey) -> Option<DateTime<Utc>> {
        self.last.iter().filter(|(r, l)| r.as_str() != run && written_before(start, **l)).map(|(_, l)| *l).max().map(|l| l.1)
    }
}

/// Sets the `gap_s` of each `start` in `events` (lines of the event stream of `dir`) to the gap
/// that the report uses (task 0337: the web event timeline). It reads the sample and event lines
/// of `dir`, at most `max` of each as [`super::load`] does, and returns how many it read.
///
/// It reads only for a `start` that can have a run before it, from the day before that run can
/// have ended ([`read_from`]); with no such `start` it reads nothing. The first start of a session
/// has no run before it (the store writes no `gap_s` then), so the common case reads nothing.
pub fn cut_start_gaps(dir: &Path, events: &mut [Envelope], max: Option<usize>) -> usize {
    let Some(since) = read_from(events) else { return 0 };
    let samples = Capped::open(dir, Stream::Samples, max, Some(since));
    let lines = Capped::open(dir, Stream::Events, max, Some(since));
    let mut ends = RunEnds::default();
    let mut cut: HashMap<(String, u64, DateTime<Utc>), Option<f64>> = HashMap::new();
    let mut read = 0;
    for mut env in ByTime::new(samples, lines) {
        read += 1;
        ends.take(&mut env);
        if let Record::Event(EventKind::Start { gap_s, .. }) = env.rec {
            cut.insert((env.run, env.seq, env.ts), gap_s);
        }
    }
    for e in events.iter_mut() {
        if let Record::Event(EventKind::Start { gap_s, .. }) = &mut e.rec
            && let Some(g) = cut.get(&(e.run.clone(), e.seq, e.ts))
        {
            *gap_s = *g;
        }
    }
    read
}

/// The earliest day that [`cut_start_gaps`] must read; `None` when no `start` in `events` can have
/// a run before it. For a `start` with `gap_s` it is the day before the stored gap began: the
/// store writes a gap that is at most a few lines of another stream shorter than the time since
/// the last sample or event line. For a `start` without `gap_s` (a writer before task 0331 that
/// saw no heartbeat) it is the day before the last line of another run in `events` that comes
/// before it, since the run before ends at or after that line. A `start` without `gap_s` and
/// without such a line has no run before it, or one that `events` left out; it keeps its value.
fn read_from(events: &[Envelope]) -> Option<NaiveDate> {
    let day_before = |t: DateTime<Utc>| t.date_naive().checked_sub_days(Days::new(1)).unwrap_or(NaiveDate::MIN);
    let begin = |s: &Envelope| match s.rec {
        Record::Event(EventKind::Start { gap_s: Some(g), .. }) => Some(s.ts - Duration::milliseconds((g.max(0.0) * 1000.0) as i64)),
        Record::Event(EventKind::Start { gap_s: None, .. }) => other_run_line_before(events, s),
        _ => None,
    };
    events.iter().filter_map(begin).min().map(day_before)
}

/// The time of the last line in `events` of another run than `start`, written before it (the
/// order of [`RunEnds`]: `seq`, or time for lines with `seq` 0).
fn other_run_line_before(events: &[Envelope], start: &Envelope) -> Option<DateTime<Utc>> {
    let key = |e: &Envelope| -> LineKey { (e.seq, e.ts) };
    events.iter().filter(|e| e.run != start.run).map(key).filter(|l| written_before(key(start), *l)).max().map(|l| l.1)
}

/// True when `line` was written before `start`: by `seq`, or by time when `start` has `seq` 0.
fn written_before(start: LineKey, line: LineKey) -> bool {
    if start.0 > 0 { line.0 < start.0 } else { line.1 <= start.1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{IfaceRole, PathState, Sample};

    fn at(s: f64) -> DateTime<Utc> {
        DateTime::from_timestamp_millis(1_800_000_000_000 + (s * 1000.0) as i64).unwrap()
    }

    fn env(run: &str, s: f64, rec: Record) -> Envelope {
        Envelope { v: 1, run: run.into(), seq: 0, ts: at(s), mono_ns: 0, rec }
    }

    fn line(run: &str, seq: u64, s: f64, rec: Record) -> Envelope {
        Envelope { seq, ..env(run, s, rec) }
    }

    fn start(gap: f64) -> Record {
        Record::Event(EventKind::Start { version: "x".into(), gap_s: Some(gap), boot_id: "b".into(), prev_boot_id: None })
    }

    fn note() -> Record {
        Record::Event(EventKind::Note { text: "n".into() })
    }

    fn gap_of(e: &Envelope) -> Option<f64> {
        match &e.rec {
            Record::Event(EventKind::Start { gap_s, .. }) => *gap_s,
            _ => None,
        }
    }

    fn sample() -> Record {
        Record::Sample(Sample {
            v6: Default::default(),
            iface: "eth0".into(),
            role: IfaceRole::Ethernet,
            link: Default::default(),
            gw: None,
            isp: None,
            net: Default::default(),
            tcp: None,
            dns: None,
            rx_delta: Some(0),
            tx_delta: Some(0),
            state: PathState::Ok,
            speedtest_active: false,
            scan_active: false,
            scan_external: None,
            overrun: false,
            t: None,
            freq_mhz: None,
            dns_class: None,
            dns_answer: None,
            dns_used: None,
            pkt_delta: None,
        })
    }

    #[test]
    fn the_gap_counts_from_the_later_of_the_heartbeat_and_the_last_line() {
        // (row, lines of run 1 before the start at 100 s, stored gap_s, gap_s the report uses)
        let hb = || Record::Heartbeat { uptime_s: 1.0 };
        let host = || Record::Host(Default::default());
        type Lines = Vec<(f64, Record)>;
        let rows: [(&str, Lines, f64, f64); 6] = [
            ("last sample after the heartbeat", vec![(80.0, hb()), (89.0, sample())], 20.0, 11.0),
            ("last event after the heartbeat", vec![(80.0, hb()), (89.5, note())], 20.0, 10.5),
            ("heartbeat after the last line", vec![(70.0, sample())], 20.0, 20.0),
            ("the heartbeat line is a line", vec![(70.0, sample()), (85.0, hb())], 20.0, 15.0),
            ("no line of run 1", vec![], 20.0, 20.0),
            ("a host line does not count", vec![(70.0, sample()), (95.0, host())], 20.0, 20.0),
        ];
        for (row, lines, stored, want) in rows {
            let mut ends = RunEnds::default();
            for (s, rec) in lines {
                ends.take(&mut env("r1", s, rec));
            }
            // A line of run 2 that a live reader pushes before the held start does not count.
            ends.take(&mut env("r2", 100.5, note()));
            let mut e = env("r2", 100.0, start(stored));
            ends.take(&mut e);
            assert_eq!(gap_of(&e), Some(want), "{row}");
        }
    }

    #[test]
    fn a_line_of_another_run_after_the_start_does_not_count() {
        // A third run (or a clock step) with lines after the start leaves the gap as stored.
        let mut ends = RunEnds::default();
        ends.take(&mut env("r3", 150.0, note()));
        let mut e = env("r2", 100.0, start(20.0));
        ends.take(&mut e);
        assert_eq!(gap_of(&e), Some(20.0));
    }

    /// Review 0331 G f2, G f5: the last line of a run is its line with the highest `seq`, and only
    /// runs written before the `start` (lower `seq`) count. Rows: (row, lines before the start,
    /// start seq and time, stored gap_s, gap_s the report uses).
    #[test]
    fn the_run_before_is_found_by_seq_not_by_time() {
        let s = |g: f64| Some(g);
        type Row = (&'static str, Vec<Envelope>, (u64, f64), Option<f64>, Option<f64>);
        let rows: [Row; 4] = [
            (
                "a clock step back inside run 1: its last line is the one written last",
                vec![line("r1", 1, 298.0, note()), line("r1", 2, 40.0, sample())],
                (3, 300.0),
                s(260.0),
                s(260.0),
            ),
            (
                "a later run after a clock step back, pushed first by the live tail, does not count",
                vec![line("r1", 4, 50.0, sample()), line("r3", 10, 95.0, note())],
                (5, 100.0),
                s(50.0),
                s(50.0),
            ),
            ("a start without gap_s gets the gap from the last line", vec![line("r1", 4, 50.0, sample())], (5, 300.0), None, s(250.0)),
            ("a first start stays without a gap", vec![], (0, 300.0), None, None),
        ];
        for (row, lines, (seq, ts), stored, want) in rows {
            let mut ends = RunEnds::default();
            for mut e in lines {
                ends.take(&mut e);
            }
            let rec = Record::Event(EventKind::Start { version: "x".into(), gap_s: stored, boot_id: "b".into(), prev_boot_id: None });
            let mut e = line("r2", seq, ts, rec);
            ends.take(&mut e);
            assert_eq!(gap_of(&e), want, "{row}");
        }
    }

    /// Review 0337 r1 f1: the event timeline reads sample lines only for a `start` that can have a
    /// run before it, and only from the day before that run can have ended. Rows: (row, start of
    /// run 2 or none, lines read, gap_s of the last start). Run 1: a start and a sample on day 1, a
    /// note and a sample on day 3 (+ 10 s, + 15 s). Run 2 starts at day 3 + 30 s.
    #[test]
    fn the_timeline_reads_only_the_days_where_the_run_before_can_end() {
        let start_rec =
            |gap_s: Option<f64>| Record::Event(EventKind::Start { version: "x".into(), gap_s, boot_id: "b".into(), prev_boot_id: None });
        let day = |d: u32, s: i64| {
            chrono::NaiveDate::from_ymd_opt(2026, 6, d).unwrap().and_hms_opt(0, 0, 0).unwrap().and_utc() + Duration::seconds(s)
        };
        type Row = (&'static str, Option<Option<f64>>, usize, Option<f64>);
        let rows: [Row; 3] = [
            ("the only start has no gap_s: nothing is read", None, 0, None),
            ("a second start without gap_s: only day 3 is read", Some(None), 3, Some(15.0)),
            ("a second start with a stored gap: only day 3 is read", Some(Some(20.0)), 3, Some(15.0)),
        ];
        for (row, run2, want_read, want_gap) in rows {
            let d = tempfile::tempdir().unwrap();
            let at = |run: &str, seq: u64, ts: DateTime<Utc>, rec: Record| Envelope { v: 1, run: run.into(), seq, ts, mono_ns: 0, rec };
            let mut events = vec![at("r1", 1, day(1, 0), start_rec(None)), at("r1", 3, day(3, 10), note())];
            let samples = [at("r1", 2, day(1, 1), sample()), at("r1", 4, day(3, 15), sample())];
            if let Some(gap) = run2 {
                events.push(at("r2", 5, day(3, 30), start_rec(gap)));
            }
            for e in events.iter().chain(&samples) {
                let path = d.path().join(format!("{}-{}.jsonl", e.rec.stream().name(), e.ts.format("%Y%m%d")));
                let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
                std::io::Write::write_all(&mut f, (serde_json::to_string(e).unwrap() + "\n").as_bytes()).unwrap();
            }
            let read = cut_start_gaps(d.path(), &mut events, None);
            assert_eq!(read, want_read, "{row}: lines read");
            assert_eq!(events.last().and_then(gap_of), want_gap, "{row}: gap");
        }
    }
}
