//! The one intake of marks "bad now" (task 0428, docs/design/canary-mark-and-stats.md §1.1 and
//! §1.2; ADR 0018 D2, option a: one event stream).
//!
//! - The web handler calls [`Desk::accept`] of [`desk`]; the CLI writes a request file to
//!   `<data_dir>/marks/in/` ([`write_request`]) that [`mark_loop`] reads every [`limits::POLL`].
//! - An accepted mark is one `mark` event at once, and one `mark` bundle trigger that the store holds
//!   until the window ends (`StoreHandle::evidence_at_window_end`). The tick loop does none of this.
//! - A mark that the store does not take is no mark: the sender gets an error. The CLI hears
//!   "recorded" only after the line is in the file (task 0607, design §1.4).
//! - The store applies the `MARK` day limit (`MARK_BUNDLES_PER_DAY`): the mark stays, its index
//!   entry says `mark_limit`, with one log line.

use super::*;
use crate::model::mark_limits::{MARK_MAX_AGO_S, MARK_MIN_GAP_S, MARK_REQUEST_MAX_BYTES, MARK_REQUEST_VERSION};
use crate::model::{Mark, MarkRefusal, MarkRequest, MarkSource, check_mark_input, mark_id};
use chrono::{DateTime, TimeDelta, Utc};
use lw_core::verdict::canary_health::{self, Facts};
use lw_store::{NotSent, Receipt, Stored};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use store::evidence::Trigger;

pub mod listed;
pub mod result;
use result::Outcome;

/// Limits of the intake.
pub mod limits {
    use std::time::Duration;
    /// How often the run reads the request dir (directory entries only, no inotify).
    pub const POLL: Duration = Duration::from_secs(5);
    /// The request dir under the data dir.
    pub const IN_DIR: &str = "marks/in";
    /// The mode of the request dir: the service (user `linkwatch`) writes and deletes; root writes
    /// with sudo. The group reads only.
    pub const DIR_MODE: u32 = 0o750;
    /// The mode of a request file: the service (group `linkwatch`) reads it.
    pub const FILE_MODE: u32 = 0o640;
    /// How long one pass waits for the store to say that its marks are in the file. The store needs
    /// some milliseconds. An SD card that does its own cleanup can stop a write for 1 to 2 s: 3 s
    /// keep such a mark from a false failure. A slower one (a disk that hangs) gives no result.
    pub const WRITE_WAIT: Duration = Duration::from_secs(3);
    /// How long the CLI waits for the result of its request: one [`POLL`], [`WRITE_WAIT`], and 2 s
    /// for a busy small host.
    pub const RESULT_WAIT: Duration = Duration::from_secs(POLL.as_secs() + WRITE_WAIT.as_secs() + 2);
    /// How often the CLI looks for the result: a person sees no delay.
    pub const RESULT_LOOK: Duration = Duration::from_millis(100);
    /// The run deletes a result that nobody took after this time: far above [`RESULT_WAIT`].
    pub const RESULT_KEEP: Duration = Duration::from_secs(60);
    /// The most bytes of a result file (a word and a mark id).
    pub const RESULT_MAX_BYTES: u64 = 512;
    /// How long the CLI looks for its mark in the event list. An older service answers before its
    /// store writes the line; the write takes some milliseconds.
    pub const LIST_LOOK: Duration = Duration::from_secs(2);
    /// The CLI reads only the events files written in this time: the mark, or the one it is merged
    /// with (10 s before), is newer. So it does not read the old sessions.
    pub const LIST_RECENT: Duration = Duration::from_secs(60);
}
use limits::*;

/// Why the intake made no mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The request failed a check of [`check_mark_input`], the gap rule or the format version.
    Input(MarkRefusal),
    /// Nothing records the mark now: no session runs, or the queue of its store is full.
    NotRunning,
}

/// Why [`Desk::place`] made no mark, with what the CLI must know.
enum NoMark {
    Input(MarkRefusal),
    /// Too soon after the mark `id`, which can still be on its way to the file.
    TooSoon {
        id: String,
        written: Receipt,
    },
    NotRunning,
    QueueFull,
}

impl From<NoMark> for Refused {
    fn from(n: NoMark) -> Self {
        match n {
            NoMark::Input(r) => Self::Input(r),
            NoMark::TooSoon { id, .. } => Self::Input(MarkRefusal::TooSoon(id)),
            NoMark::NotRunning | NoMark::QueueFull => Self::NotRunning,
        }
    }
}

/// A sink that stores a mark at once; `false`: it did not take the mark.
pub type Sink = Arc<dyn Fn(Mark) -> bool + Send + Sync>;

/// Where an accepted mark goes: the store of the session. The receipt says later if the mark is in
/// the event list.
pub type StoreSink = Arc<dyn Fn(Mark) -> Result<Receipt, NotSent> + Send + Sync>;

/// The last accepted mark (the gap rule).
struct Last {
    requested_at: DateTime<Utc>,
    id: String,
    written: Receipt,
}

#[derive(Default)]
struct DeskState {
    sink: Option<StoreSink>,
    last: Option<Last>,
    /// A counter for the 16 bits of the id.
    count: u16,
    /// Counts the opens: a guard closes only the open it made ([`OpenDesk`]).
    opened: u64,
}

/// The intake of the process: the web and the request files of the CLI both go through it.
pub struct Desk(Mutex<DeskState>);

static DESK: Desk = Desk::new();

/// The intake of this process.
pub fn desk() -> &'static Desk {
    &DESK
}

impl Default for Desk {
    fn default() -> Self {
        Self::new()
    }
}

impl Desk {
    pub const fn new() -> Self {
        Self(Mutex::new(DeskState { sink: None, last: None, count: 0, opened: 0 }))
    }

    /// A session opened: accepted marks go to `sink`.
    pub fn open(&self, sink: Sink) {
        self.open_store(Arc::new(move |m| if sink(m) { Ok(Receipt::stored()) } else { Err(NotSent::Closed) }));
    }

    /// [`Desk::open`] with the store of the session.
    pub fn open_store(&self, sink: StoreSink) {
        self.open_counted(sink);
    }

    fn open_counted(&self, sink: StoreSink) -> u64 {
        let mut st = self.0.lock().unwrap_or_else(|e| e.into_inner());
        st.opened += 1;
        st.sink = Some(sink);
        st.opened
    }

    /// [`Desk::open`] for the mark task of a session: the desk closes when the guard drops, also
    /// when the task is aborted or restarted (review 0428 r1 f7). A later open is not closed.
    pub fn open_guarded(&'static self, sink: StoreSink) -> OpenDesk {
        OpenDesk { desk: self, open: self.open_counted(sink) }
    }

    /// The session closed: no mark until the next one opens.
    pub fn close(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).sink = None;
    }

    /// Checks and records one request, for a sender that cannot wait for the disk (the web): the
    /// store has the mark in its queue, and a failed write gives only a line in the journal.
    pub fn accept(&self, req: &MarkRequest, source: MarkSource, now: DateTime<Utc>) -> Result<Mark, Refused> {
        self.place(req, source, now).map(|(mark, _)| mark).map_err(Refused::from)
    }

    /// Checks one request and gives its mark to the store. The gap rule compares the request times,
    /// so a double click is one mark, and the files that waited while the service was down are each
    /// a mark. A mark that the store does not take, or does not write, is no mark and makes no gap.
    fn place(&self, req: &MarkRequest, source: MarkSource, now: DateTime<Utc>) -> Result<(Mark, Receipt), NoMark> {
        let mut st = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(sink) = st.sink.clone() else { return Err(NoMark::NotRunning) };
        if let Some(last) = st.last.as_ref().filter(|l| l.written.now() != Stored::No)
            && (req.requested_at - last.requested_at).num_seconds().abs() < MARK_MIN_GAP_S
        {
            return Err(NoMark::TooSoon { id: last.id.clone(), written: last.written.clone() });
        }
        st.count = st.count.wrapping_add(1);
        let random = (now.timestamp_subsec_nanos() as u16) ^ st.count.wrapping_mul(0x9e37);
        let mark = make(req, source, now, random).map_err(NoMark::Input)?;
        // The sink only queues (no wait, no file work), so it runs under the lock: the gap and the
        // record are one step.
        let written = sink(mark.clone()).map_err(|e| match e {
            NotSent::Closed => NoMark::NotRunning,
            NotSent::Full => {
                warn!("a mark was refused: the record queue of the store is full");
                NoMark::QueueFull
            }
        })?;
        st.last = Some(Last { requested_at: req.requested_at, id: mark.id.clone(), written: written.clone() });
        Ok((mark, written))
    }
}

/// The desk of a running mark task ([`Desk::open_guarded`]): its drop closes that open.
pub struct OpenDesk {
    desk: &'static Desk,
    open: u64,
}

impl Drop for OpenDesk {
    fn drop(&mut self) {
        let mut st = self.desk.0.lock().unwrap_or_else(|e| e.into_inner());
        if st.opened == self.open {
            st.sink = None;
        }
    }
}

/// The mark of one request: `at` = request time - `ago_s`; `late` when the request is older than
/// `MARK_MAX_AGO_S`.
fn make(req: &MarkRequest, source: MarkSource, now: DateTime<Utc>, random: u16) -> Result<Mark, MarkRefusal> {
    if req.v > MARK_REQUEST_VERSION {
        return Err(MarkRefusal::NewerVersion);
    }
    let note = check_mark_input(req.note.as_deref(), req.ago_s)?;
    let at = req.requested_at - TimeDelta::seconds(i64::from(req.ago_s));
    let late = now - req.requested_at > TimeDelta::seconds(i64::from(MARK_MAX_AGO_S));
    Ok(Mark { id: mark_id(at, random), at, source, note, late })
}

/// The request of the web: now, with the person's `ago_s` and note.
pub fn web_request(note: Option<String>, ago_s: u32, now: DateTime<Utc>) -> MarkRequest {
    MarkRequest { v: MARK_REQUEST_VERSION, requested_at: now, ago_s, note }
}

/// `<data_dir>/marks/in`.
pub fn in_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(IN_DIR)
}

/// Writes one request file of the CLI (atomic: a hidden temporary file, then a rename). The dir
/// must exist: the service makes it ([`io::ErrorKind::NotFound`]: linkwatch has not run yet).
pub fn write_request(data_dir: &Path, req: &MarkRequest) -> io::Result<PathBuf> {
    let dir = in_dir(data_dir);
    let group = dir_group(&dir)?;
    let name = format!("{}-{}", Utc::now().format("%Y%m%dT%H%M%S%9fZ"), std::process::id());
    let (tmp, done) = (dir.join(format!(".{name}.tmp")), dir.join(format!("{name}.json")));
    let mut f = open_new(&tmp)?;
    f.write_all(&serde_json::to_vec(req).map_err(io::Error::other)?)?;
    f.sync_all()?;
    // The group of the dir (`linkwatch`), so the service can read a file that root wrote.
    give_group(&tmp, group);
    std::fs::rename(&tmp, &done)?;
    Ok(done)
}

/// The group of the request dir (`None`: this system has no groups).
#[cfg(unix)]
fn dir_group(dir: &Path) -> io::Result<Option<u32>> {
    use std::os::unix::fs::MetadataExt;
    Ok(Some(std::fs::metadata(dir)?.gid()))
}

#[cfg(not(unix))]
fn dir_group(dir: &Path) -> io::Result<Option<u32>> {
    std::fs::metadata(dir).map(|_| None)
}

/// A new file with [`FILE_MODE`] where the system has modes.
#[cfg(unix)]
fn open_new(path: &Path) -> io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().write(true).create_new(true).mode(FILE_MODE).open(path)
}

#[cfg(not(unix))]
fn open_new(path: &Path) -> io::Result<std::fs::File> {
    std::fs::OpenOptions::new().write(true).create_new(true).open(path)
}

#[cfg(unix)]
fn give_group(path: &Path, group: Option<u32>) {
    let _ = std::os::unix::fs::chown(path, None, group);
}

#[cfg(not(unix))]
fn give_group(_path: &Path, _group: Option<u32>) {}

/// Makes the request dir with [`DIR_MODE`] (the run, at open).
#[cfg(unix)]
fn make_in_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new().recursive(true).mode(DIR_MODE).create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(DIR_MODE))
}

#[cfg(not(unix))]
fn make_in_dir(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)
}

/// One pass of the intake over the request dir: each request goes to `desk`, and its result is
/// written beside it for the CLI that waits ([`result`]). Blocking file work.
pub fn take_requests(dir: &Path, desk: &Desk) {
    take_requests_within(dir, desk, WRITE_WAIT);
}

/// [`take_requests`] with its own limit for the store (a test on a slow host waits longer).
pub fn take_requests_within(dir: &Path, desk: &Desk, write_wait: std::time::Duration) {
    result::delete_old(dir);
    let requests = read_requests(dir);
    let limit = Instant::now() + write_wait;
    for (file, req) in requests {
        // No outcome: the CLI says that it does not know, never that there is a mark.
        let Some(outcome) = req.map_or(Some(Outcome::Refused), |r| outcome_of(desk, &r, limit)) else { continue };
        if let Err(e) = result::write(&file, &outcome) {
            warn!(error = %e, "cannot write the result of a mark request");
        }
    }
}

/// Gives one request of the CLI to `desk` and waits until `limit` for the store. `None`: the store
/// did not say in time if the mark is in the event list.
fn outcome_of(desk: &Desk, req: &MarkRequest, limit: Instant) -> Option<Outcome> {
    loop {
        let (id, written, merged) = match desk.place(req, MarkSource::Cli, Utc::now()) {
            Ok((mark, written)) => (mark.id, written, false),
            Err(NoMark::TooSoon { id, written }) => (id, written, true),
            Err(NoMark::QueueFull) => return Some(Outcome::Refused), // `place` wrote the journal line
            Err(NoMark::Input(refused)) => {
                warn!(?refused, "a mark request of the CLI made no mark");
                return Some(Outcome::Refused);
            }
            Err(NoMark::NotRunning) => {
                warn!("a mark request of the CLI made no mark: the session is closed");
                return Some(Outcome::NotRunning);
            }
        };
        return match written.wait_until(limit) {
            Stored::Yes if merged => {
                info!(mark = %id, "a mark request of the CLI made no mark of its own: too soon after another one");
                Some(Outcome::Merged { id })
            }
            Stored::Yes => Some(Outcome::Recorded { id }),
            // The other mark is lost, so it makes no gap: this request is a mark of its own.
            Stored::No if merged => continue,
            Stored::No => Some(Outcome::Refused), // the store wrote the journal line
            Stored::Waiting => {
                warn!("the store did not say in time if a mark is in the event list");
                None
            }
        };
    }
}

/// Reads and deletes every request file, oldest request first. A file that is too large or does
/// not parse is deleted with one warning that holds no text of it, and gives None.
fn read_requests(dir: &Path) -> Vec<(PathBuf, Option<MarkRequest>)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !name.ends_with(".json") {
            continue;
        }
        let path = e.path();
        let req = read_one(&path).inspect_err(|why| warn!(file = %name, "mark request dropped: {why}")).ok();
        if let Err(err) = std::fs::remove_file(&path) {
            warn!(file = %name, error = %err, "cannot delete a mark request file");
        }
        out.push((path, req));
    }
    out.sort_by_key(|(_, r)| r.as_ref().map(|r| r.requested_at));
    out
}

fn read_one(path: &Path) -> Result<MarkRequest, &'static str> {
    let len = std::fs::symlink_metadata(path).map_err(|_| "cannot read it")?.len();
    if len > MARK_REQUEST_MAX_BYTES {
        return Err("the file is too large");
    }
    let bytes = std::fs::read(path).map_err(|_| "cannot read it")?;
    serde_json::from_slice(&bytes).map_err(|_| "the file does not parse")
}

/// The trigger of a mark: window its time - 120 s to + 60 s, no path, no network cause. The store
/// asks for the live part at the window end. Never the note (ADR 0018 D5).
fn trigger(m: &Mark) -> Trigger {
    Trigger { kind: EvidenceKind::Mark, onset: m.at, end: m.at, paths: Vec::new(), network_caused: None, live: None }
}

/// The live part of a mark bundle: the live verdict now (the window end) and the live health mark.
fn live_part(live: &Live) -> EvidenceLive {
    let run = crate::bundle_task::run_facts(live);
    let now = live.read(|s| s.verdict);
    let stalled = now.is_some_and(|v| v.host_stalled);
    let health = canary_health::live(&Facts::tick(Utc::now(), run.readiness, stalled, &run.host_alerts));
    EvidenceLive { verdict: now.map(|v| v.verdict), canary: health.stored(), network_caused: None }
}

/// The sink of a session: the event at once; the trigger when the window ends, unless the mark is
/// late and its window is before the session (not on disk). The store holds the trigger, so it
/// needs no mark task (task 0607).
fn store_sink(store: Arc<store::StoreHandle>, live: Live, started: Option<DateTime<Utc>>) -> StoreSink {
    let live_now: store::evidence::LiveNow = Arc::new(move || live_part(&live));
    Arc::new(move |m: Mark| {
        // A closed store (a slow stop, a restart) drops every record: no mark (review 0428 r1 f7).
        if !store.writer_alive() {
            return Err(NotSent::Closed);
        }
        let on_disk = !m.late || started.is_some_and(|s| m.at >= s);
        let trigger = trigger(&m);
        let written = store.send_confirmed(Record::Event(EventKind::Mark(m)))?;
        if on_disk {
            store.evidence_at_window_end(trigger, written.clone(), live_now.clone());
        }
        Ok(written)
    })
}

/// The mark task of a session: opens the intake and reads the request dir.
pub(crate) async fn mark_loop(ctx: Ctx) -> anyhow::Result<()> {
    let dir = in_dir(&ctx.cfg.data_dir);
    if let Err(e) = make_in_dir(&dir) {
        warn!(error = %e, "cannot make the mark request dir; `linkwatch mark` cannot reach the service");
    }
    let started = ctx.live.read(|s| s.started);
    let _open = desk().open_guarded(store_sink(ctx.store.clone(), ctx.live.clone(), started));
    let mut rx = ctx.shutdown.clone();
    loop {
        let d = dir.clone();
        let _ = tokio::task::spawn_blocking(move || take_requests(&d, desk())).await;
        if sleep_or_stop(&mut rx, POLL).await {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests;
