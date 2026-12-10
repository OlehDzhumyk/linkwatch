//! Task 0497 f2 (arch review B): one clock step forward (bad RTC, a typo in `date -s`, a bad NTP
//! source) sent every later line to the day file of the future day, for the rest of the run and
//! for each later run, and that file was never closed. Now a day file more than one day after
//! the day of a record is a clock step: the writer closes and compresses it and goes on in
//! today's file; a reopen does not continue it. fs_d07 (a 2 s step back) stays as it is.

use super::*;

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
    assert_eq!(compressed(&mut finished, 2).await, day_files(&dir, "20260201"), "the future day files are not closed and compressed");
    h.close(serde_json::json!({})).await.unwrap();

    for (today, ahead) in day_files(&dir, "20260102").iter().zip(day_files(&dir, "20260201")) {
        assert!(!ahead.exists() && compress::gz_path(&ahead).exists(), "{ahead:?} is not compressed");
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
    wait_feed(&mut feed, 1).await;
    h.close(serde_json::json!({})).await.unwrap();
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
