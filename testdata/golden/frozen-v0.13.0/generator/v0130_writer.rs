//! Generator of `frozen-v0.13.0` and of run 1 of `upgrade-v0.13.0` (task 0308).
//!
//! It is not built in this repository. Copy it into `src/store/` of `git archive v0.13.0` and add
//! `#[cfg(test)] mod v0130_writer;` to `src/store/mod.rs` (README.md next to this file).
//! It feeds the records of a source session through the v0.13.0 `Writer`, one record per batch,
//! with the test clock at the source `ts`. So `v`, `run`, `seq`, `ts`, `mono_ns` and the field
//! names of every line are the ones of the v0.13.0 writer. Fields that v0.13.0 does not know are
//! dropped when the source line is read into the v0.13.0 `Envelope`. The `start` event gets the
//! version of this binary.
//!
//! Environment: `GEN_SRC` (source session folder), `GEN_OUT` (data folder to write into),
//! `GEN_SESSION` (session name), optional `GEN_CUT` (RFC 3339): only the records before it are
//! written, then a `stop` event with the reason `upgrade`.

use super::writer::{Writer, WriterInit};
use super::*;
use crate::model::{Envelope, EventKind, SessionMeta};
use std::sync::Mutex;

struct SourceClock(Mutex<DateTime<Utc>>);

impl Clock for SourceClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// Every line of the source session, in the order of time (then of `seq`), like a writer stamps them.
fn source_envelopes(src: &Path) -> Vec<Envelope> {
    let mut v: Vec<Envelope> = list_stream_files(src)
        .unwrap()
        .iter()
        .flat_map(|f| fs::read_to_string(&f.path).unwrap().lines().map(String::from).collect::<Vec<_>>())
        .map(|l| serde_json::from_str::<Envelope>(&l).unwrap())
        .collect();
    v.sort_by(|a, b| a.ts.cmp(&b.ts).then(a.seq.cmp(&b.seq)));
    v
}

/// The `start` event names the version of the binary that writes it.
fn this_version(rec: Record) -> Record {
    match rec {
        Record::Event(EventKind::Start { gap_s, boot_id, prev_boot_id, .. }) => {
            Record::Event(EventKind::Start { version: env!("CARGO_PKG_VERSION").into(), gap_s, boot_id, prev_boot_id })
        }
        other => other,
    }
}

fn stop(reason: &str) -> Record {
    serde_json::from_value(serde_json::json!({"type": "event", "kind": "stop", "reason": reason})).unwrap()
}

fn session_meta(session: &str, started: DateTime<Utc>) -> SessionMeta {
    SessionMeta {
        v: 1,
        session: session.into(),
        started,
        host: "host-synthetic".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        point: None,
        label: None,
        note: None,
        config: serde_json::json!({"intervals": {"probe_ms": 1000}}),
        host_id: None,
        tz_offset_s: None,
        clock_synced: None,
        network: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn write_session_with_the_v0130_writer() {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("set {k}"));
    let (src, out, session) = (PathBuf::from(var("GEN_SRC")), PathBuf::from(var("GEN_OUT")), var("GEN_SESSION"));
    let cut: Option<DateTime<Utc>> = std::env::var("GEN_CUT").ok().map(|s| s.parse().unwrap());
    let mut envs = source_envelopes(&src);
    if let Some(cut) = cut {
        envs.retain(|e| e.ts < cut && !matches!(&e.rec, Record::Event(EventKind::Stop { .. })));
    }
    let clock = Arc::new(SourceClock(Mutex::new(envs[0].ts)));
    let prep = prepare(&out, &session_meta(&session, envs[0].ts), clock.as_ref()).unwrap();
    let hooks = Hooks { clock: clock.clone(), free_space: Arc::new(|_| Some(u64::MAX)), disk_check_every: Duration::ZERO };
    let mut w = Writer::new(WriterInit {
        dir: prep.session_dir,
        data_dir: prep.data_dir,
        run: uuid::Uuid::new_v4().simple().to_string(),
        next_seq: prep.info.next_seq,
        last_day: prep.last_day,
        cfg: Storage { queue: 64, fsync_s: 86_400, ..Storage::default() },
        live: crate::live::Live::new(),
        hooks,
        rt: tokio::runtime::Handle::current(),
        queue_dropped: Arc::new(AtomicU64::new(0)),
        boot_id: "boot-synthetic".into(),
        lock: prep.lock,
    });
    let last = envs.last().unwrap().ts;
    for e in envs {
        *clock.0.lock().unwrap() = e.ts;
        w.process(vec![this_version(e.rec)]);
    }
    if cut.is_some() {
        *clock.0.lock().unwrap() = last;
        w.process(vec![stop("upgrade")]);
    }
    w.finish(None).unwrap();
}
