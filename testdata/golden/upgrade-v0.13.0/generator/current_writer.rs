//! Generator of run 2 of `upgrade-v0.13.0` (task 0308): the writer after v0.13.0 opens the session
//! that the v0.13.0 writer left (run 1, `../../frozen-v0.13.0/generator/v0130_writer.rs`) and
//! writes the rest of the source records.
//!
//! It is not built in this repository. Copy it into `crates/lw-store/src/` of a scratch copy of
//! the commit named in `../README.md` and add `#[cfg(test)] mod current_writer;` to
//! `crates/lw-store/src/lib.rs`. `prepare` recovers the session like a restart does: it keeps the
//! old `meta.json`, continues `seq` and gives the gap since the last heartbeat of run 1. The writer
//! gets a new `run`, one record per batch, with the test clock at the time a run sends it. As
//! `lw-run` does: a `start` event with `gap_s` and `prev_boot_id` from the open, `Sample.t` (the
//! tick start; the line is written 120 ms later), a heartbeat every 10 s, and one channel change
//! seen by a poll (`not_before`, a field that v0.13.0 did not have).
//!
//! Environment: `GEN_SRC` (source session folder), `GEN_OUT` (data folder of run 1),
//! `GEN_SESSION` (session name), `GEN_RESUME` (RFC 3339, the first source time of run 2).

use super::writer::{Writer, WriterInit};
use super::*;
use crate::model::{Envelope, EventKind, SessionMeta};
use crate::queued::Queued;
use std::sync::Mutex;

/// The time from the tick start (`Sample.t`) to the write of the line.
const WRITE_DELAY_MS: i64 = 120;
/// `intervals.heartbeat_s` of the default config.
const HEARTBEAT_S: i64 = 10;

struct SourceClock(Mutex<DateTime<Utc>>);

impl Clock for SourceClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// The source lines at or after `resume`, in the order of time (then of `seq`), without start and stop.
fn source_envelopes(src: &Path, resume: DateTime<Utc>) -> Vec<Envelope> {
    let mut v: Vec<Envelope> = list_stream_files(src)
        .unwrap()
        .iter()
        .flat_map(|f| fs::read_to_string(&f.path).unwrap().lines().map(String::from).collect::<Vec<_>>())
        .map(|l| serde_json::from_str::<Envelope>(&l).unwrap())
        .filter(|e| e.ts >= resume && !matches!(&e.rec, Record::Event(EventKind::Start { .. } | EventKind::Stop { .. })))
        .collect();
    v.sort_by(|a, b| a.ts.cmp(&b.ts).then(a.seq.cmp(&b.seq)));
    v
}

/// The records of run 2 after its `start`, in the order of sending; last a `stop` (`sigterm`).
fn records(src: &Path, resume: DateTime<Utc>) -> Vec<(DateTime<Utc>, Record)> {
    let mut out: Vec<(DateTime<Utc>, Record)> = source_envelopes(src, resume)
        .into_iter()
        .map(|e| match e.rec {
            Record::Sample(mut s) => {
                s.t = Some(e.ts);
                (e.ts + chrono::Duration::milliseconds(WRITE_DELAY_MS), Record::Sample(s))
            }
            other => (e.ts, other),
        })
        .collect();
    let end = out.iter().map(|(t, _)| *t).max().unwrap();
    let mut at = resume + chrono::Duration::seconds(HEARTBEAT_S);
    while at < end {
        out.push((at, Record::Heartbeat { uptime_s: (at - resume).num_milliseconds() as f64 / 1000.0 }));
        at += chrono::Duration::seconds(HEARTBEAT_S);
    }
    let at: DateTime<Utc> = "2026-01-15T10:09:00.050Z".parse().unwrap();
    let change = EventKind::ChannelChange {
        iface: "wlo1".into(),
        from_mhz: Some(5200),
        to_mhz: Some(5180),
        not_before: Some(at - chrono::Duration::seconds(10)),
    };
    out.push((at, Record::Event(change)));
    out.sort_by_key(|(t, _)| *t);
    // `lw-run` sends `stop` after every other record (after its tasks end).
    out.push((end, Record::Event(EventKind::Stop { reason: "sigterm".into() })));
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn continue_session_with_the_current_writer() {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("set {k}"));
    let (src, out, session) = (PathBuf::from(var("GEN_SRC")), PathBuf::from(var("GEN_OUT")), var("GEN_SESSION"));
    let resume: DateTime<Utc> = var("GEN_RESUME").parse().unwrap();
    let clock = Arc::new(SourceClock(Mutex::new(resume)));
    let meta: SessionMeta = read::read_json_file(&out.join(&session).join(META_FILE)).expect("run 1 wrote meta.json");
    let prep = prepare(&out, &meta, clock.as_ref()).unwrap();
    let hooks =
        Hooks { clock: clock.clone(), free_space: Arc::new(|_| Some(u64::MAX)), disk_check_every: Duration::ZERO, ..Hooks::default() };
    let start = EventKind::Start {
        version: env!("CARGO_PKG_VERSION").into(),
        gap_s: prep.info.gap_s,
        boot_id: "boot-synthetic".into(),
        prev_boot_id: prep.info.prev_boot_id.clone(),
    };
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
    w.process(vec![Queued::now(Record::Event(start), clock.as_ref())]);
    for (at, rec) in records(&src, resume) {
        *clock.0.lock().unwrap() = at;
        w.process(vec![Queued::now(rec, clock.as_ref())]);
    }
    w.finish(None).unwrap();
}
