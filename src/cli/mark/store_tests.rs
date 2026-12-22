//! Task 0607: the command, the real intake and a real store. "Recorded" is only for a mark that is
//! in the event list.

use super::*;
use lw_model::{EventKind, Record, SessionMeta, Storage, Stream};
use lw_run::mark_intake::{Desk, in_dir, take_requests, take_requests_within};
use lw_store::{StoreHandle, Stored};
use std::sync::Arc;
use std::time::Duration;

/// The limit for the store on a slow test host. A test that passes does not wait for it.
const PATIENCE: Duration = Duration::from_secs(30);

struct Service {
    data: tempfile::TempDir,
    /// One thread: the writer runs only while [`Service::take`] gives it time.
    rt: tokio::runtime::Runtime,
    store: Arc<StoreHandle>,
    desk: Desk,
}

impl Service {
    fn start(cfg: &Storage) -> Self {
        let data = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(in_dir(data.path())).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let meta = SessionMeta {
            v: 1,
            session: "s".into(),
            started: Utc::now(),
            host: "test".into(),
            version: "0.0.0".into(),
            point: None,
            label: None,
            note: None,
            config: serde_json::json!({}),
            host_id: None,
            tz_offset_s: None,
            clock_synced: None,
            network: None,
            targets: Vec::new(),
            signals: None,
            adapters: Vec::new(),
        };
        let (store, _) = rt.block_on(lw_store::open(data.path(), meta, cfg, (), Arc::new(|| false))).unwrap();
        let (store, desk) = (Arc::new(store), Desk::new());
        let sink = store.clone();
        desk.open_store(Arc::new(move |m| sink.send_confirmed(Record::Event(EventKind::Mark(m)))));
        Self { data, rt, store, desk }
    }

    fn fill_the_queue(&self) {
        while self.store.send_confirmed(Record::Event(EventKind::Note { text: "fill".into() })).is_ok() {}
    }

    /// One pass of the intake; `writer`: the writer of the store runs beside it.
    fn take(&self, writer: bool) {
        let dir = in_dir(self.data.path());
        if !writer {
            return take_requests(&dir, &self.desk);
        }
        self.empty_the_queue();
        std::thread::scope(|s| {
            let pass = s.spawn(|| take_requests_within(&dir, &self.desk, PATIENCE));
            self.rt.block_on(async {
                while !pass.is_finished() {
                    tokio::task::yield_now().await;
                }
            });
        });
    }

    /// The queue is empty when the writer answers for its last record.
    fn empty_the_queue(&self) {
        self.rt.block_on(async {
            let last = loop {
                match self.store.send_confirmed(Record::Event(EventKind::Note { text: "last".into() })) {
                    Ok(receipt) => break receipt,
                    Err(_) => tokio::task::yield_now().await,
                }
            };
            while last.now() == Stored::Waiting {
                tokio::task::yield_now().await;
            }
        });
    }

    /// `linkwatch mark` while the service makes one pass.
    fn mark(&self, writer: bool) -> (bool, String, String) {
        command(self.data.path(), &|| self.take(writer))
    }

    fn listed(&self) -> Vec<String> {
        let events = lw_store::read::iter(&self.data.path().join("s"), Stream::Events);
        events.filter_map(|e| if let Record::Event(EventKind::Mark(m)) = e.rec { Some(m.id) } else { None }).collect()
    }
}

/// The command with the wait function of `main`, but no wait for a service that is silent.
fn command(data: &Path, service: &dyn Fn()) -> (bool, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let wait = |request: &Path| {
        service();
        listed::wait(data, request, Duration::ZERO)
    };
    let ok = run(data, Opts { note: None, ago_s: 0 }, Utc::now(), &wait, &mut out, &mut err);
    (ok, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn assert_no_mark(got: &(bool, String, String), why: &str) {
    let (ok, out, err) = got;
    assert!(!ok && out.is_empty() && err.contains(why), "{why}: {out}{err}");
    assert!(!err.contains("sent") && !err.contains("recorded"), "{err}");
}

/// The reject case of the task: a full queue is exit code 1. The next command, at once, is a mark
/// of its own.
#[test]
fn mark_fails_while_the_queue_is_full_and_works_when_it_is_free() {
    let service = Service::start(&Storage { queue: 1, ..Storage::default() });
    service.fill_the_queue();
    assert_no_mark(&service.mark(false), "refused the request, no mark was made");
    let (ok, out, err) = service.mark(true);
    assert!(ok, "{err}");
    assert_eq!(service.listed(), [out.trim().strip_prefix("mark recorded: ").unwrap_or_else(|| panic!("{out}"))]);
}

#[test]
fn mark_fails_when_the_disk_is_full() {
    let service = Service::start(&Storage { critical_free_bytes: u64::MAX, ..Storage::default() });
    assert_no_mark(&service.mark(true), "refused the request, no mark was made");
    assert!(service.listed().is_empty());
}

/// With little space the store still writes events.
#[test]
fn mark_works_when_the_disk_is_low() {
    let service = Service::start(&Storage { min_free_bytes: u64::MAX, critical_free_bytes: 0, ..Storage::default() });
    let (ok, out, err) = service.mark(true);
    assert!(ok && out.starts_with("mark recorded: "), "{out}{err}");
    assert_eq!(service.listed().len(), 1);
}

/// An older service says "recorded" when it gave the mark to its store, and the store lost it.
#[test]
fn mark_fails_when_an_older_service_lost_the_mark() {
    let service = Service::start(&Storage::default());
    service.desk.open(Arc::new(|_| true));
    assert_no_mark(&service.mark(false), "the event list does not have it");
}

/// A part of the event list cannot be read, so the command does not say that the mark is not there.
#[test]
fn mark_fails_with_a_true_text_when_the_event_list_cannot_be_read() {
    let service = Service::start(&Storage::default());
    let old = service.data.path().join("old");
    std::fs::create_dir(&old).unwrap();
    std::fs::write(old.join("events-20260301.jsonl.gz"), "no gzip").unwrap();
    service.desk.open(Arc::new(|_| true));
    let got = service.mark(false);
    assert_no_mark(&got, "cannot read the whole event list");
    assert!(got.2.contains("look at the marks in the report before you make a second one"), "{}", got.2);
}
