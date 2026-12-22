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

/// The stored events in file order.
fn shown(w: &Writer) -> Vec<String> {
    let what = |e: &Envelope| match &e.rec {
        Record::Event(EventKind::Note { .. }) => "note".into(),
        Record::Event(EventKind::DiskPressure { mode, .. }) => format!("disk {mode}"),
        Record::Event(EventKind::DroppedRecords { count }) => format!("dropped {count}"),
        other => format!("{other:?}"),
    };
    events(w).iter().map(what).collect()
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

/// The events file fails when the space is back. Both ends of the window stay held, are written once
/// when the file works, and are not counted as lost.
#[test]
fn a_held_event_waits_for_the_events_file_and_is_written_once() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let mut w = writer(d.path(), &rt);
    note(&mut w, "before");
    w.flush_all();
    set_mode(&mut w, 0);
    note(&mut w, "skipped");
    breaks_events_file(&mut w);
    set_mode(&mut w, u64::MAX);
    assert_eq!((w.held.len(), w.io_lost), (2, 0));

    w.retry.clear(); // the backoff is over
    w.maintain();
    w.maintain();
    assert!(w.held.is_empty());
    assert_eq!(shown(&w), ["note", "disk stopped", "disk normal", "dropped 1"]);
}

/// The run stops while the events file waits for its next try: the last events do not wait for it.
#[test]
fn the_close_tries_the_events_file_also_before_its_next_try() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let mut w = writer(d.path(), &rt);
    note(&mut w, "before");
    w.flush_all();
    set_mode(&mut w, 0);
    note(&mut w, "skipped");
    breaks_events_file(&mut w);
    set_mode(&mut w, u64::MAX);
    let retry = w.retry.get_mut(&Stream::Events).expect("the events file is in its backoff");
    retry.at += std::time::Duration::from_secs(3600); // the backoff cannot end in this test
    w.finish(None).unwrap();
    assert_eq!(shown(&w), ["note", "disk stopped", "disk normal", "dropped 1"]);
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

/// The bound is full when the events file works again: the held events go to the file first, so
/// the end of the window is not dropped (review 0598 r2 n1).
#[test]
fn the_end_of_a_window_is_written_when_the_bound_is_full() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let mut w = writer(d.path(), &rt);
    let events_only = w.cfg.min_free_bytes - 1;
    let file = w.dir.join(crate::stream_file_name(Stream::Events, w.hooks.clock.now().date_naive()));
    fs::create_dir(&file).unwrap(); // the open fails
    set_mode(&mut w, events_only);
    while w.held.len() < HELD_MAX {
        let free = if w.mode == DiskMode::Stopped { events_only } else { 0 };
        set_mode(&mut w, free);
    }
    assert_eq!((w.mode, w.io_lost), (DiskMode::Stopped, 0), "a window is open and nothing is lost yet");

    fs::remove_dir(&file).unwrap(); // the events file works again
    w.retry.clear();
    set_mode(&mut w, u64::MAX);
    let shown = shown(&w);
    assert_eq!((shown.len(), shown.last().map(String::as_str), w.io_lost), (HELD_MAX + 1, Some("disk normal"), 0), "{shown:?}");
}

/// The run stops while a gzip holds the events file of today. The service manager ends the process
/// soon, so the stop does not wait for the file: `summary.json` is there, with the count of the
/// records that could not go to that file (review 0598 r2 n2).
#[test]
fn a_stop_does_not_wait_for_a_file_under_gzip() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    let mut w = writer(d.path(), &rt);
    let secs = std::time::Duration::from_secs;
    (w.hooks.open_wait, w.hooks.close_wait) = (secs(20), secs(0));
    let dir = w.dir.clone();
    let file = dir.join(crate::stream_file_name(Stream::Events, w.hooks.clock.now().date_naive()));
    fs::write(&file, "").unwrap();
    let gzip = crate::claim::claim(&file).unwrap().expect("nobody holds the file");
    let last = crate::queued::Queued::now(Record::Event(EventKind::Stop { reason: "signal".into() }), w.hooks.clock.as_ref());
    let close = crate::finish(w, vec![last], Some(serde_json::json!({})));
    let closed = rt.block_on(async { tokio::time::timeout(secs(5), close).await });
    rt.shutdown_background();
    assert!(closed.is_ok_and(|res| res.is_ok()), "the stop waited for the gzip");
    assert_eq!(read::summary(&dir), Some(serde_json::json!({"dropped_records": 1})));
    drop(gzip);
}
