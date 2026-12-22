//! The evidence level of the run (task 0431, docs/design/evidence-levels.md §5 and §6). It reads
//! the runtime file of `deep` at the start and every 10 s (mtime check), ends `deep` at `until`, at
//! 72 h of CLOCK_BOOTTIME, or on low disk, and records each change as one `evidence_level` event.
//! The Wi-Fi and host tasks read the intervals in force ([`LevelNow`]); the tick loop does not.
//! The file helpers are public: the CLI and the web write and read the same file.

use super::*;
use config::evidence::SourceSet;
pub use config::evidence::{RESTART_LINE, RUNTIME_FILE, RuntimeFile, SetBy, effective_level, limits as level_limits};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

mod cache;
pub use cache::{LevelCache, last_level_event_kept, level_lines_read};

mod limits {
    use std::time::Duration;
    /// How often the run looks at the runtime file (mtime check; design §5 rule 5).
    pub(super) const POLL: Duration = Duration::from_secs(10);
    /// The longest `deep` against a clock that steps back: CLOCK_BOOTTIME from the first read.
    /// The same hours as the request limit (`lw_config::evidence::limits::DEEP_MAX_HOURS`).
    pub(super) const DEEP_BOOT_MAX_NS: u64 = super::level_limits::DEEP_MAX_HOURS as u64 * 3600 * 1_000_000_000;
    /// The runtime file is about 150 bytes; a larger file is not ours.
    pub(super) const MAX_FILE_BYTES: u64 = 4096;
    /// A session whose heartbeat is older than this (and at least 3 heartbeat periods) is not running.
    pub(super) const LIVE_HEARTBEAT_S: u64 = 60;
}

/// The sources in force, shared by the tasks of one session.
#[derive(Clone, Default)]
pub(crate) struct LevelNow(Arc<RwLock<SourceSet>>);

impl LevelNow {
    fn set(&self, s: SourceSet) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = s;
    }

    /// `deep` is in force: the trace and the PMTU probe run (task 0226, `SourceSet::deep`).
    pub(crate) fn deep(&self) -> bool {
        self.0.read().unwrap_or_else(|e| e.into_inner()).deep
    }

    /// The intervals in force: `base` with the `deep` rule of `SourceSet::intervals`.
    pub(crate) fn intervals(&self, base: &config::Intervals) -> config::Intervals {
        self.0.read().unwrap_or_else(|e| e.into_inner()).intervals(base)
    }
}

/// One change of the level in force.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Change {
    pub level: EvidenceLevel,
    pub until: Option<chrono::DateTime<chrono::Utc>>,
    pub why: LevelWhy,
    pub sources: SourceSet,
}

/// The rule of the level in force between two reads. Pure: the caller gives the file text, the
/// wall time, CLOCK_BOOTTIME and the disk state.
pub(crate) struct LevelState {
    configured: EvidenceLevel,
    last: Option<(EvidenceLevel, Option<chrono::DateTime<chrono::Utc>>)>,
    /// CLOCK_BOOTTIME of the first read of the current `deep` request.
    deep_since: Option<(chrono::DateTime<chrono::Utc>, u64)>,
}

/// What one read gives: the change (None when the level stays) and whether the file must go.
pub(crate) struct Step {
    pub change: Option<Change>,
    pub delete: bool,
}

impl LevelState {
    pub(crate) fn new(configured: EvidenceLevel) -> Self {
        Self { configured, last: None, deep_since: None }
    }

    pub(crate) fn step(&mut self, text: Option<&str>, now: chrono::DateTime<chrono::Utc>, boot_ns: u64, disk_ok: bool) -> Step {
        let (mut level, mut until) = effective_level(self.configured, text, now);
        let mut end = LevelWhy::RuntimeEnd;
        if let (EvidenceLevel::Deep, Some(u)) = (level, until) {
            let since = match self.deep_since {
                Some((same, ns)) if same == u => ns,
                _ => boot_ns,
            };
            self.deep_since = Some((u, since));
            let over = boot_ns.saturating_sub(since) >= limits::DEEP_BOOT_MAX_NS;
            if over || !disk_ok {
                end = if over { LevelWhy::RuntimeEnd } else { LevelWhy::LowDisk };
                (level, until) = (self.configured, None);
            }
        }
        if level != EvidenceLevel::Deep {
            self.deep_since = None;
        }
        let delete = text.is_some() && level != EvidenceLevel::Deep;
        let now_state = (level, until);
        if self.last == Some(now_state) {
            return Step { change: None, delete };
        }
        let why = match self.last {
            _ if level == EvidenceLevel::Deep => {
                if self.last.is_none() {
                    LevelWhy::Start
                } else {
                    LevelWhy::RuntimeSet
                }
            }
            // A file that this read ends: also at the start (design §8 row 2).
            _ if delete => end,
            None => LevelWhy::Start,
            Some((EvidenceLevel::Deep, _)) => LevelWhy::RuntimeOff,
            Some(_) => LevelWhy::Config,
        };
        self.last = Some(now_state);
        let sources = SourceSet::of(self.configured, level);
        Step { change: Some(Change { level, until, why, sources }), delete }
    }

    /// The wait before the next read: [`limits::POLL`], or less to wake at `until`.
    pub(crate) fn wait(&self, now: chrono::DateTime<chrono::Utc>) -> Duration {
        let to_end = self.last.and_then(|(_, u)| u).and_then(|u| (u - now).to_std().ok());
        to_end.map_or(limits::POLL, |d| d.clamp(Duration::from_millis(200), limits::POLL))
    }
}

/// What the level task asks the host. Tests give a fake journal and a fake disk.
pub(crate) struct LevelIo {
    pub data_dir: PathBuf,
    pub min_free_bytes: u64,
    pub free_bytes: fn(&Path) -> Option<u64>,
    /// The source opens for this process now (the journal reader of 0423).
    pub opens: Box<dyn Fn(LevelSource) -> bool + Send>,
}

/// The level task between two reads: the rule, and the last file text with its stamp.
pub(crate) struct LevelTask {
    pub state: LevelState,
    text: Option<String>,
    stamp: Option<Option<(SystemTime, u64)>>,
}

impl LevelTask {
    pub(crate) fn new(configured: EvidenceLevel) -> Self {
        Self { state: LevelState::new(configured), text: None, stamp: None }
    }

    /// One read: the file again when its stamp changed, then the rule. The event of a change has
    /// the sources that did not open (`not_met`).
    pub(crate) fn poll(
        &mut self,
        io: &LevelIo,
        now: chrono::DateTime<chrono::Utc>,
        boot_ns: u64,
    ) -> Option<(EvidenceLevelEvent, SourceSet)> {
        let path = runtime_path(&io.data_dir);
        let stamp_of = |p: &Path| std::fs::metadata(p).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        let stamp = stamp_of(&path);
        if self.stamp != Some(stamp) {
            self.text = read_runtime(&io.data_dir);
            self.stamp = Some(stamp);
        }
        let disk_ok = config::evidence::deep_disk_ok((io.free_bytes)(&io.data_dir), io.min_free_bytes);
        let step = self.state.step(self.text.as_deref(), now, boot_ns, disk_ok);
        // Delete only the file that was read: a new request written since then stays (r1 f6).
        if step.delete && self.stamp == Some(stamp_of(&path)) {
            if let Err(e) = remove_runtime(&io.data_dir) {
                warn!("cannot delete {}: {}", store::session_id::journal_path(&path), store::session_id::journal_error(&path, &e));
            }
            (self.text, self.stamp) = (None, None);
        }
        let c = step.change?;
        let not_met = c.sources.opened().into_iter().filter(|s| !(io.opens)(*s)).collect();
        let ev = EvidenceLevelEvent { level: c.level, configured: self.state.configured, until: c.until, why: c.why, not_met };
        Some((ev, c.sources))
    }
}

/// The task of a session: one event at the start and one at each change. The wait is async and
/// each read is one short blocking call, so no thread outlives an aborted run.
pub(super) async fn level_loop(ctx: Ctx) -> anyhow::Result<()> {
    let ifaces = ctx.ifaces.clone();
    let mut io = LevelIo {
        data_dir: ctx.cfg.data_dir.clone(),
        min_free_bytes: ctx.cfg.storage.min_free_bytes,
        free_bytes: store::free_bytes,
        opens: Box::new(move |s| match s {
            LevelSource::Journal => journal_opens(&ifaces.get()),
            LevelSource::Other => false,
        }),
    };
    let mut task = LevelTask::new(ctx.cfg.evidence.level);
    let mut rx = ctx.shutdown.clone();
    loop {
        let now = chrono::Utc::now();
        let (t, i, found) = tokio::task::spawn_blocking(move || {
            let found = task.poll(&io, now, clock::boot_ns());
            (task, io, found)
        })
        .await
        .context("level read")?;
        (task, io) = (t, i);
        if let Some((ev, sources)) = found {
            info!(level = ev.level.as_str(), why = ?ev.why, not_met = ?ev.not_met, "evidence level");
            ctx.evidence.set(sources);
            ctx.emit(EventKind::EvidenceLevel(ev));
        }
        if sleep_or_stop(&mut rx, task.state.wait(now)).await {
            return Ok(());
        }
    }
}

/// The journal opens for this process now: its own try, not the drop-in file (design §8 row 4).
fn journal_opens(ifaces: &[(String, IfaceRole)]) -> bool {
    lw_sense::journal::Reader::open(&lw_sense::journal::default_dirs(), Path::new("/"), ifaces).is_ok()
}

/// `<data_dir>/evidence-level.json`.
pub fn runtime_path(data_dir: &Path) -> PathBuf {
    data_dir.join(RUNTIME_FILE)
}

/// The text of the runtime file; None when it is missing, unreadable or too large.
pub fn read_runtime(data_dir: &Path) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(runtime_path(data_dir)).ok()?.take(limits::MAX_FILE_BYTES + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= limits::MAX_FILE_BYTES).then_some(text)
}

/// Writes the runtime file atomically (a temporary file in the same directory, then a rename).
/// The file gets the owner of the data dir, so the service can read it after a write by root.
/// The owner change is `fchown` on the open file, never by path: the data dir belongs to the
/// service user, who could put a symlink at the path between the open and the change (r1 f2).
pub fn write_runtime(data_dir: &Path, f: &RuntimeFile) -> std::io::Result<()> {
    use std::io::Write;
    let body = serde_json::to_vec(f).map_err(std::io::Error::other)?;
    let tmp = data_dir.join(format!(".{RUNTIME_FILE}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    let mut file = open_runtime_tmp(&tmp)?;
    file.write_all(&body)?;
    file.sync_all()?;
    if let Err(e) = give_owner_of_dir(&file, data_dir) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, runtime_path(data_dir))
}

/// A new file with mode 0640 where the system has modes.
#[cfg(unix)]
fn open_runtime_tmp(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o640).open(path)
}

#[cfg(not(unix))]
fn open_runtime_tmp(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new().write(true).create_new(true).open(path)
}

/// `fchown` on the open file (never by path); a refusal for lack of rights is not an error.
#[cfg(unix)]
fn give_owner_of_dir(file: &std::fs::File, data_dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let dir = std::fs::metadata(data_dir)?;
    match std::os::unix::fs::fchown(file, Some(dir.uid()), Some(dir.gid())) {
        Err(e) if e.kind() != std::io::ErrorKind::PermissionDenied => Err(e),
        _ => Ok(()),
    }
}

/// Another system: the file keeps the owner of the writer.
#[cfg(not(unix))]
fn give_owner_of_dir(_file: &std::fs::File, data_dir: &Path) -> std::io::Result<()> {
    std::fs::metadata(data_dir).map(|_| ())
}

/// Removes the runtime file. `Ok(false)`: there was none.
pub fn remove_runtime(data_dir: &Path) -> std::io::Result<bool> {
    match std::fs::remove_file(runtime_path(data_dir)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// The directory of the running session: the newest one, when its newest run has not stopped and its
/// heartbeat is of the last minute (at least 3 periods of `heartbeat_s`). None: linkwatch is not
/// running. Without `summary.json` no run of the session closed, so the events are not read. With it,
/// the file can be of the run before a restart: the event lines decide (task 0638).
pub fn live_session_dir(data_dir: &Path, now: chrono::DateTime<chrono::Utc>, heartbeat_s: u64) -> Option<PathBuf> {
    let mut sessions = store::read::sessions(data_dir);
    sessions.sort_by_key(|s| std::cmp::Reverse(s.1.started));
    let (dir, _) = sessions.into_iter().next()?;
    let window = limits::LIVE_HEARTBEAT_S.max(heartbeat_s.saturating_mul(3));
    let beat = store::read::last_heartbeat(&dir)?;
    let fresh = (now - beat).num_seconds().unsigned_abs() <= window;
    let stopped = || dir.join(store::SUMMARY_FILE).exists() && store::newest_run_stopped(&dir);
    (fresh && !stopped()).then_some(dir)
}

/// The last `evidence_level` event of a session.
pub fn last_level_event(session_dir: &Path) -> Option<EvidenceLevelEvent> {
    store::read::iter(session_dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::EvidenceLevel(ev)) => Some(ev),
            _ => None,
        })
        .last()
}

#[cfg(test)]
#[path = "level_task_tests.rs"]
mod tests;
