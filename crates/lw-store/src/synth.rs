//! Test helper: writes a session folder through the real [`Writer`] from timed records.
//!
//! Files, rotation at the UTC day boundary, gzip of closed days, `seq` and the JSON line format
//! are the ones of production, because the same code writes them. The clock is stepped by the
//! caller, so a week of data takes seconds. Used by the loader tests and the perf tests.

use super::*;
use crate::model::SessionMeta;
use std::sync::atomic::AtomicI64;

/// A clock that only moves when the test says so.
struct StepClock(AtomicI64);

impl Clock for StepClock {
    fn now(&self) -> DateTime<Utc> {
        DateTime::from_timestamp_millis(self.0.load(Ordering::Relaxed)).unwrap_or_default()
    }
}

/// The minimal meta.json of a synthetic session.
pub fn meta(session: &str, started: DateTime<Utc>) -> SessionMeta {
    SessionMeta {
        v: 1,
        session: session.into(),
        started,
        host: "synth".into(),
        version: "0.0.0".into(),
        point: Some("P1".into()),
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
    }
}

/// A session folder that is written step by step.
pub struct SynthSession {
    rt: tokio::runtime::Runtime,
    clock: Arc<StepClock>,
    w: Writer,
    data_dir: PathBuf,
    meta: SessionMeta,
    dir: PathBuf,
    day: Option<NaiveDate>,
}

impl SynthSession {
    /// Creates `<data_dir>/<meta.session>/` and opens it for writing at time `start`, as the run
    /// `"synth"` of the boot `"synth"`. In an existing folder it compresses the day files of
    /// earlier days, as the writer does at open.
    pub fn create(data_dir: &Path, meta: &SessionMeta, start: DateTime<Utc>) -> anyhow::Result<Self> {
        Ok(Self::open(data_dir, meta, start, "synth", "synth")?.0)
    }

    /// Ends this run and opens the session again at `start` as the run `run` of the boot `boot_id`,
    /// as a restart of the monitor does. The [`OpenInfo`] is the one a real open returns: the gap,
    /// the boot id of the last heartbeat, the next `seq`. The caller writes the `start` event.
    pub fn restart(self, run: &str, boot_id: &str, start: DateTime<Utc>) -> anyhow::Result<(Self, OpenInfo)> {
        let (data_dir, meta) = (self.data_dir.clone(), self.meta.clone());
        self.finish()?;
        Self::open(&data_dir, &meta, start, run, boot_id)
    }

    fn open(data_dir: &Path, meta: &SessionMeta, start: DateTime<Utc>, run: &str, boot_id: &str) -> anyhow::Result<(Self, OpenInfo)> {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        let clock = Arc::new(StepClock(AtomicI64::new(start.timestamp_millis())));
        let prep = prepare(data_dir, meta, clock.as_ref())?;
        let cfg = Storage { queue: 64, fsync_s: 86_400, ..Storage::default() };
        // Test data: retention is off, so the sync check is never asked.
        let hooks = Hooks {
            clock: clock.clone(),
            free_space: Arc::new(|_| Some(u64::MAX)),
            disk_check_every: Duration::ZERO,
            ..Hooks::new(Arc::new(|| false))
        };
        let dir = prep.session_dir.clone();
        let mut w = Writer::new(WriterInit {
            dir: prep.session_dir,
            data_dir: prep.data_dir,
            run: run.into(),
            next_seq: prep.info.next_seq,
            last_day: prep.last_day,
            cfg,
            sink: Arc::new(()),
            hooks,
            rt: rt.handle().clone(),
            queue_dropped: Arc::new(AtomicU64::new(0)),
            boot_id: boot_id.into(),
            lock: prep.lock,
        });
        w.compress_old(prep.old_files);
        let s = Self { rt, clock, w, data_dir: data_dir.to_path_buf(), meta: meta.clone(), dir, day: None };
        Ok((s, prep.info))
    }

    /// The session folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Writes `recs` with the time `ts` and flushes them, like one batch of the writer task.
    /// A time before the last one is a clock step back: the writer stays in its newest day file.
    pub fn write(&mut self, ts: DateTime<Utc>, recs: Vec<Record>) {
        self.clock.0.store(ts.timestamp_millis(), Ordering::Relaxed);
        if self.day != Some(ts.date_naive()) {
            // The periodic task of the writer: closes (and gzips) the files of earlier days.
            self.day = Some(ts.date_naive());
            self.w.maintain();
        }
        let clock = self.clock.clone();
        self.w.process(recs.into_iter().map(|r| Queued::now(r, clock.as_ref())).collect());
    }

    /// Waits for the gzip tasks that the day rotation started.
    pub fn wait_compressions(&mut self) {
        for h in self.w.take_compressions() {
            let _ = self.rt.block_on(h);
        }
    }

    /// Flushes, closes the files and waits for every gzip task. `StoreHandle::close` is different:
    /// it cancels the waiting ones.
    pub fn finish(mut self) -> anyhow::Result<()> {
        let res = self.w.finish(None);
        self.wait_compressions();
        res
    }
}
