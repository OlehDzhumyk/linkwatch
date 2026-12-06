//! Generator of run 2 of `upgrade-v0.13.0` (task 0308): the writer after v0.13.0 opens the session
//! that the v0.13.0 writer left (run 1, `../../frozen-v0.13.0/generator/v0130_writer.rs`) and
//! writes the rest of the source records.
//!
//! It is not built in this repository. Copy it into `crates/lw-store/src/` of a scratch copy of
//! the commit named in `../README.md` and add `#[cfg(test)] mod current_writer;` to
//! `crates/lw-store/src/lib.rs`. `prepare` recovers the session like a restart does: it keeps the
//! old `meta.json` and continues `seq`. The writer gets a new `run`, one record per batch, with the
//! test clock at the source `ts`.
//!
//! Environment: `GEN_SRC` (source session folder), `GEN_OUT` (data folder of run 1),
//! `GEN_SESSION` (session name), `GEN_CUT` (RFC 3339, the time of the restart),
//! `GEN_VERSION` (the version in the `start` event).

use super::writer::{Writer, WriterInit};
use super::*;
use crate::model::{Envelope, EventKind, SessionMeta};
use crate::queued::Queued;
use std::sync::Mutex;

struct SourceClock(Mutex<DateTime<Utc>>);

impl Clock for SourceClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// The source lines at or after `cut`, in the order of time (then of `seq`), without the old start.
fn source_envelopes(src: &Path, cut: DateTime<Utc>) -> Vec<Envelope> {
    let mut v: Vec<Envelope> = list_stream_files(src)
        .unwrap()
        .iter()
        .flat_map(|f| fs::read_to_string(&f.path).unwrap().lines().map(String::from).collect::<Vec<_>>())
        .map(|l| serde_json::from_str::<Envelope>(&l).unwrap())
        .filter(|e| e.ts >= cut && !matches!(&e.rec, Record::Event(EventKind::Start { .. })))
        .collect();
    v.sort_by(|a, b| a.ts.cmp(&b.ts).then(a.seq.cmp(&b.seq)));
    v
}

#[tokio::test(flavor = "multi_thread")]
async fn continue_session_with_the_current_writer() {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("set {k}"));
    let (src, out, session) = (PathBuf::from(var("GEN_SRC")), PathBuf::from(var("GEN_OUT")), var("GEN_SESSION"));
    let cut: DateTime<Utc> = var("GEN_CUT").parse().unwrap();
    let clock = Arc::new(SourceClock(Mutex::new(cut)));
    let meta: SessionMeta = read::read_json_file(&out.join(&session).join(META_FILE)).expect("run 1 wrote meta.json");
    let prep = prepare(&out, &meta, clock.as_ref()).unwrap();
    let hooks =
        Hooks { clock: clock.clone(), free_space: Arc::new(|_| Some(u64::MAX)), disk_check_every: Duration::ZERO, ..Hooks::default() };
    let mut w = Writer::new(WriterInit {
        dir: prep.session_dir,
        data_dir: prep.data_dir,
        run: uuid::Uuid::new_v4().simple().to_string(),
        next_seq: prep.info.next_seq,
        last_day: prep.last_day,
        cfg: Storage { queue: 64, fsync_s: 86_400, ..Storage::default() },
        sink: Arc::new(()),
        hooks,
        rt: tokio::runtime::Handle::current(),
        queue_dropped: Arc::new(AtomicU64::new(0)),
        boot_id: "boot-synthetic".into(),
        lock: prep.lock,
    });
    let start = EventKind::Start { version: var("GEN_VERSION"), gap_s: None, boot_id: "boot-synthetic".into(), prev_boot_id: None };
    w.process(vec![Queued::now(Record::Event(start), clock.as_ref())]);
    for e in source_envelopes(&src, cut) {
        *clock.0.lock().unwrap() = e.ts;
        w.process(vec![Queued::now(e.rec, clock.as_ref())]);
    }
    w.finish(None).unwrap();
}
