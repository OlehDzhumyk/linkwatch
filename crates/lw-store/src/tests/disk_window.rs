//! Task 0598 (arch review B f5): the session shows that recording stopped on a full disk, for how
//! long, and how many records are missing. The state table is in `writer/disk_window.rs`.

use super::sync_writer::SyncWriter;
use super::*;

const NORMAL: u64 = u64::MAX;

fn events_only() -> u64 {
    cfg().min_free_bytes - 1
}

fn stopped() -> u64 {
    cfg().critical_free_bytes - 1
}

/// One batch of a sample and a note, with this free space.
fn step(s: &mut SyncWriter, free: u64, at: DateTime<Utc>, text: &str) {
    s.free.store(free, Ordering::Relaxed);
    s.batch(at, vec![sample(), note(text)]);
}

/// Ends the run; gives the stored events in file order as `HH:MM:SS what`, and the count of the
/// `seq` numbers that are in no file.
fn finish(mut s: SyncWriter) -> (Vec<String>, u64) {
    s.w.finish(None).unwrap();
    let seqs = all_seqs(&s.dir());
    let missing = seqs.last().map_or(0, |last| last + 1 - seqs.len() as u64);
    let events: Vec<Envelope> = read::iter(&s.dir(), Stream::Events).collect();
    assert!(events.windows(2).all(|w| w[0].seq < w[1].seq && w[0].ts <= w[1].ts), "out of order: {events:#?}");
    (events.iter().map(shown).collect(), missing)
}

fn shown(e: &Envelope) -> String {
    let what = match &e.rec {
        Record::Event(EventKind::DiskPressure { mode, .. }) => format!("disk {mode}"),
        Record::Event(EventKind::DroppedRecords { count }) => format!("dropped {count}"),
        Record::Event(EventKind::Note { text }) => text.clone(),
        other => format!("{other:?}"),
    };
    format!("{} {what}", e.ts.format("%H:%M:%S"))
}

fn at(h: u32, m: u32, s: u32) -> DateTime<Utc> {
    t(2026, 4, 2, h, m, s)
}

#[test]
fn a_full_disk_leaves_its_start_its_end_and_the_count_of_missing_records() {
    let mut s = SyncWriter::new(at(9, 0, 0));
    step(&mut s, NORMAL, at(10, 0, 0), "before");
    step(&mut s, stopped(), at(10, 5, 0), "lost");
    step(&mut s, stopped(), at(10, 6, 0), "lost too");
    step(&mut s, NORMAL, at(11, 0, 0), "after");
    let live = s.live.clone();
    let (events, missing) = finish(s);
    assert_eq!(live.snapshot().dropped_records, 4, "the live total");
    let seen: Vec<String> = live.snapshot().events.iter().map(|e| shown(e)).collect();
    assert_eq!(seen.iter().filter(|e| e.contains("disk stopped")).count(), 1, "the live view gets the start once: {seen:?}");
    assert_eq!(events, ["10:00:00 before", "10:05:00 disk stopped", "11:00:00 disk normal", "11:00:00 dropped 4", "11:00:00 after"]);
    assert_eq!(missing, 4);
}

/// The disk fills two times, and the first window goes through `events_only` on both sides.
#[test]
fn each_disk_window_has_its_own_events_and_its_own_count() {
    let mut s = SyncWriter::new(at(9, 0, 0));
    step(&mut s, events_only(), at(10, 0, 0), "low");
    step(&mut s, stopped(), at(10, 5, 0), "lost");
    step(&mut s, events_only(), at(10, 10, 0), "low again");
    step(&mut s, NORMAL, at(10, 15, 0), "after 1");
    step(&mut s, stopped(), at(10, 20, 0), "lost 2");
    step(&mut s, NORMAL, at(10, 25, 0), "after 2");
    let (events, missing) = finish(s);
    let want = [
        "10:00:00 disk events_only",
        "10:00:00 low",
        "10:05:00 disk stopped",
        "10:10:00 disk events_only",
        "10:10:00 dropped 3", // the sample at 10:00, the sample and the note at 10:05
        "10:10:00 low again",
        "10:15:00 disk normal",
        "10:15:00 dropped 1", // the sample at 10:10
        "10:15:00 after 1",
        "10:20:00 disk stopped",
        "10:25:00 disk normal",
        "10:25:00 dropped 2",
        "10:25:00 after 2",
    ];
    assert_eq!(events, want);
    assert_eq!(missing, 6);
}

/// The run stops while the disk is full: its last two lines say so, and a new run goes on.
#[test]
fn a_run_that_stops_on_a_full_disk_reports_the_window_at_close() {
    let mut s = SyncWriter::new(at(9, 0, 0));
    step(&mut s, NORMAL, at(10, 0, 0), "before");
    step(&mut s, stopped(), at(10, 5, 0), "lost");
    s.clock.set(at(10, 7, 0));
    let mut s = s.restart(at(10, 8, 0));
    s.batch(at(10, 8, 0), vec![note("next run")]);
    let (events, missing) = finish(s);
    assert_eq!(events, ["10:00:00 before", "10:05:00 disk stopped", "10:07:00 dropped 2", "10:08:00 next run"]);
    assert_eq!(missing, 2);
}

/// The summary of the session (the session list) has the last count of lost records, with the ones
/// that the disk window skipped and that only the close adds.
#[test]
fn the_summary_has_the_count_of_the_lost_records_after_the_close() {
    for (free, lost) in [(NORMAL, 3), (events_only(), 4), (stopped(), 5)] {
        let mut s = SyncWriter::new(at(9, 0, 0));
        step(&mut s, free, at(10, 0, 0), "a sample and a note");
        s.queue_dropped.store(3, Ordering::Relaxed);
        s.w.finish(Some(serde_json::json!({"ticks": 7}))).unwrap();
        assert_eq!(read::summary(&s.dir()), Some(serde_json::json!({"ticks": 7, "dropped_records": lost})), "free {free}");
    }
}

/// Midnight in the window: the start of the window goes to the file of the new day.
#[test]
fn a_disk_window_over_midnight_keeps_its_start_time() {
    let mut s = SyncWriter::new(at(9, 0, 0));
    step(&mut s, NORMAL, at(23, 0, 0), "before");
    step(&mut s, stopped(), at(23, 30, 0), "lost");
    step(&mut s, NORMAL, t(2026, 4, 3, 1, 0, 0), "after");
    let (events, missing) = finish(s);
    assert_eq!(events, ["23:00:00 before", "23:30:00 disk stopped", "01:00:00 disk normal", "01:00:00 dropped 2", "01:00:00 after"]);
    assert_eq!(missing, 2);
}

/// The clock steps back 30 days while the writer has own events to write: they go to the file of
/// the new day, as each other line, not to the open file of the future day.
#[test]
fn own_events_after_a_clock_step_back_go_to_the_file_of_the_new_day() {
    let (ahead, back) = (t(2026, 5, 2, 10, 0, 0), at(10, 0, 5));
    // (case, free space at `ahead`, free space of a batch before the close, own events of the new day)
    let rows: [(&str, u64, Option<u64>, &[&str]); 4] = [
        ("a count before a batch", NORMAL, Some(NORMAL), &["dropped 3"]),
        ("a new mode before a batch", NORMAL, Some(events_only()), &["disk events_only", "dropped 3"]),
        ("a count at the close", NORMAL, None, &["dropped 3"]),
        ("a held start at the close", stopped(), None, &["disk stopped", "dropped 5"]),
    ];
    for (case, free, batch, want) in rows {
        let mut s = SyncWriter::new(at(9, 0, 0));
        s.batch(ahead, vec![note("ahead")]);
        step(&mut s, free, ahead, "ahead too");
        s.queue_dropped.store(3, Ordering::Relaxed);
        s.clock.set(back);
        if let Some(free) = batch {
            s.free.store(free, Ordering::Relaxed);
            s.batch(back, vec![note("back")]);
        }
        s.w.finish(None).unwrap();
        let own = |day: &str| -> Vec<String> {
            let text = std::fs::read_to_string(s.dir().join(format!("events-{day}.jsonl"))).unwrap_or_default();
            let lines = text.lines().map(|l| shown(&serde_json::from_str(l).unwrap()));
            lines.map(|l| l[9..].to_owned()).filter(|l| l.starts_with("disk") || l.starts_with("dropped")).collect()
        };
        assert_eq!(own("20260502"), [""; 0], "{case}: in the future day file");
        assert_eq!(own("20260402"), want, "{case}");
    }
}
