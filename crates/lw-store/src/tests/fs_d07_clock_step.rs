//! Task 0497 f2 (arch review B): one clock step forward (bad RTC, a typo in `date -s`, a bad NTP
//! source) sent every later line to the day file of the future day, for the rest of the run and
//! for each later run, and that file was never closed. Now a day file more than one day after
//! the day of a record is a clock step: the writer closes it plain and goes on in today's file;
//! the next open compresses it and does not continue it. fs_d07 (a 2 s step back) stays as it is.

use super::*;
use std::sync::atomic::AtomicUsize;

/// The notes in the order the writer wrote them (seq); the reader gives time order, and the
/// lines of the step forward have the later time.
fn notes(dir: &Path) -> Vec<String> {
    let mut v: Vec<(u64, String)> = read::iter(dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::Note { text }) => Some((e.seq, text)),
            _ => None,
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, t)| t).collect()
}

/// The files the compressor finished within 10 s, until `n` arrived, sorted.
async fn compressed(finished: &mut mpsc::UnboundedReceiver<PathBuf>, n: usize) -> Vec<PathBuf> {
    let mut got = Vec::new();
    while got.len() < n {
        match tokio::time::timeout(Duration::from_secs(10), finished.recv()).await {
            Ok(Some(p)) => got.push(p),
            _ => break,
        }
    }
    got.sort();
    got
}

fn day_files(dir: &Path, day: &str) -> Vec<PathBuf> {
    ["events", "samples"].iter().map(|s| dir.join(format!("{s}-{day}.jsonl"))).collect()
}

#[tokio::test]
async fn fs_d07_a_clock_step_forward_and_back_closes_the_future_day_and_goes_on_today() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    let clock = TestClock::at(t(2026, 1, 2, 10, 0, 0));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (done, mut finished) = mpsc::unbounded_channel();
    let hk = Hooks { compress: reporting_compressor(done.clone()), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live.clone(), hk).await.unwrap();
    h.send(note("before"));
    h.send(sample());
    wait_feed(&mut feed, 2).await;

    clock.set(t(2026, 2, 1, 10, 0, 0)); // 30 days ahead for one minute
    h.send(note("ahead"));
    h.send(sample());
    wait_feed(&mut feed, 2).await;

    clock.set(t(2026, 1, 2, 10, 1, 5));
    h.send(note("after"));
    h.send(sample());
    wait_note(&mut feed, "after").await;
    h.close(serde_json::json!({})).await.unwrap();
    // Review 0497 f1: no file a step closed is compressed in the run; the next open does it.
    assert!(finished.try_recv().is_err(), "a day file was compressed during the run");

    for (today, ahead) in day_files(&dir, "20260102").iter().zip(day_files(&dir, "20260201")) {
        assert!(ahead.exists() && !compress::gz_path(&ahead).exists(), "{ahead:?} is not closed plain");
        assert!(fs::read_to_string(today).unwrap().contains(if today.ends_with("events-20260102.jsonl") { "after" } else { "eth0" }));
    }
    let got = notes(&dir);
    assert_eq!(got.len(), 4, "{got:?}");
    assert_eq!([&got[0], &got[1], &got[3]], ["before", "ahead", "after"]);
    assert!(got[2].starts_with("clock stepped back from 2026-02-01 to 2026-01-02"), "{got:?}");
    assert!(!fs::read_to_string(&day_files(&dir, "20260102")[0]).unwrap().contains("ahead"));

    // A reopen goes on in today's file, not in the future day.
    clock.set(t(2026, 1, 2, 10, 2, 0));
    let (h, _) =
        open_with(d.path(), meta("s"), &cfg(), live, Hooks { compress: reporting_compressor(done), ..hooks(clock) }).await.unwrap();
    h.send(note("reopened"));
    wait_note(&mut feed, "reopened").await;
    assert_eq!(compressed(&mut finished, 2).await, day_files(&dir, "20260201"), "the open does not compress the future day files");
    h.close(serde_json::json!({})).await.unwrap();
    for ahead in day_files(&dir, "20260201") {
        assert!(!ahead.exists() && compress::gz_path(&ahead).exists(), "{ahead:?} is not compressed");
    }
    assert!(fs::read_to_string(&day_files(&dir, "20260102")[0]).unwrap().contains("reopened"), "the reopen did not write today");
    assert!(day_files(&dir, "20260201").iter().all(|p| !p.exists()), "the reopen wrote the future day");
    let seqs = all_seqs(&dir);
    assert_eq!(seqs, (0..seqs.len() as u64).collect::<Vec<_>>(), "a line was lost or doubled");
}

/// Hard case: a future day file found at open (a run before this fix, or a crash during the
/// step) is not continued: it is compressed, and seq goes on after its last line.
#[tokio::test]
async fn fs_d07_a_future_day_file_found_at_open_is_closed_and_today_goes_on() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    fs::create_dir_all(&dir).unwrap();
    let ahead = dir.join("events-20270301.jsonl");
    fs::write(&ahead, "{\"v\":1,\"seq\":5}\n").unwrap();
    let clock = TestClock::at(t(2026, 1, 2, 10, 0, 0));
    let (done, mut finished) = mpsc::unbounded_channel();
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let hk = Hooks { compress: reporting_compressor(done), ..hooks(clock) };
    let (h, info) = open_with(d.path(), meta("s"), &cfg(), live, hk).await.unwrap();
    assert_eq!(info.next_seq, 6);
    h.send(note("today"));
    wait_feed(&mut feed, 1).await;
    assert_eq!(compressed(&mut finished, 1).await, vec![ahead.clone()], "the future day file is not compressed");
    h.close(serde_json::json!({})).await.unwrap();
    assert!(fs::read_to_string(dir.join("events-20260102.jsonl")).unwrap().contains("today"));
    assert!(!ahead.exists() && compress::gz_path(&ahead).exists());
}

/// Hard case: a real date change at midnight is not a step: no step note, the old day rotates.
#[tokio::test]
async fn fs_d07_midnight_is_not_a_clock_step() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 1, 2, 23, 59, 59));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hooks(clock.clone())).await.unwrap();
    h.send(note("late"));
    wait_feed(&mut feed, 1).await;
    clock.set(t(2026, 1, 3, 0, 0, 1));
    h.send(note("next"));
    wait_feed(&mut feed, 1).await;
    // A step forward that stays: the clock says it is that day, so it is no step either.
    clock.set(t(2026, 2, 3, 0, 0, 1));
    h.send(note("stays"));
    wait_feed(&mut feed, 1).await;
    h.close(serde_json::json!({})).await.unwrap();
    let dir = d.path().join("s");
    assert_eq!(notes(&dir), ["late", "next", "stays"]);
    assert!(fs::read_to_string(dir.join("events-20260203.jsonl")).unwrap().contains("stays"));
}

/// Reads the feed until the note `text` arrives; gives its seq.
async fn wait_note(feed: &mut broadcast::Receiver<Arc<Envelope>>, text: &str) -> u64 {
    loop {
        let e = tokio::time::timeout(Duration::from_secs(5), feed.recv()).await.expect("feed timeout").expect("feed closed");
        if matches!(&e.rec, Record::Event(EventKind::Note { text: t }) if t == text) {
            return e.seq;
        }
    }
}

/// A compressor that counts its calls and holds the first one complete, before the rename,
/// until the test drops the sender of `gate`.
fn holding_compressor(held: mpsc::UnboundedSender<PathBuf>, gate: std::sync::mpsc::Receiver<()>, calls: Arc<AtomicUsize>) -> CompressFn {
    let gate = Mutex::new(gate);
    Arc::new(move |path| {
        let first = calls.fetch_add(1, Ordering::SeqCst) == 0;
        compress::compress_observed(path, &|at| {
            if first && at == compress::Stage::Written {
                let _ = held.send(path.to_path_buf());
                let _ = gate.lock().unwrap().recv();
            }
        })
    })
}

/// Review 0497 r1 f1, the mirror case: a correct clock steps back 30 days (a typo in `date -s`)
/// and returns a few seconds later. The day file of today was compressed at the step, and the
/// return wrote into the file under compression: the compression then removed it, and every
/// later line of the day went to a removed file. Now no step file is compressed in this run.
#[tokio::test]
async fn fs_d07_a_clock_step_back_and_return_writes_every_line_to_todays_file() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    let clock = TestClock::at(t(2026, 3, 1, 10, 0, 0));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (held_tx, mut held) = mpsc::unbounded_channel();
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let calls = Arc::new(AtomicUsize::new(0));
    let hk = Hooks { compress: holding_compressor(held_tx, gate, calls.clone()), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hk).await.unwrap();
    h.send(sample());
    h.send(note("before"));
    wait_note(&mut feed, "before").await;

    clock.set(t(2026, 1, 30, 10, 0, 0)); // 30 days back
    h.send(sample());
    h.send(note("back"));
    wait_note(&mut feed, "back").await;
    // A compression of a day file that started at the step holds before its end now.
    let _ = tokio::time::timeout(Duration::from_secs(2), held.recv()).await;

    clock.set(t(2026, 3, 1, 10, 0, 5));
    h.send(sample());
    h.send(note("after"));
    wait_note(&mut feed, "after").await;
    drop(release);
    h.send(sample());
    h.send(note("later"));
    let last = wait_note(&mut feed, "later").await;
    h.close(serde_json::json!({})).await.unwrap();

    assert_eq!(all_seqs(&dir), (0..=last).collect::<Vec<_>>(), "a line was lost or doubled");
    let events = fs::read_to_string(dir.join("events-20260301.jsonl")).unwrap_or_default();
    assert!(events.contains("after") && events.contains("later"), "the lines after the return are not in today's file");
    let samples = fs::read_to_string(dir.join("samples-20260301.jsonl")).unwrap_or_default();
    assert_eq!(samples.lines().count(), 3, "the samples of today are not in today's file");
    assert_eq!(calls.load(Ordering::SeqCst), 0, "a day file was compressed during the run");
}

/// The samples on disk (plain and gz) of the day `day`, as `YYYY-MM-DD`.
fn samples_of(dir: &Path, day: &str) -> usize {
    read::iter(dir, Stream::Samples).filter(|e| e.ts.date_naive().to_string() == day).count()
}

/// Review 0497 r2 f1: a start with a past clock (dead RTC battery, no saved clock) found the real
/// today's files a step ahead and queued their gzip at open. The clock correction then sent the
/// rest of the day into the file under gzip: the gzip removed it, every later line was lost.
#[tokio::test]
async fn fs_d07_a_start_with_a_past_clock_keeps_every_line_of_today() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    let clock = TestClock::at(t(2026, 3, 1, 10, 0, 0));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live.clone(), hooks(clock.clone())).await.unwrap();
    h.send(sample());
    h.send(note("first run"));
    wait_note(&mut feed, "first run").await;
    h.close(serde_json::json!({})).await.unwrap();

    clock.set(t(2026, 1, 30, 10, 0, 0)); // the next start has a past clock
    let (held_tx, mut held) = mpsc::unbounded_channel();
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let hk = Hooks { compress: holding_compressor(held_tx, gate, Arc::new(AtomicUsize::new(0))), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hk).await.unwrap();
    let under_gzip = tokio::time::timeout(Duration::from_secs(5), held.recv()).await.expect("no gzip at open");
    assert!(under_gzip.is_some_and(|p| p.to_string_lossy().contains("20260301")));

    clock.set(t(2026, 3, 1, 10, 0, 30)); // NTP corrects the clock
    h.send(sample());
    h.send(note("corrected"));
    // The writer waits for the gzip now; before the fix it wrote at once.
    let _ = tokio::time::timeout(Duration::from_secs(1), wait_note(&mut feed, "corrected")).await;
    drop(release);
    h.send(sample());
    h.send(note("later"));
    let last = wait_note(&mut feed, "later").await;
    h.close(serde_json::json!({})).await.unwrap();

    assert_eq!(all_seqs(&dir), (0..=last).collect::<Vec<_>>(), "a line was lost or doubled");
    assert_eq!(samples_of(&dir, "2026-03-01"), 3, "the samples of today are not all on disk");
}

/// Review 0497 r2 f2: midnight queues the gzip of the day D; a step back closes D+1, and a return
/// to D inside the gzip opened the file under gzip.
#[tokio::test]
async fn fs_d07_a_return_to_a_day_under_gzip_loses_no_line() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    let clock = TestClock::at(t(2026, 3, 1, 23, 59, 58));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (held_tx, mut held) = mpsc::unbounded_channel();
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let hk = Hooks { compress: holding_compressor(held_tx, gate, Arc::new(AtomicUsize::new(0))), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hk).await.unwrap();
    h.send(note("day"));
    wait_note(&mut feed, "day").await;
    clock.set(t(2026, 3, 2, 0, 0, 1));
    h.send(note("midnight"));
    wait_note(&mut feed, "midnight").await;
    tokio::time::timeout(Duration::from_secs(5), held.recv()).await.expect("no gzip at midnight");

    clock.set(t(2026, 1, 30, 0, 0, 2)); // 30 days back
    h.send(note("back"));
    wait_note(&mut feed, "back").await;
    clock.set(t(2026, 3, 1, 23, 59, 59)); // a wrong correction lands on the day under gzip
    h.send(note("return"));
    let _ = tokio::time::timeout(Duration::from_secs(1), wait_note(&mut feed, "return")).await;
    drop(release);
    h.send(note("later"));
    let last = wait_note(&mut feed, "later").await;
    h.close(serde_json::json!({})).await.unwrap();

    assert_eq!(all_seqs(&dir), (0..=last).collect::<Vec<_>>(), "a line was lost or doubled");
}

/// Review 0497 r2 f3: a record stamped before the clock came back (a step ahead of the clock)
/// goes to today's file; it does not open the future day again and make a second step note.
#[tokio::test]
async fn fs_d07_a_record_stamped_before_the_return_goes_to_today() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    let clock = TestClock::at(t(2026, 1, 2, 10, 0, 0));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hooks(clock.clone())).await.unwrap();
    h.send(note("before"));
    wait_note(&mut feed, "before").await;
    clock.set(t(2026, 2, 1, 10, 0, 0));
    h.send(note("ahead"));
    wait_note(&mut feed, "ahead").await;
    clock.set(t(2026, 1, 2, 10, 1, 0));
    h.send(note("back"));
    wait_note(&mut feed, "back").await;

    // A sender stamps a record while the clock is ahead once more; the writer sees it after the
    // clock is back (no await between: the writer task cannot run in between).
    clock.set(t(2026, 2, 1, 10, 1, 1));
    h.send(note("late"));
    clock.set(t(2026, 1, 2, 10, 1, 2));
    h.send(note("after"));
    wait_note(&mut feed, "after").await;
    h.close(serde_json::json!({})).await.unwrap();

    let today = fs::read_to_string(dir.join("events-20260102.jsonl")).unwrap();
    assert!(today.contains("late") && today.contains("after"), "the late record is not in today's file");
    let steps = notes(&dir).iter().filter(|n| n.starts_with("clock stepped back")).count();
    assert_eq!(steps, 1, "{:?}", notes(&dir));
}

/// Reads the feed until a `DroppedRecords` event arrives; gives its count.
async fn wait_drop(feed: &mut broadcast::Receiver<Arc<Envelope>>) -> u64 {
    loop {
        let e = tokio::time::timeout(Duration::from_secs(5), feed.recv()).await.expect("no DroppedRecords").expect("feed closed");
        if let Record::Event(EventKind::DroppedRecords { count }) = e.rec {
            return count;
        }
    }
}

/// Review 0497 r3 f2: a gzip that takes longer than the wait of the writer (`open_wait`). The
/// records of that file are lost, one `DroppedRecords` event gives their true count, and after the
/// gzip a new plain file goes on next to the .gz.
#[tokio::test]
async fn fs_d07_a_gzip_longer_than_the_wait_counts_each_lost_record_once() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    let clock = TestClock::at(t(2026, 3, 1, 10, 0, 0));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live.clone(), hooks(clock.clone())).await.unwrap();
    h.send(note("first run"));
    wait_note(&mut feed, "first run").await;
    h.close(serde_json::json!({})).await.unwrap();

    clock.set(t(2026, 1, 30, 10, 0, 0)); // a past clock: the open queues the gzip of today's file
    let (held_tx, mut held) = mpsc::unbounded_channel();
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let compress = holding_compressor(held_tx, gate, Arc::new(AtomicUsize::new(0)));
    let hk = Hooks { compress, open_wait: Duration::from_millis(200), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hk).await.unwrap();
    tokio::time::timeout(Duration::from_secs(5), held.recv()).await.expect("no gzip at open");

    clock.set(t(2026, 3, 1, 10, 0, 30)); // NTP corrects the clock; the gzip of today goes on
    h.send(note("lost 1"));
    let first = wait_note(&mut feed, "lost 1").await;
    h.send(note("lost 2"));
    let second = wait_note(&mut feed, "lost 2").await;
    drop(release);
    // After the backoff of the failed open, the writer reports the loss in a new plain file.
    let count = wait_drop(&mut feed).await;
    h.send(note("later"));
    let last = wait_note(&mut feed, "later").await;
    h.close(serde_json::json!({})).await.unwrap();

    let on_disk = all_seqs(&dir);
    let lost: Vec<u64> = (0..=last).filter(|s| !on_disk.contains(s)).collect();
    assert_eq!(lost, [first, second], "the lost records are not the ones sent during the gzip");
    assert_eq!(count, lost.len() as u64, "the DroppedRecords count is not the true count");
    let drops = read::iter(&dir, Stream::Events).filter(|e| matches!(e.rec, Record::Event(EventKind::DroppedRecords { .. }))).count();
    assert_eq!(drops, 1, "the loss is not reported once");
    let plain = dir.join("events-20260301.jsonl");
    assert!(compress::gz_path(&plain).exists(), "the gzip of today's file did not end");
    assert!(fs::read_to_string(&plain).unwrap_or_default().contains("later"), "no new plain file next to the .gz");
}

/// Review 0497 r1 f2: a step forward of 2 days or more that stays closes the day file of the old
/// day plain, and nothing compressed it for the rest of the run (weeks), at 1/11 in the budget.
/// Once the clock has stood on the new day for `STEP_SETTLE`, the old day file is compressed: a
/// return to that day is a step again, and a write into a file under gzip waits for it (r2 f1).
#[tokio::test]
async fn fs_d07_a_day_file_left_by_a_step_that_stays_is_compressed_later() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    let clock = TestClock::at(t(2026, 1, 2, 10, 0, 0));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (done, mut finished) = mpsc::unbounded_channel();
    let hk = Hooks { compress: reporting_compressor(done), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hk).await.unwrap();
    h.send(note("before"));
    h.send(sample());
    wait_feed(&mut feed, 2).await;

    clock.set(t(2026, 2, 1, 10, 0, 0)); // 30 days ahead, and it stays
    h.send(note("ahead"));
    h.send(sample());
    wait_feed(&mut feed, 2).await;
    assert!(finished.try_recv().is_err(), "compressed at once: the clock may still return");

    clock.set(t(2026, 2, 1, 11, 30, 0)); // the clock stood on the new day for 90 minutes
    assert_eq!(compressed(&mut finished, 2).await, day_files(&dir, "20260102"), "the old day files are not compressed");
    h.close(serde_json::json!({})).await.unwrap();
    for old in day_files(&dir, "20260102") {
        assert!(!old.exists() && compress::gz_path(&old).exists(), "{old:?} is not compressed");
    }
    let seqs = all_seqs(&dir);
    assert_eq!(seqs, (0..seqs.len() as u64).collect::<Vec<_>>(), "a line was lost or doubled");
}

/// Review 0497 r1 f4 (hard case): a step of exactly 1 day forward is no step (it looks like a
/// midnight): the day file of D is compressed, and the writer goes on in the file of D+1, also for
/// a line of D that comes after a return. No line is lost, no step note is written.
#[tokio::test]
async fn fs_d07_a_step_of_one_day_forward_goes_to_the_next_day_file_and_loses_no_line() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    let clock = TestClock::at(t(2026, 1, 2, 10, 0, 0));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (done, mut finished) = mpsc::unbounded_channel();
    let hk = Hooks { compress: reporting_compressor(done), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hk).await.unwrap();
    h.send(note("before"));
    wait_note(&mut feed, "before").await;
    clock.set(t(2026, 1, 3, 10, 0, 0)); // exactly one day ahead
    h.send(note("next"));
    wait_note(&mut feed, "next").await;
    clock.set(t(2026, 1, 2, 10, 1, 0)); // and back
    h.send(note("back"));
    let last = wait_note(&mut feed, "back").await;
    h.close(serde_json::json!({})).await.unwrap();

    assert_eq!(all_seqs(&dir), (0..=last).collect::<Vec<_>>(), "a line was lost or doubled");
    assert!(notes(&dir).iter().all(|n| !n.starts_with("clock stepped")), "{:?}", notes(&dir));
    let first = dir.join("events-20260102.jsonl");
    assert!(compress::gz_path(&first).exists() && !first.exists(), "the file of D is not compressed");
    assert_eq!(compressed(&mut finished, 1).await.len(), 1);
    let next = fs::read_to_string(dir.join("events-20260103.jsonl")).unwrap();
    assert!(next.contains("next") && next.contains("back"), "the lines after the step are not in the file of D+1");
}

/// Task 0598: the future day files that a step back closed plain are compressed in the same run,
/// once the clock has stood on the earlier day for `STEP_SETTLE`, and not before.
#[tokio::test]
async fn fs_d07_a_future_day_file_is_compressed_during_the_run() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    let clock = TestClock::at(t(2026, 2, 1, 10, 0, 0));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (done, mut finished) = mpsc::unbounded_channel();
    let hk = Hooks { compress: reporting_compressor(done), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hk).await.unwrap();
    h.send(sample());
    h.send(note("ahead"));
    wait_note(&mut feed, "ahead").await;

    clock.set(t(2026, 1, 2, 10, 0, 0)); // the clock was 30 days ahead and is right now
    h.send(sample());
    h.send(note("back"));
    wait_note(&mut feed, "back").await;
    clock.set(t(2026, 1, 2, 10, 50, 0));
    h.send(note("50 minutes"));
    wait_note(&mut feed, "50 minutes").await;
    assert!(finished.try_recv().is_err(), "compressed before the clock stood for an hour");

    clock.set(t(2026, 1, 2, 11, 1, 0));
    assert_eq!(compressed(&mut finished, 2).await, day_files(&dir, "20260201"), "the future day files are not compressed");
    h.send(note("later"));
    let last = wait_note(&mut feed, "later").await;
    h.close(serde_json::json!({})).await.unwrap();
    for ahead in day_files(&dir, "20260201") {
        assert!(!ahead.exists() && compress::gz_path(&ahead).exists(), "{ahead:?} is not compressed");
    }
    assert_eq!(all_seqs(&dir), (0..=last).collect::<Vec<_>>(), "a line was lost or doubled");
}

/// Task 0598, hard case: while the future day file is under gzip, the clock steps back again, and
/// then to the day of that file. The writer waits for the gzip and goes on in a new plain file.
#[tokio::test]
async fn fs_d07_steps_during_the_gzip_of_a_future_day_lose_no_line() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    let clock = TestClock::at(t(2026, 2, 1, 10, 0, 0));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (held_tx, mut held) = mpsc::unbounded_channel();
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let hk = Hooks { compress: holding_compressor(held_tx, gate, Arc::new(AtomicUsize::new(0))), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hk).await.unwrap();
    h.send(note("ahead"));
    wait_note(&mut feed, "ahead").await;
    clock.set(t(2026, 1, 2, 10, 0, 0));
    h.send(note("back"));
    wait_note(&mut feed, "back").await;
    clock.set(t(2026, 1, 2, 11, 1, 0));
    let under_gzip = tokio::time::timeout(Duration::from_secs(10), held.recv()).await.expect("no gzip during the run");
    assert!(under_gzip.is_some_and(|p| p.ends_with("events-20260201.jsonl")));

    clock.set(t(2025, 12, 1, 10, 0, 0));
    h.send(note("back again"));
    wait_note(&mut feed, "back again").await;
    clock.set(t(2026, 2, 1, 10, 0, 5));
    h.send(note("on the day under gzip"));
    let _ = tokio::time::timeout(Duration::from_secs(1), wait_note(&mut feed, "on the day under gzip")).await;
    drop(release);
    h.send(note("later"));
    let last = wait_note(&mut feed, "later").await;
    h.close(serde_json::json!({})).await.unwrap();
    assert_eq!(all_seqs(&dir), (0..=last).collect::<Vec<_>>(), "a line was lost or doubled");
}
