//! A [`Writer`] that the test calls itself, one step at a time: no writer task and no periodic work
//! beside the test, so each stamp and each count is exact.

use super::*;

pub(super) struct SyncWriter {
    pub(super) d: tempfile::TempDir,
    pub(super) clock: Arc<TestClock>,
    pub(super) free: Arc<AtomicU64>,
    pub(super) live: Live,
    pub(super) queue_dropped: Arc<AtomicU64>,
    /// The bundle triggers that wait for the end of their window.
    pub(super) later: crate::evidence::Waiting,
    pub(super) w: Writer,
    rt: tokio::runtime::Runtime,
}

impl SyncWriter {
    pub(super) fn new(now: DateTime<Utc>) -> Self {
        let d = tempfile::tempdir().unwrap();
        let (clock, free, live) = (TestClock::at(now), Arc::new(AtomicU64::new(u64::MAX)), Live::new());
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let queue_dropped = Arc::default();
        let (w, later) = Self::writer(d.path(), &clock, &free, &live, &queue_dropped, &rt);
        Self { d, clock, free, live, queue_dropped, later, w, rt }
    }

    /// The writer as `open` makes it, with the recovery of the files on the disk.
    fn writer(
        d: &Path,
        clock: &Arc<TestClock>,
        free: &Arc<AtomicU64>,
        live: &Live,
        queue_dropped: &Arc<AtomicU64>,
        rt: &tokio::runtime::Runtime,
    ) -> (Writer, crate::evidence::Waiting) {
        let prep = prepare(d, &meta("s"), clock.as_ref()).unwrap();
        let free = free.clone();
        let hooks = Hooks { free_space: Arc::new(move |_| Some(free.load(Ordering::Relaxed))), ..hooks(clock.clone()) };
        let later = hooks.retention.incident.later.clone();
        let w = Writer::new(WriterInit {
            dir: prep.session_dir,
            data_dir: prep.data_dir,
            run: "r".into(),
            next_seq: prep.info.next_seq,
            last_day: prep.last_day,
            cfg: cfg(),
            sink: Arc::new(live.clone()),
            hooks,
            rt: rt.handle().clone(),
            queue_dropped: queue_dropped.clone(),
            boot_id: "b".into(),
            lock: prep.lock,
        });
        (w, later)
    }

    /// Ends this run and opens the session again, as a restart of the service.
    pub(super) fn restart(self, now: DateTime<Utc>) -> Self {
        let Self { d, clock, free, mut w, rt, .. } = self;
        w.finish(None).unwrap();
        drop(w); // releases the lock of the data dir
        clock.set(now);
        free.store(u64::MAX, Ordering::Relaxed);
        let (live, queue_dropped) = (Live::new(), Arc::default());
        let (w, later) = Self::writer(d.path(), &clock, &free, &live, &queue_dropped, &rt);
        Self { d, clock, free, live, queue_dropped, later, w, rt }
    }

    pub(super) fn dir(&self) -> PathBuf {
        self.d.path().join("s")
    }

    /// Gives the writer one batch with the time `at`.
    pub(super) fn batch(&mut self, at: DateTime<Utc>, recs: Vec<Record>) {
        self.clock.set(at);
        self.w.process(recs.into_iter().map(|r| Queued::now(r, self.clock.as_ref())).collect());
    }

    /// The periodic work at `at`; waits for the compressions it started and gives their count.
    pub(super) fn periodic(&mut self, at: DateTime<Utc>) -> usize {
        self.clock.set(at);
        self.w.maintain();
        self.wait_for_jobs()
    }

    /// The end of the session, with the work that `close` waits for and the bundle job.
    pub(super) fn close(&mut self) {
        self.w.finish(None).unwrap();
        self.wait_for_jobs();
        self.finish_bundles();
    }

    pub(super) fn finish_bundles(&self) {
        assert_eq!(crate::evidence::finish_bundles(self.d.path(), super::later_bundle::PATIENCE), 0);
    }

    fn wait_for_jobs(&mut self) -> usize {
        let started = self.w.take_compressions();
        let n = started.len();
        self.rt.block_on(async {
            for h in started {
                h.await.unwrap();
            }
        });
        n
    }
}
