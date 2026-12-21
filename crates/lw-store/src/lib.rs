//! Crash-safe JSON Lines storage.
//!
//! One writer task owns all files of a session directory. Producers call
//! [`StoreHandle::send`], which never blocks; when the queue is full the record is
//! counted and a single `DroppedRecords` event is written later.
//!
//! Layout of `<data_dir>/<session>/`:
//! - `meta.json` — [`SessionMeta`], written when the session is made and kept when it is reopened;
//!   only its `targets` change later ([`StoreHandle::set_targets`]);
//! - `<stream>-YYYYMMDD.jsonl` — one [`Envelope`] per line, per UTC day and stream
//!   (`samples`, `events`, `wifi`, `speed`, `host`); files of earlier days become `.jsonl.gz`;
//! - `heartbeat` — last heartbeat (ts, boot id, monotonic ns), replaced atomically;
//! - `summary.json` — written by [`StoreHandle::close`].
//!
//! `<data_dir>/.lock` is flock-ed for as long as the writer runs, so a second instance
//! on the same data directory fails to open. A compression can outlive that lock (`close`
//! waits for it with a time limit), so it also holds a claim on its day file (`claim`).
//!
//! Crash safety: every line is written in one piece and flushed after each batch, files
//! are fsync-ed every `fsync_s` seconds, and on open a partial or invalid last line is
//! truncated. `seq` continues after the last valid line, so a gap in `seq` means lost records.
//!
//! The root of the crate `lw-store` (ADR 0007). It depends on lw-model and lw-sense (the host clock)
//! only: its settings are `model::Storage`, and it tells a [`Sink`] what it wrote.
#![deny(unreachable_pub)]

pub mod addr_salt; // task 0225
mod claim;
#[cfg(test)]
mod compat_tests;
mod compress;
mod compress_queue;
mod disk;
pub use disk::free_bytes;
pub mod evidence;
mod limits;
mod meta;
mod queued;
pub mod read;
mod recover;
pub mod retention;
pub mod session_id; // task 0552
#[cfg(any(test, feature = "test-util"))]
pub mod synth;
mod writer;

// The shared types live in lw-model; `crate::model::..` keeps the path it had in the root crate.
use crate::session_id::{journal_dir, journal_path};
use lw_model as model;
use lw_sense::clock;

use crate::model::{Envelope, PathTarget, Record, SessionMeta, Storage, Stream};
use chrono::{DateTime, NaiveDate, Utc};
use queued::Queued;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};
use writer::{Writer, WriterInit};

pub const META_FILE: &str = "meta.json";
pub const SUMMARY_FILE: &str = "summary.json";
pub const HEARTBEAT_FILE: &str = "heartbeat";
const LOCK_FILE: &str = ".lock";

/// Receives what the writer did, for the live view of the session. Both calls come from the
/// writer task: keep them short. `()` is the sink that ignores everything.
pub trait Sink: Send + Sync + 'static {
    /// One envelope after it got its `seq` and time. Also called when the disk is too full to
    /// write it.
    fn written(&self, _env: Arc<Envelope>) {}
    /// The count of records lost so far (full queue or IO error) changed to `total`.
    fn dropped_total(&self, _total: u64) {}
}

impl Sink for () {}

/// Source of wall-clock time for the writer (injectable for tests).
pub trait Clock: Send + Sync + 'static {
    fn now(&self) -> DateTime<Utc>;
}

/// The system clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

type FreeSpaceFn = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;
type CompressFn = Arc<dyn Fn(&Path) -> io::Result<PathBuf> + Send + Sync>;

/// Replaceable dependencies of the writer.
#[derive(Clone)]
pub(crate) struct Hooks {
    pub clock: Arc<dyn Clock>,
    pub free_space: FreeSpaceFn,
    pub disk_check_every: Duration,
    /// Gzips one day file (`compress::compress_file`).
    pub compress: CompressFn,
    /// How long `close` waits for the compression that runs (`limits::CLOSE_COMPRESS_WAIT`).
    pub close_wait: Duration,
    /// How long the writer waits for a compression of a file it opens (`OPEN_COMPRESS_WAIT`).
    pub open_wait: Duration,
    pub retention: retention::Hooks,
}

impl Default for Hooks {
    fn default() -> Self {
        Self {
            clock: Arc::new(SystemClock),
            free_space: Arc::new(disk::free_bytes),
            disk_check_every: Duration::from_secs(10),
            compress: Arc::new(compress::compress_file),
            close_wait: limits::CLOSE_COMPRESS_WAIT,
            open_wait: limits::OPEN_COMPRESS_WAIT,
            retention: retention::Hooks::default(),
        }
    }
}

/// Facts found while opening a session.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenInfo {
    /// Seconds since a previous run of this session stopped: since the later of its last heartbeat
    /// and the line with the highest `seq` of its stream files (a heartbeat comes only every
    /// `heartbeat_s`, task 0331). `None` for a new session; 0 when the clock is behind that time.
    pub gap_s: Option<f64>,
    /// Boot id stored in that heartbeat.
    pub prev_boot_id: Option<String>,
    /// First `seq` this run will write.
    pub next_seq: u64,
}

enum Control {
    Close { summary: serde_json::Value, reply: oneshot::Sender<anyhow::Result<()>> },
}

/// Producer side of the store. Cheap to clone.
#[derive(Clone)]
pub struct StoreHandle {
    tx: mpsc::Sender<Queued>,
    /// Stamps each record at [`StoreHandle::send`] (task 0287).
    clock: Arc<dyn Clock>,
    ctl: mpsc::Sender<Control>,
    targets: watch::Sender<Vec<PathTarget>>,
    dropped: Arc<AtomicU64>,
    /// False once the writer task has stopped without a close (records are lost from then on).
    alive: Arc<std::sync::atomic::AtomicBool>,
    incident: retention::Incident,
}

impl StoreHandle {
    /// Never blocks: on a full (or closed) queue the record is counted as dropped and a
    /// `DroppedRecords` event is written later. The line keeps the time of this call, not the
    /// time of the write.
    pub fn send(&self, rec: Record) {
        if self.tx.try_send(Queued::now(rec, self.clock.as_ref())).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Gives the targets of all paths for `meta.json` (task 0446). Never blocks. The writer puts
    /// them there when they add or change a value, at the latest at [`StoreHandle::close`].
    pub fn set_targets(&self, targets: Vec<PathTarget>) {
        self.targets.send_replace(targets);
    }

    /// Records dropped because the queue was full, since open.
    #[cfg(test)]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// True while the writer task runs. The monitor stops feeding the systemd watchdog
    /// when this turns false, so a dead writer leads to a restart instead of silent data loss.
    pub fn writer_alive(&self) -> bool {
        self.alive.load(Ordering::Relaxed) && !self.tx.is_closed()
    }

    /// Drains the queue, flushes, fsyncs, writes summary.json and stops the writer. Waits for
    /// the compression that runs now (with a time limit) and cancels the waiting ones: their
    /// files stay plain until the next open of the session.
    pub async fn close(self, summary: serde_json::Value) -> anyhow::Result<()> {
        let (reply, rx) = oneshot::channel();
        self.ctl.send(Control::Close { summary, reply }).await.map_err(|_| anyhow::anyhow!("store writer is not running"))?;
        rx.await.map_err(|_| anyhow::anyhow!("store writer stopped before close finished"))?
    }
}

/// Boot id of the running kernel, or "unknown".
pub fn boot_id() -> String {
    fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Creates/opens `<data_dir>/<session>/`, takes the exclusive lock, writes meta.json,
/// repairs files after a crash, continues `seq`, and starts the writer task.
pub async fn open(data_dir: &Path, meta: SessionMeta, cfg: &Storage, sink: impl Sink) -> anyhow::Result<(StoreHandle, OpenInfo)> {
    open_with(data_dir, meta, cfg, sink, Hooks::default()).await
}

pub(crate) async fn open_with(
    data_dir: &Path,
    meta: SessionMeta,
    cfg: &Storage,
    sink: impl Sink,
    hooks: Hooks,
) -> anyhow::Result<(StoreHandle, OpenInfo)> {
    meta::validate_session_name(&meta.session)?;
    let data_dir = data_dir.to_path_buf();
    let clock = hooks.clock.clone();
    let prep_clock = clock.clone();
    let prep = tokio::task::spawn_blocking(move || prepare(&data_dir, &meta, prep_clock.as_ref()))
        .await
        .map_err(|e| anyhow::anyhow!("store open task failed: {e}"))??;

    let queue_dropped = Arc::new(AtomicU64::new(0));
    let run = uuid::Uuid::new_v4().simple().to_string();
    let (tx, rx) = mpsc::channel(cfg.queue.max(1));
    let (ctl, ctl_rx) = mpsc::channel(1);
    let info = prep.info.clone();
    let alive = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let (targets, updates) = meta::TargetUpdates::channel(prep.session_dir.clone());
    let incident = hooks.retention.incident.clone();
    let mut w = Writer::new(WriterInit {
        dir: prep.session_dir,
        data_dir: prep.data_dir,
        run,
        next_seq: prep.info.next_seq,
        last_day: prep.last_day,
        cfg: cfg.clone(),
        sink: Arc::new(sink),
        hooks,
        rt: tokio::runtime::Handle::current(),
        queue_dropped: queue_dropped.clone(),
        boot_id: boot_id(),
        lock: prep.lock,
    });
    w.compress_old(prep.old_files);
    let alive2 = alive.clone();
    tokio::spawn(async move {
        run_writer(w, rx, ctl_rx, updates).await;
        alive2.store(false, Ordering::Relaxed);
    });
    Ok((StoreHandle { tx, clock, ctl, targets, dropped: queue_dropped, alive, incident }, info))
}

struct Prepared {
    data_dir: PathBuf,
    session_dir: PathBuf,
    lock: fd_lock::RwLock<File>,
    info: OpenInfo,
    last_day: Option<NaiveDate>,
    old_files: Vec<PathBuf>,
}

/// How a person finds the data dir of an error: the path is a home path, so no error holds it.
const WHICH_DATA_DIR: &str = "`data_dir` in the config or --data-dir; `linkwatch check` shows the path";

pub fn make_data_dir(dir: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(dir).map_err(|e| anyhow::anyhow!("cannot create data dir {}: {e} ({WHICH_DATA_DIR})", journal_dir(dir)))
}

/// Blocking part of `open`.
fn prepare(data_dir: &Path, meta: &SessionMeta, clock: &dyn Clock) -> anyhow::Result<Prepared> {
    make_data_dir(data_dir)?;
    let lock = take_lock(data_dir).map_err(|e| anyhow::anyhow!("{e:#} ({WHICH_DATA_DIR})"))?;
    let session_dir = data_dir.join(&meta.session);
    fs::create_dir_all(&session_dir).map_err(|e| anyhow::anyhow!("cannot create session dir {}: {e}", journal_dir(&session_dir)))?;

    let meta_path = session_dir.join(META_FILE);
    if read::read_json_file::<SessionMeta>(&meta_path).is_none() {
        let bytes = serde_json::to_vec_pretty(meta)?;
        write_atomic(&meta_path, &bytes).map_err(|e| anyhow::anyhow!("cannot write {}: {e}", journal_path(&meta_path)))?;
    }

    let now = clock.now();
    let rec = recover::recover_session(&session_dir, now.date_naive())
        .map_err(|e| anyhow::anyhow!("cannot recover session dir {}: {e}", journal_dir(&session_dir)))?;
    let hb = recover::latest_heartbeat(&session_dir);
    let stopped = hb.as_ref().map(|h| h.ts).max(rec.last_ts);
    let info = OpenInfo {
        gap_s: stopped.map(|t| ((now - t).num_milliseconds() as f64 / 1000.0).max(0.0)),
        prev_boot_id: hb.map(|h| h.boot_id),
        next_seq: rec.next_seq,
    };
    tracing::info!(
        dir = %journal_dir(&session_dir),
        next_seq = info.next_seq,
        gap_s = ?info.gap_s,
        truncated_bytes = rec.truncated_bytes,
        "store: session opened"
    );
    Ok(Prepared { data_dir: data_dir.to_path_buf(), session_dir, lock, info, last_day: rec.last_day, old_files: rec.old_files })
}

/// Takes the exclusive flock on `<data_dir>/.lock`.
fn take_lock(data_dir: &Path) -> anyhow::Result<fd_lock::RwLock<File>> {
    let path = data_dir.join(LOCK_FILE);
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| anyhow::anyhow!("cannot open lock file {}: {e}", journal_path(&path)))?;
    let mut lock = fd_lock::RwLock::new(file);
    match lock.try_write() {
        // The flock belongs to the open file: without its guard it stays until the writer drops `lock`.
        Ok(guard) => std::mem::forget(guard),
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
            anyhow::bail!("data dir {} is in use by another linkwatch instance (lock {LOCK_FILE} is held)", journal_dir(data_dir))
        }
        Err(e) => anyhow::bail!("cannot lock {}: {e}", journal_path(&path)),
    }
    Ok(lock)
}

/// Async half of the writer: receives batches and runs [`Writer`] methods on a blocking thread.
async fn run_writer(w: Writer, mut rx: mpsc::Receiver<Queued>, mut ctl: mpsc::Receiver<Control>, mut targets: meta::TargetUpdates) {
    let mut w = Some(w);
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let (mut ctl_open, mut targets_open) = (true, true);
    loop {
        let mut batch = Vec::new();
        tokio::select! {
            biased;
            c = ctl.recv(), if ctl_open => match c {
                Some(Control::Close { summary, reply }) => {
                    rx.close();
                    let mut rest = Vec::new();
                    while rx.recv_many(&mut rest, 1024).await > 0 {}
                    targets.save().await; // before `finish`, which releases the lock
                    let res = match w.take() {
                        Some(writer) => finish(writer, rest, Some(summary)).await,
                        None => Err(anyhow::anyhow!("store writer failed earlier")),
                    };
                    let _ = reply.send(res);
                    return;
                }
                None => ctl_open = false,
            },
            open = targets.changed(), if targets_open => {
                targets_open = open;
                if open {
                    targets.save().await;
                }
            }
            n = rx.recv_many(&mut batch, 512) => {
                if n == 0 {
                    // Every handle dropped without close: flush and stop.
                    targets.save().await;
                    if let Some(writer) = w.take()
                        && let Err(e) = finish(writer, Vec::new(), None).await
                    {
                        tracing::error!(error = %e, "store: final flush failed");
                    }
                    return;
                }
                w = blocking(w, move |w| w.process(batch)).await;
            }
            _ = tick.tick() => {
                w = blocking(w, |w| w.maintain()).await;
            }
        }
        if w.is_none() {
            tracing::error!("store: writer task lost its state; records are no longer stored");
            return;
        }
    }
}

async fn blocking(w: Option<Writer>, f: impl FnOnce(&mut Writer) + Send + 'static) -> Option<Writer> {
    let mut w = w?;
    match tokio::task::spawn_blocking(move || {
        f(&mut w);
        w
    })
    .await
    {
        Ok(w) => Some(w),
        Err(e) => {
            tracing::error!(error = %e, "store: writer step failed");
            None
        }
    }
}

async fn finish(w: Writer, rest: Vec<Queued>, summary: Option<serde_json::Value>) -> anyhow::Result<()> {
    let close_wait = w.close_wait();
    // First: from here on no waiting compression starts, also none that `rest` queues.
    w.stop_compressions();
    let joined = tokio::task::spawn_blocking(move || {
        let mut w = w;
        if !rest.is_empty() {
            w.process(rest);
        }
        let res = w.finish(summary);
        (w.take_compressions(), res, w)
    })
    .await
    .map_err(|e| anyhow::anyhow!("store close task failed: {e}"))?;
    let (compressions, res, w) = joined;
    let wait = async {
        for h in compressions {
            let _ = h.await;
        }
    };
    if tokio::time::timeout(close_wait, wait).await.is_err() {
        tracing::warn!("store: the running compression did not finish in time at close");
    }
    // Releases the lock after the running compression, or after the time limit. A compression
    // that goes on keeps the claim on its day file, so a new open leaves that file alone.
    drop(w);
    res
}

/// `<stream>-YYYYMMDD.jsonl`.
pub fn stream_file_name(stream: Stream, day: NaiveDate) -> String {
    format!("{}-{}.jsonl", stream.name(), day.format("%Y%m%d"))
}

/// A stream file found in a session directory.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamFile {
    pub stream: Stream,
    pub day: NaiveDate,
    pub gz: bool,
    pub path: PathBuf,
}

fn stream_from_name(s: &str) -> Option<Stream> {
    Stream::ALL.into_iter().find(|st| st.name() == s)
}

pub fn parse_stream_file(path: &Path) -> Option<StreamFile> {
    let name = path.file_name()?.to_str()?;
    let (base, gz) = match name.strip_suffix(".jsonl.gz") {
        Some(b) => (b, true),
        None => (name.strip_suffix(".jsonl")?, false),
    };
    let (stream, date) = base.split_once('-')?;
    if date.len() != 8 {
        return None;
    }
    let day = NaiveDate::parse_from_str(date, "%Y%m%d").ok()?;
    Some(StreamFile { stream: stream_from_name(stream)?, day, gz, path: path.to_path_buf() })
}

/// Stream files of `dir`, sorted by day; for one day the `.gz` comes before the `.jsonl`.
pub fn list_stream_files(dir: &Path) -> io::Result<Vec<StreamFile>> {
    let mut v: Vec<StreamFile> = fs::read_dir(dir)?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| parse_stream_file(&e.path()))
        .collect();
    v.sort_by(|a, b| a.day.cmp(&b.day).then(b.gz.cmp(&a.gz)).then_with(|| a.path.cmp(&b.path)));
    Ok(v)
}

/// Writes `path` atomically: `<path>.tmp`, fsync, rename, fsync of the directory.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let res = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res?;
    if let Some(dir) = path.parent() {
        sync_dir(dir);
    }
    Ok(())
}

/// Best-effort fsync of a directory (makes renames durable on Linux).
pub fn sync_dir(dir: &Path) {
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
}

#[cfg(test)]
mod tests;
