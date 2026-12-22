//! Task 0598 (arch review B f5): the session shows that recording stopped on a full disk, for how
//! long, and how many records are missing. The state table is in `writer/disk_window.rs`.

use super::*;

/// A store with a disk whose free space the test sets.
struct Rig {
    d: tempfile::TempDir,
    clock: Arc<TestClock>,
    free: Arc<AtomicU64>,
    live: Live,
    feed: broadcast::Receiver<Arc<Envelope>>,
    h: StoreHandle,
}

const NORMAL: u64 = u64::MAX;

fn events_only() -> u64 {
    cfg().min_free_bytes - 1
}

fn stopped() -> u64 {
    cfg().critical_free_bytes - 1
}

impl Rig {
    async fn open() -> Self {
        let d = tempfile::tempdir().unwrap();
        let clock = TestClock::at(t(2026, 4, 2, 10, 0, 0));
        let free = Arc::new(AtomicU64::new(NORMAL));
        let live = Live::new();
        let feed = live.feed.subscribe();
        let h = Self::store(&d, &clock, &free, &live).await;
        Self { d, clock, free, live, feed, h }
    }

    async fn store(d: &tempfile::TempDir, clock: &Arc<TestClock>, free: &Arc<AtomicU64>, live: &Live) -> StoreHandle {
        let f = free.clone();
        let hk = Hooks { free_space: Arc::new(move |_| Some(f.load(Ordering::Relaxed))), ..hooks(clock.clone()) };
        open_with(d.path(), meta("s"), &cfg(), live.clone(), hk).await.unwrap().0
    }

    /// Sets the free space and the time, sends a sample and a note, and waits until the writer had
    /// them. Both are sent with no await between, so they are one batch.
    async fn step(&mut self, free: u64, at: DateTime<Utc>, text: &str) {
        self.free.store(free, Ordering::Relaxed);
        self.clock.set(at);
        self.h.send(sample());
        self.h.send(note(text));
        loop {
            let e = wait_feed(&mut self.feed, 1).await.remove(0);
            if matches!(&e.rec, Record::Event(EventKind::Note { text: t }) if t == text) {
                return;
            }
        }
    }

    /// Closes the store; gives the stored events in file order as `HH:MM:SS what`, and the count of
    /// the `seq` numbers that are in no file.
    async fn close(self) -> (Vec<String>, u64) {
        self.h.close(serde_json::json!({})).await.unwrap();
        let dir = self.d.path().join("s");
        let seqs = all_seqs(&dir);
        let missing = seqs.last().map_or(0, |last| last + 1 - seqs.len() as u64);
        let events: Vec<Envelope> = read::iter(&dir, Stream::Events).collect();
        assert!(events.windows(2).all(|w| w[0].seq < w[1].seq && w[0].ts <= w[1].ts), "out of order: {events:#?}");
        let reported: u64 = events.iter().map(dropped).sum();
        assert_eq!(self.live.snapshot().dropped_records, reported, "the live total and the events differ");
        (events.iter().map(shown).collect(), missing)
    }
}

fn dropped(e: &Envelope) -> u64 {
    if let Record::Event(EventKind::DroppedRecords { count }) = e.rec { count } else { 0 }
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

#[tokio::test]
async fn a_full_disk_leaves_its_start_its_end_and_the_count_of_missing_records() {
    let mut r = Rig::open().await;
    r.step(NORMAL, at(10, 0, 0), "before").await;
    r.step(stopped(), at(10, 5, 0), "lost").await;
    r.step(stopped(), at(10, 6, 0), "lost too").await;
    r.step(NORMAL, at(11, 0, 0), "after").await;
    let (events, missing) = r.close().await;
    assert_eq!(events, ["10:00:00 before", "10:05:00 disk stopped", "11:00:00 disk normal", "11:00:00 dropped 4", "11:00:00 after"]);
    assert_eq!(missing, 4);
}

/// The disk fills two times, and the first window goes through `events_only` on both sides.
#[tokio::test]
async fn each_disk_window_has_its_own_events_and_its_own_count() {
    let mut r = Rig::open().await;
    r.step(events_only(), at(10, 0, 0), "low").await;
    r.step(stopped(), at(10, 5, 0), "lost").await;
    r.step(events_only(), at(10, 10, 0), "low again").await;
    r.step(NORMAL, at(10, 15, 0), "after 1").await;
    r.step(stopped(), at(10, 20, 0), "lost 2").await;
    r.step(NORMAL, at(10, 25, 0), "after 2").await;
    let (events, missing) = r.close().await;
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
#[tokio::test]
async fn a_run_that_stops_on_a_full_disk_reports_the_window_at_close() {
    let mut r = Rig::open().await;
    r.step(NORMAL, at(10, 0, 0), "before").await;
    r.step(stopped(), at(10, 5, 0), "lost").await;
    r.clock.set(at(10, 7, 0));
    r.h.close(serde_json::json!({})).await.unwrap();
    r.clock.set(at(10, 8, 0));
    r.h = Rig::store(&r.d, &r.clock, &Arc::new(AtomicU64::new(NORMAL)), &r.live).await;
    r.h.send(note("next run"));
    let (events, missing) = r.close().await;
    assert_eq!(events, ["10:00:00 before", "10:05:00 disk stopped", "10:07:00 dropped 2", "10:08:00 next run"]);
    assert_eq!(missing, 2);
}

/// Midnight in the window: the start of the window goes to the file of the new day.
#[tokio::test]
async fn a_disk_window_over_midnight_keeps_its_start_time() {
    let mut r = Rig::open().await;
    r.step(NORMAL, at(23, 0, 0), "before").await;
    r.step(stopped(), at(23, 30, 0), "lost").await;
    r.step(NORMAL, t(2026, 4, 3, 1, 0, 0), "after").await;
    let (events, missing) = r.close().await;
    assert_eq!(events, ["23:00:00 before", "23:30:00 disk stopped", "01:00:00 disk normal", "01:00:00 dropped 2", "01:00:00 after"]);
    assert_eq!(missing, 2);
}
