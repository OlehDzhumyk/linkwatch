//! The tests of the mark intake.

use super::*;
use chrono::TimeZone;

fn t(s: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap() + TimeDelta::seconds(s)
}

fn req(at: i64, ago_s: u32, note: Option<&str>) -> MarkRequest {
    MarkRequest { v: MARK_REQUEST_VERSION, requested_at: t(at), ago_s, note: note.map(Into::into) }
}

/// A desk whose sink keeps the marks.
fn open_desk() -> (Desk, Arc<Mutex<Vec<Mark>>>) {
    let got = Arc::new(Mutex::new(Vec::new()));
    let g = got.clone();
    let d = Desk::new();
    d.open(Arc::new(move |m| {
        g.lock().unwrap().push(m);
        true
    }));
    (d, got)
}

#[test]
fn a_mark_is_at_the_request_time_minus_ago_and_a_double_click_is_one_mark() {
    let (d, got) = open_desk();
    let m = d.accept(&req(0, 30, Some("  call froze ")), MarkSource::Web, t(0)).unwrap();
    assert_eq!((m.at, m.note.as_deref(), m.late, m.source), (t(-30), Some("call froze"), false, MarkSource::Web));
    assert!(m.id.starts_with("m-20260301T115930Z-"), "{}", m.id);
    let again = d.accept(&req(9, 0, None), MarkSource::Web, t(9));
    assert_eq!(again, Err(Refused::Input(MarkRefusal::TooSoon(m.id.clone()))), "the id of the first");
    assert_eq!(d.accept(&req(20, 0, Some(&"x".repeat(201))), MarkSource::Web, t(20)), Err(Refused::Input(MarkRefusal::NoteTooLong)));
    assert_eq!(got.lock().unwrap().len(), 1, "a refused request records nothing");
}

/// Hard case: two marks in the same second (the second one with `ago_s`) are two marks with
/// two ids and two triggers of the same onset; the store keys them `mark-<second>` and `-2`, and
/// holds each until its window ends (`lw_store` tests).
#[test]
fn two_marks_in_the_same_second_are_two_marks_and_two_triggers() {
    let (d, got) = open_desk();
    let a = d.accept(&req(0, 0, None), MarkSource::Web, t(0)).unwrap();
    let b = d.accept(&req(15, 15, None), MarkSource::Cli, t(15)).unwrap();
    assert_eq!(a.at, b.at);
    assert_ne!(a.id, b.id);
    let triggers: Vec<Trigger> = got.lock().unwrap().iter().map(trigger).collect();
    assert_eq!(triggers.len(), 2);
    assert!(triggers.iter().all(|x| x.kind == EvidenceKind::Mark && x.onset == t(0) && x.paths.is_empty()));
    assert_eq!(triggers[0].window(), (t(-120), t(60)));
}

#[test]
fn no_session_no_mark_and_a_request_of_an_hour_ago_is_late() {
    assert_eq!(Desk::new().accept(&req(0, 0, None), MarkSource::Web, t(0)), Err(Refused::NotRunning));
    let (d, _) = open_desk();
    let m = d.accept(&req(0, 0, None), MarkSource::Cli, t(3601)).unwrap();
    assert!(m.late);
    let newer = MarkRequest { v: MARK_REQUEST_VERSION + 1, ..req(100, 0, None) };
    assert_eq!(d.accept(&newer, MarkSource::Cli, t(3700)), Err(Refused::Input(MarkRefusal::NewerVersion)));
}

#[test]
fn the_request_files_are_read_oldest_first_and_every_file_is_deleted() {
    let data = tempfile::tempdir().unwrap();
    assert_eq!(write_request(data.path(), &req(0, 0, None)).unwrap_err().kind(), io::ErrorKind::NotFound, "the CLI makes no dir");
    let dir = in_dir(data.path());
    make_in_dir(&dir).unwrap();
    write_request(data.path(), &req(20, 0, Some("b"))).unwrap();
    write_request(data.path(), &req(0, 0, Some("a"))).unwrap();
    std::fs::write(dir.join("broken.json"), "{not json").unwrap();
    std::fs::write(dir.join("big.json"), vec![b' '; MARK_REQUEST_MAX_BYTES as usize + 1]).unwrap();
    let got: Vec<Option<String>> = read_requests(&dir).into_iter().filter_map(|(_, r)| r).map(|r| r.note).collect();
    assert_eq!(got, [Some("a".to_string()), Some("b".to_string())]);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "read, refused and broken files are all deleted");
}

/// Review 0428 r1 f7: a mark gets an id only when the store of the session takes it. A closed
/// store gives no mark and keeps no gap, so the next request is not "too soon".
#[tokio::test]
async fn a_closed_store_gives_no_mark_and_no_gap() {
    let data = tempfile::tempdir().unwrap();
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(data.path(), &[], crate::config::Config::default()).await;
    let d = Desk::new();
    d.open_store(store_sink(ctx.store.clone(), ctx.live.clone(), None));
    (*ctx.store).clone().close(serde_json::json!({})).await.unwrap();
    assert_eq!(d.accept(&req(0, 0, None), MarkSource::Web, t(0)), Err(Refused::NotRunning), "no 200 for a lost mark");
    d.open(Arc::new(|_| true));
    assert!(d.accept(&req(5, 0, None), MarkSource::Web, t(5)).is_ok(), "the refused request set no gap");
}

/// Review 0428 r1 f7: when the mark task is aborted (a slow stop, a restart), its desk closes.
#[tokio::test]
async fn an_aborted_mark_task_closes_its_desk() {
    static D: Desk = Desk::new();
    let (opened, wait) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(async move {
        let _open = D.open_guarded(Arc::new(|_| Ok(Receipt::stored())));
        let _ = opened.send(());
        std::future::pending::<()>().await
    });
    wait.await.unwrap();
    assert!(D.accept(&req(0, 0, None), MarkSource::Web, t(0)).is_ok(), "open while the task runs");
    task.abort();
    let _ = task.await;
    assert_eq!(D.accept(&req(60, 0, None), MarkSource::Web, t(60)), Err(Refused::NotRunning));
}

/// One request of the CLI at `at`, as [`take_requests`] answers it.
async fn answer(d: &'static Desk, at: i64) -> Option<Outcome> {
    let limit = Instant::now() + std::time::Duration::from_secs(30);
    tokio::task::spawn_blocking(move || outcome_of(d, &req(at, 0, None), limit)).await.unwrap()
}

fn marks_in(data: &Path) -> Vec<String> {
    let events = lw_store::read::iter(&data.join("facts"), crate::model::Stream::Events);
    events.filter_map(|e| if let Record::Event(EventKind::Mark(m)) = e.rec { Some(m.id) } else { None }).collect()
}

/// The id of a mark that a real store wrote in `data`; the session is closed.
pub(super) async fn stored_mark(data: &Path) -> String {
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(data, &[], crate::config::Config::default()).await;
    let d: &'static Desk = Box::leak(Box::default());
    d.open_store(store_sink(ctx.store.clone(), ctx.live.clone(), None));
    let Some(Outcome::Recorded { id }) = answer(d, 0).await else { panic!("no mark") };
    (*ctx.store).clone().close(serde_json::json!({})).await.unwrap();
    id
}

/// Task 0607: the queue is full, so the mark is refused; it makes no gap, so another one of the
/// same moment is a mark when the queue is free. "Recorded" and "merged" name a mark of the file.
#[tokio::test]
async fn a_full_queue_refuses_a_mark_and_the_next_one_is_recorded() {
    let data = tempfile::tempdir().unwrap();
    let mut cfg = crate::config::Config::default();
    cfg.storage.queue = 1;
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(data.path(), &[], cfg).await;
    let d: &'static Desk = Box::leak(Box::default());
    d.open_store(store_sink(ctx.store.clone(), ctx.live.clone(), None));
    // No await from here to the refusal: the writer shares this thread, so the queue stays full.
    while ctx.store.send_confirmed(Record::Event(EventKind::Note { text: "fill".into() })).is_ok() {}
    assert_eq!(outcome_of(d, &req(0, 0, None), Instant::now()), Some(Outcome::Refused));
    assert_eq!(d.accept(&req(0, 0, None), MarkSource::Web, t(0)), Err(Refused::NotRunning), "the web gets 503");

    while ctx.store.send_confirmed(Record::Event(EventKind::Note { text: "free".into() })).is_err() {
        tokio::task::yield_now().await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let Some(Outcome::Recorded { id }) = answer(d, 0).await else { panic!("the queue is free") };
    assert_eq!(marks_in(data.path()), [id.clone()], "in the file at the time of the answer");
    assert_eq!(answer(d, 1).await, Some(Outcome::Merged { id }));
}

/// Task 0607: the disk is full, so no mark is in a file. Neither request says that it is.
#[tokio::test]
async fn a_mark_that_the_store_cannot_write_is_refused_and_nothing_merges_with_it() {
    let data = tempfile::tempdir().unwrap();
    let mut cfg = crate::config::Config::default();
    cfg.storage.critical_free_bytes = u64::MAX;
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(data.path(), &[], cfg).await;
    let d: &'static Desk = Box::leak(Box::default());
    d.open_store(store_sink(ctx.store.clone(), ctx.live.clone(), None));
    assert_eq!((answer(d, 0).await, answer(d, 1).await), (Some(Outcome::Refused), Some(Outcome::Refused)));
    assert_eq!(marks_in(data.path()), [String::new(); 0]);
}

/// Task 0607: the store does not answer in time, so no result says that there is a mark.
#[tokio::test]
async fn no_answer_of_the_store_gives_no_result() {
    let data = tempfile::tempdir().unwrap();
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(data.path(), &[], crate::config::Config::default()).await;
    let d = Desk::new();
    d.open_store(store_sink(ctx.store.clone(), ctx.live.clone(), None));
    // The writer shares this thread, so it cannot answer here.
    assert_eq!(outcome_of(&d, &req(0, 0, None), Instant::now()), None);
    assert_eq!(outcome_of(&d, &req(1, 0, None), Instant::now()), None, "nor for the one that would merge");
}

/// Task 0607: the mark task ends (a restart, a split, a stop) while the window of its mark is open.
/// The store has the trigger, so the bundle is in the index after the close.
#[tokio::test]
async fn a_mark_keeps_its_bundle_when_the_mark_task_ends_before_the_window() {
    static D: Desk = Desk::new();
    let data = tempfile::tempdir().unwrap();
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(data.path(), &[], crate::config::Config::default()).await;
    let sink = store_sink(ctx.store.clone(), ctx.live.clone(), None);
    let (opened, wait) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(async move {
        let _open = D.open_guarded(sink);
        let _ = opened.send(());
        std::future::pending::<()>().await
    });
    wait.await.unwrap();
    let now = Utc::now();
    let mark = D.accept(&web_request(None, 0, now), MarkSource::Web, now).unwrap();
    task.abort();
    let _ = task.await;
    (*ctx.store).clone().close(serde_json::json!({})).await.unwrap();

    let index = store::evidence::read_index(&data.path().join("facts")).unwrap();
    let crate::model::EvidenceRead::Read(index) = index else { panic!("the index is readable") };
    let got: Vec<_> = index.entries.iter().map(|e| (e.kind, e.onset, e.status)).collect();
    assert_eq!(got, [(EvidenceKind::Mark, mark.at, crate::model::EvidenceStatus::Written)]);
}
