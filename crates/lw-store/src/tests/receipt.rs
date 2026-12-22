//! The answer of the writer to a sender that waits (task 0607).

use super::sync_writer::SyncWriter;
use super::*;
use crate::queued::Queued;
use crate::receipt::Reply;

fn texts(dir: &Path) -> Vec<String> {
    let events = read::iter(dir, Stream::Events);
    events.filter_map(|e| if let Record::Event(EventKind::Note { text }) = e.rec { Some(text) } else { None }).collect()
}

/// "Yes" only when a reader finds the line; on a full disk "no", and the live view does not have it.
#[test]
fn the_answer_says_if_the_line_is_in_the_file() {
    let now = t(2026, 3, 1, 12, 0, 0);
    let mut s = SyncWriter::new(now);
    let send = |s: &mut SyncWriter, text: &str| {
        let (reply, receipt) = Reply::pair();
        assert_eq!(receipt.now(), Stored::Waiting);
        s.w.process(vec![Queued { reply: Some(reply), ..Queued::now(note(text), s.clock.as_ref()) }]);
        receipt.now()
    };
    assert_eq!(send(&mut s, "a"), Stored::Yes);
    assert_eq!(texts(&s.dir()), ["a"], "flushed before the answer");
    s.free.store(0, Ordering::Relaxed);
    let (lines, _g) = crate::session_id::capture::capture();
    assert_eq!(send(&mut s, "b"), Stored::No);
    let journal = lines.visible();
    assert!(journal.iter().any(|l| l.contains("a mark was not written to the event list")), "{journal:?}");
    assert_eq!(texts(&s.dir()), ["a"]);
    let seen = s.live.seen.lock().unwrap();
    assert!(!seen.events.iter().any(|e| matches!(&e.rec, Record::Event(EventKind::Note { text }) if text == "b")), "{:?}", seen.events);
}

/// A writer that dies with the record in its queue: the sender does not wait for ever.
#[test]
fn a_reply_that_is_dropped_says_no() {
    let (reply, receipt) = Reply::pair();
    drop(reply);
    assert_eq!(receipt.now(), Stored::No);
}

/// A refused record is an error of its sender, not one more lost record in the count.
#[tokio::test]
async fn a_full_queue_and_a_closed_store_refuse_at_once() {
    let d = tempfile::tempdir().unwrap();
    let small = Storage { queue: 1, ..cfg() };
    let live = Live::new();
    let clock = TestClock::at(t(2026, 3, 1, 12, 0, 0));
    let (h, _) = open_with(d.path(), meta("s"), &small, live.clone(), hooks(clock)).await.unwrap();
    // No await here: the writer shares this thread.
    let first = h.send_confirmed(note("first")).unwrap();
    assert_eq!(h.send_confirmed(note("second")).unwrap_err(), NotSent::Full);
    assert_eq!(first.now(), Stored::Waiting);
    h.clone().close(serde_json::json!({})).await.unwrap();
    assert_eq!(first.now(), Stored::Yes);
    assert_eq!(h.send_confirmed(note("third")).unwrap_err(), NotSent::Closed);
    assert_eq!((texts(&d.path().join("s")), live.seen.lock().unwrap().dropped_records), (vec!["first".to_string()], 0));
}
