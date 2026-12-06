//! A writer that is late (a slow disk holds its thread): every line keeps the time of its send,
//! and the files stay in time order (task 0287).

use super::*;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc as sync_mpsc;

/// A disk check that holds the writer thread once, after [`HeldDiskCheck::arm`]. The disk check
/// runs first in every batch and in the periodic work.
struct HeldDiskCheck {
    armed: Arc<AtomicBool>,
    entered: Option<sync_mpsc::Receiver<()>>,
    release: sync_mpsc::Sender<()>,
}

impl HeldDiskCheck {
    fn new() -> (Self, FreeSpaceFn) {
        let ((entered_tx, entered), (release, release_rx)) = (sync_mpsc::channel(), sync_mpsc::channel());
        let gate = Mutex::new(Some((entered_tx, release_rx)));
        let armed = Arc::new(AtomicBool::new(false));
        let armed2 = armed.clone();
        let free_space: FreeSpaceFn = Arc::new(move |_: &Path| {
            if armed2.load(Ordering::SeqCst)
                && let Some((entered, release)) = gate.lock().unwrap().take()
            {
                let _ = entered.send(());
                let _ = release.recv();
            }
            Some(u64::MAX)
        });
        (Self { armed, entered: Some(entered), release }, free_space)
    }

    fn arm(&self) {
        self.armed.store(true, Ordering::SeqCst);
    }

    async fn wait_held(&mut self) {
        let entered = self.entered.take().expect("held once");
        let held = tokio::task::spawn_blocking(move || entered.recv_timeout(Duration::from_secs(10))).await.unwrap();
        assert!(held.is_ok(), "the writer reached the disk check");
    }

    fn release(&self) {
        self.release.send(()).unwrap();
    }
}

fn notes_of(dir: &Path) -> Vec<Envelope> {
    read::iter(dir, Stream::Events).collect()
}

/// Audit F5 (task 0287): the writer can write a record seconds after it was sent (a slow disk
/// holds the writer thread). The line keeps the wall time and the monotonic time of the send,
/// so the 5 s windows of the host events (carrier loss, clock jump, driver reset) still match.
#[tokio::test]
async fn a_line_keeps_the_time_of_its_send_when_the_writer_is_late() {
    let d = tempfile::tempdir().unwrap();
    let sent_at = t(2026, 3, 1, 12, 0, 10);
    let clock = TestClock::at(sent_at);
    let (mut held, free_space) = HeldDiskCheck::new();
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), Live::new(), Hooks { free_space, ..hooks(clock.clone()) }).await.unwrap();
    held.arm();
    h.send(note("carrier lost"));
    let sent_mono = crate::clock::mono_ns();
    held.wait_held().await;
    clock.set(sent_at + chrono::Duration::seconds(3));
    held.release();
    h.close(serde_json::json!({})).await.unwrap();
    let env = notes_of(&d.path().join("s"))
        .into_iter()
        .find(|e| matches!(&e.rec, Record::Event(EventKind::Note { text }) if text == "carrier lost"))
        .expect("the note is written");
    assert_eq!(env.ts, sent_at, "the wall time of the send, not of the write");
    assert!(env.mono_ns <= sent_mono, "the monotonic time of the send: {} > {sent_mono}", env.mono_ns);
}

/// Second-family review of task 0287 (must 2): the writer's own `DroppedRecords` event, written
/// before the late batch, must not get a later time than the batch. A file out of time order
/// makes the merge of samples and events (`ByTime`) deliver events late.
#[tokio::test]
async fn the_events_file_stays_in_time_order_when_a_late_batch_reports_drops() {
    let d = tempfile::tempdir().unwrap();
    let sent_at = t(2026, 3, 1, 12, 0, 10);
    let clock = TestClock::at(sent_at);
    let (mut held, free_space) = HeldDiskCheck::new();
    let small = Storage { queue: 2, ..cfg() };
    let (h, _) = open_with(d.path(), meta("s"), &small, Live::new(), Hooks { free_space, ..hooks(clock.clone()) }).await.unwrap();
    held.arm();
    for i in 0..6 {
        h.send(note(&i.to_string()));
    }
    held.wait_held().await;
    clock.set(sent_at + chrono::Duration::seconds(3));
    held.release();
    h.close(serde_json::json!({})).await.unwrap();
    let events = notes_of(&d.path().join("s"));
    assert!(events.iter().any(|e| matches!(e.rec, Record::Event(EventKind::DroppedRecords { .. }))), "{events:?}");
    assert!(events.windows(2).all(|w| w[0].ts <= w[1].ts && w[0].mono_ns <= w[1].mono_ns), "{events:#?}");
}

/// Second-family review of task 0287, round 2: the same for the periodic work. A slow disk holds
/// it while records queue up and drop; its `DroppedRecords` event must not come after them in time.
#[tokio::test]
async fn the_events_file_stays_in_time_order_when_the_periodic_work_is_late() {
    let d = tempfile::tempdir().unwrap();
    let sent_at = t(2026, 3, 1, 12, 0, 10);
    let clock = TestClock::at(sent_at);
    let (mut held, free_space) = HeldDiskCheck::new();
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let small = Storage { queue: 2, ..cfg() };
    let (h, _) = open_with(d.path(), meta("s"), &small, live, Hooks { free_space, ..hooks(clock.clone()) }).await.unwrap();
    h.send(note("early"));
    wait_feed(&mut feed, 1).await;
    // Nothing is queued now: the next disk check is the periodic work (once a second).
    held.arm();
    held.wait_held().await;
    for i in 0..6 {
        h.send(note(&i.to_string()));
    }
    clock.set(sent_at + chrono::Duration::seconds(3));
    held.release();
    h.close(serde_json::json!({})).await.unwrap();
    let events = notes_of(&d.path().join("s"));
    assert!(events.iter().any(|e| matches!(e.rec, Record::Event(EventKind::DroppedRecords { .. }))), "{events:?}");
    assert!(events.windows(2).all(|w| w[0].ts <= w[1].ts && w[0].mono_ns <= w[1].mono_ns), "{events:#?}");
}

/// Second-family review of task 0287 (must 1): a record sent before midnight can reach the
/// writer after the periodic work closed its day file and started to compress it. It goes to
/// the next day, as after a clock step back: the file in compression is not opened again.
#[tokio::test]
async fn a_late_record_of_a_rotated_day_goes_to_the_next_day() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 3, 1, 23, 59, 58));
    let (mut held, free_space) = HeldDiskCheck::new();
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, Hooks { free_space, ..hooks(clock.clone()) }).await.unwrap();
    h.send(note("early"));
    wait_feed(&mut feed, 1).await;
    // Nothing is queued now: the next disk check is the periodic work (once a second).
    held.arm();
    held.wait_held().await;
    clock.set(t(2026, 3, 1, 23, 59, 59));
    h.send(note("late"));
    clock.set(t(2026, 3, 2, 0, 0, 1));
    held.release();
    h.close(serde_json::json!({})).await.unwrap();
    let next_day = fs::read_to_string(d.path().join("s").join("events-20260302.jsonl")).unwrap_or_default();
    assert!(next_day.contains("\"late\""), "the late note is in the file of the next day: {next_day:?}");
    let texts: Vec<String> = notes_of(&d.path().join("s"))
        .into_iter()
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::Note { text }) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["early", "late"]);
}
