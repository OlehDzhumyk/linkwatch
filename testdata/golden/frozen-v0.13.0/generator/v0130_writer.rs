//! Generator of `frozen-v0.13.0` and of run 1 of `upgrade-v0.13.0` (task 0308).
//!
//! It is not built in this repository. Copy it into `src/store/` of `git archive v0.13.0` and add
//! `#[cfg(test)] mod v0130_writer;` to `src/store/mod.rs` (README.md next to this file).
//! It feeds the records of a source session through the v0.13.0 `Writer`, one record per batch,
//! with the test clock at the time a v0.13.0 run would send it. So `v`, `run`, `seq`, `ts`,
//! `mono_ns` and the field names of every line are the ones of the v0.13.0 writer. Fields that
//! v0.13.0 does not know are dropped when the source line is read into the v0.13.0 `Envelope`.
//! What a v0.13.0 run adds and the source lacks is added here, as `run/mod.rs` and `run/tick.rs`
//! of v0.13.0 do: `meta.json` with the whole default config, `Sample.t` (the tick start; the
//! line is written 120 ms later), a heartbeat every 10 s, the version in the `start` event.
//!
//! Environment: `GEN_SRC` (source session folder), `GEN_OUT` (data folder to write into),
//! `GEN_SESSION` (session name), optional `GEN_CUT` (RFC 3339): only the records before it are
//! written, plus one `channel_change` event in the v0.13.0 form. The run ends with `stop` (`sigterm`).

use super::writer::{Writer, WriterInit};
use super::*;
use crate::model::{Envelope, EventKind, SessionMeta};
use std::sync::Mutex;

/// The time from the tick start (`Sample.t`) to the write of the line.
const WRITE_DELAY_MS: i64 = 120;
/// `intervals.heartbeat_s` of the v0.13.0 default config.
const HEARTBEAT_S: i64 = 10;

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

fn record(v: serde_json::Value) -> Record {
    serde_json::from_value(v).unwrap()
}

/// A source record as a v0.13.0 run sends it, and the time of the send.
fn as_sent(e: Envelope) -> (DateTime<Utc>, Record) {
    match e.rec {
        Record::Sample(mut s) => {
            s.t = Some(e.ts);
            (e.ts + chrono::Duration::milliseconds(WRITE_DELAY_MS), Record::Sample(s))
        }
        Record::Event(EventKind::Start { gap_s, boot_id, prev_boot_id, .. }) => {
            (e.ts, Record::Event(EventKind::Start { version: env!("CARGO_PKG_VERSION").into(), gap_s, boot_id, prev_boot_id }))
        }
        other => (e.ts, other),
    }
}

/// The records of the run in the order of sending: the source ones, the heartbeats, with a cut one
/// channel change in the v0.13.0 form, and last a `stop` (`sigterm`) in place of the source one.
fn records(src: &Path, cut: Option<DateTime<Utc>>) -> Vec<(DateTime<Utc>, Record)> {
    let mut envs = source_envelopes(src);
    envs.retain(|e| cut.is_none_or(|cut| e.ts < cut) && !matches!(&e.rec, Record::Event(EventKind::Stop { .. })));
    let start = envs[0].ts;
    let mut out: Vec<(DateTime<Utc>, Record)> = envs.into_iter().map(as_sent).collect();
    let end = out.iter().map(|(t, _)| *t).max().unwrap();
    let mut at = start + chrono::Duration::seconds(HEARTBEAT_S);
    while at < end {
        out.push((at, Record::Heartbeat { uptime_s: (at - start).num_milliseconds() as f64 / 1000.0 }));
        at += chrono::Duration::seconds(HEARTBEAT_S);
    }
    if cut.is_some() {
        let at = "2026-01-15T10:03:00.050Z".parse().unwrap();
        let change = serde_json::json!({"type": "event", "kind": "channel_change", "iface": "wlo1", "from_mhz": 5180, "to_mhz": 5200});
        out.push((at, record(change)));
    }
    out.sort_by_key(|(t, _)| *t);
    // A run sends `stop` after every other record (v0.13.0 `run/mod.rs`: after its tasks end).
    out.push((end, record(serde_json::json!({"type": "event", "kind": "stop", "reason": "sigterm"}))));
    out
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
        config: serde_json::to_value(crate::config::Config::default()).unwrap(),
        host_id: None,
        tz_offset_s: Some(0),
        clock_synced: Some(true),
        network: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn write_session_with_the_v0130_writer() {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("set {k}"));
    let (src, out, session) = (PathBuf::from(var("GEN_SRC")), PathBuf::from(var("GEN_OUT")), var("GEN_SESSION"));
    let cut: Option<DateTime<Utc>> = std::env::var("GEN_CUT").ok().map(|s| s.parse().unwrap());
    let recs = records(&src, cut);
    let clock = Arc::new(SourceClock(Mutex::new(recs[0].0)));
    let prep = prepare(&out, &session_meta(&session, recs[0].0), clock.as_ref()).unwrap();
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
    for (at, rec) in recs {
        *clock.0.lock().unwrap() = at;
        w.process(vec![rec]);
    }
    w.finish(None).unwrap();
}
