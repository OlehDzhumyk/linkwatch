//! Task 0598: the held events when the free space is back and the events file still fails.

use super::*;
use crate::read;
use crate::writer::log_tests::writer;
use std::collections::HashSet;
use std::fs::{self, File};
use std::path::Path;

fn events(w: &Writer) -> Vec<Envelope> {
    read::iter(&w.dir, Stream::Events).collect()
}

fn set_mode(w: &mut Writer, free: u64) {
    w.hooks.free_space = std::sync::Arc::new(move |_: &Path| Some(free));
    w.last_disk_check = None;
    w.maintain();
}

fn breaks_events_file(w: &mut Writer) {
    let f = w.files.get_mut(&Stream::Events).expect("the events file is open");
    *f.w.get_mut() = File::open(&f.path).unwrap(); // read-only: each write fails from now on
}

fn note(w: &mut Writer, text: &str) {
    let at = crate::queued::stamp(w.hooks.clock.as_ref());
    w.write_own(Record::Event(EventKind::Note { text: text.into() }), at);
}

/// The write of the held start fails when the space is back. It stays held, is written once when the
/// file works, and is not counted as lost.
#[test]
fn a_held_event_waits_for_the_events_file_and_is_written_once() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let mut w = writer(d.path(), &rt);
    note(&mut w, "before");
    w.flush_all();
    set_mode(&mut w, 0);
    breaks_events_file(&mut w);
    set_mode(&mut w, u64::MAX); // the `normal` event is lost here, the held one is not
    assert_eq!((w.held.len(), w.io_lost), (1, 1));

    w.retry.clear(); // the backoff is over
    w.maintain();
    w.maintain();
    assert!(w.held.is_empty());
    let got = events(&w);
    let kinds: Vec<String> =
        got.iter().map(|e| serde_json::to_value(&e.rec).unwrap()).map(|v| format!("{} {}", v["kind"], v["mode"])).collect();
    assert_eq!(kinds, ["\"note\" null", "\"disk_pressure\" \"stopped\"", "\"dropped_records\" null"], "{got:#?}");
    assert!(matches!(got[2].rec, Record::Event(EventKind::DroppedRecords { count: 1 })), "{:?}", got[2]);
}

/// The count of lost records is not lost with its own event: before, a failed flush of the
/// `dropped_records` line left only a count of 1 (that line) for the next report.
#[test]
fn a_dropped_records_event_that_fails_keeps_its_count() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let mut w = writer(d.path(), &rt);
    note(&mut w, "before");
    w.flush_all();
    breaks_events_file(&mut w);
    w.queue_dropped.store(8, Ordering::Relaxed);
    w.maintain();
    w.retry.clear();
    w.maintain();
    let counts: Vec<u64> = events(&w)
        .iter()
        .filter_map(|e| if let Record::Event(EventKind::DroppedRecords { count }) = e.rec { Some(count) } else { None })
        .collect();
    assert_eq!(counts, [8]);
}

/// The events file fails for days while the free space goes up and down: the held events are
/// bounded, the ones over the bound are counted.
#[test]
fn held_events_are_bounded() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let mut w = writer(d.path(), &rt);
    let day = w.hooks.clock.now().date_naive();
    fs::create_dir(w.dir.join(crate::stream_file_name(Stream::Events, day))).unwrap(); // the open fails
    for _ in 0..HELD_MAX + 3 {
        set_mode(&mut w, 0);
        set_mode(&mut w, u64::MAX);
    }
    assert_eq!(w.held.len(), HELD_MAX);
    let seqs: HashSet<u64> = w.held.iter().map(|e| e.seq).collect();
    assert_eq!(seqs.len(), HELD_MAX);
    assert_eq!(w.io_lost, w.next_seq - HELD_MAX as u64, "each event is held or counted");
}
