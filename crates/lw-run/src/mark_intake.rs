//! The one intake of marks "bad now" (task 0428, docs/design/canary-mark-and-stats.md §1.1 and
//! §1.2; ADR 0018 D2, option a: one event stream).
//!
//! - The web handler calls [`Desk::accept`] of [`desk`]; the CLI writes a request file to
//!   `<data_dir>/marks/in/` ([`write_request`]) that [`mark_loop`] reads every [`limits::POLL`].
//! - An accepted mark is one `mark` event at once, and one `mark` bundle trigger at its time +
//!   [`limits::TRIGGER_AFTER_S`] (the window ends then). The tick loop does none of this.
//! - The store applies the `MARK` day limit (`MARK_BUNDLES_PER_DAY`): the mark stays, its index
//!   entry says `mark_limit`, with one log line.

use super::*;
use crate::model::mark_limits::{MARK_MAX_AGO_S, MARK_MIN_GAP_S, MARK_REQUEST_MAX_BYTES, MARK_REQUEST_VERSION};
use crate::model::{Mark, MarkRefusal, MarkRequest, MarkSource, check_mark_input, mark_id};
use chrono::{DateTime, TimeDelta, Utc};
use lw_core::verdict::canary_health::{self, Facts};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use store::evidence::Trigger;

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
    /// A mark trigger goes to the store at the mark time + this (ADR 0018 D2: the window ends then).
    pub const TRIGGER_AFTER_S: i64 = 60;
    /// How long the CLI waits for the result of its request: one [`POLL`], and 2 s for the 1 s step
    /// of the loop and a busy small host.
    pub const RESULT_WAIT: Duration = Duration::from_secs(POLL.as_secs() + 2);
    /// How often the CLI looks for the result: a person sees no delay.
    pub const RESULT_LOOK: Duration = Duration::from_millis(100);
    /// The run deletes a result that nobody took after this time: far above [`RESULT_WAIT`].
    pub const RESULT_KEEP: Duration = Duration::from_secs(60);
    /// The most bytes of a result file (a word and a mark id).
    pub const RESULT_MAX_BYTES: u64 = 512;
}
use limits::*;

/// Why the intake made no mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The request failed a check of [`check_mark_input`], the gap rule or the format version.
    Input(MarkRefusal),
    /// No session runs: nothing records the mark.
    NotRunning,
}

/// Where an accepted mark goes: the `mark` event and the trigger queue of the session. `false`:
/// nothing took the mark (the store of the session is closed).
pub type Sink = Arc<dyn Fn(Mark) -> bool + Send + Sync>;

#[derive(Default)]
struct DeskState {
    sink: Option<Sink>,
    /// The request time and the id of the last accepted mark (the gap rule).
    last: Option<(DateTime<Utc>, String)>,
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
        self.open_counted(sink);
    }

    fn open_counted(&self, sink: Sink) -> u64 {
        let mut st = self.0.lock().unwrap_or_else(|e| e.into_inner());
        st.opened += 1;
        st.sink = Some(sink);
        st.opened
    }

    /// [`Desk::open`] for the mark task of a session: the desk closes when the guard drops, also
    /// when the task is aborted or restarted (review 0428 r1 f7). A later open is not closed.
    pub fn open_guarded(&'static self, sink: Sink) -> OpenDesk {
        OpenDesk { desk: self, open: self.open_counted(sink) }
    }

    /// The session closed: no mark until the next one opens.
    pub fn close(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).sink = None;
    }

    /// Checks and records one request. The gap rule compares the request times, so a double
    /// click is one mark, and the files that waited while the service was down are each a mark.
    /// A mark that the sink does not take is no mark: [`Refused::NotRunning`], and no gap.
    pub fn accept(&self, req: &MarkRequest, source: MarkSource, now: DateTime<Utc>) -> Result<Mark, Refused> {
        let mut st = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(sink) = st.sink.clone() else { return Err(Refused::NotRunning) };
        if let Some((t, id)) = &st.last
            && (req.requested_at - *t).num_seconds().abs() < MARK_MIN_GAP_S
        {
            return Err(Refused::Input(MarkRefusal::TooSoon(id.clone())));
        }
        st.count = st.count.wrapping_add(1);
        let random = (now.timestamp_subsec_nanos() as u16) ^ st.count.wrapping_mul(0x9e37);
        let mark = make(req, source, now, random).map_err(Refused::Input)?;
        // The sink only queues (no wait, no file work), so it runs under the lock: the gap and the
        // record are one step.
        if !sink(mark.clone()) {
            return Err(Refused::NotRunning);
        }
        st.last = Some((req.requested_at, mark.id.clone()));
        Ok(mark)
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
    result::delete_old(dir);
    for (file, req) in read_requests(dir) {
        let outcome = match req.map(|r| desk.accept(&r, MarkSource::Cli, Utc::now())) {
            Some(Ok(mark)) => Outcome::Recorded { id: mark.id },
            Some(Err(r)) => {
                warn!(refused = ?r, "a mark request of the CLI made no mark");
                match r {
                    Refused::Input(MarkRefusal::TooSoon(id)) => Outcome::Merged { id },
                    Refused::Input(_) => Outcome::Refused,
                    Refused::NotRunning => Outcome::NotRunning,
                }
            }
            None => Outcome::Refused,
        };
        if let Err(e) = result::write(&file, &outcome) {
            warn!(error = %e, "cannot write the result of a mark request");
        }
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

/// The marks whose trigger waits for the end of the window.
#[derive(Default)]
pub(crate) struct Due(Vec<Mark>);

impl Due {
    pub(crate) fn push(&mut self, m: Mark) {
        self.0.push(m);
    }

    /// The marks whose time + [`TRIGGER_AFTER_S`] has come.
    pub(crate) fn take_due(&mut self, now: DateTime<Utc>) -> Vec<Mark> {
        let (due, wait) = std::mem::take(&mut self.0).into_iter().partition(|m| now - m.at >= TimeDelta::seconds(TRIGGER_AFTER_S));
        self.0 = wait;
        due
    }

    pub(crate) fn take_all(&mut self) -> Vec<Mark> {
        std::mem::take(&mut self.0)
    }
}

/// The trigger of a mark: window its time - 120 s to + 60 s, no path, no network cause; `live`:
/// the live verdict and health mark at the window end. Never the note (ADR 0018 D5).
pub(crate) fn trigger(m: &Mark, live: Option<EvidenceLive>) -> Trigger {
    Trigger { kind: EvidenceKind::Mark, onset: m.at, end: m.at, paths: Vec::new(), network_caused: None, live }
}

/// The live part of a mark bundle: the live verdict now (the window end) and the live health mark.
fn live_part(live: &Live) -> EvidenceLive {
    let run = crate::bundle_task::run_facts(live);
    let now = live.read(|s| s.verdict);
    let stalled = now.is_some_and(|v| v.host_stalled);
    let health = canary_health::live(&Facts::tick(Utc::now(), run.readiness, stalled, &run.host_alerts));
    EvidenceLive { verdict: now.map(|v| v.verdict), canary: health.stored(), network_caused: None }
}

/// The sink of a session: the event at once; the trigger later, unless the mark is late and its
/// window is before the session (not on disk).
fn store_sink(store: Arc<store::StoreHandle>, due: Arc<Mutex<Due>>, started: Option<DateTime<Utc>>) -> Sink {
    Arc::new(move |m: Mark| {
        // A closed store (a slow stop, a restart) drops every record: no mark (review 0428 r1 f7).
        if !store.writer_alive() {
            return false;
        }
        let on_disk = !m.late || started.is_some_and(|s| m.at >= s);
        store.send(Record::Event(EventKind::Mark(m.clone())));
        if on_disk {
            due.lock().unwrap_or_else(|e| e.into_inner()).push(m);
        }
        true
    })
}

/// The mark task of a session: opens the intake, reads the request dir, sends due triggers.
pub(crate) async fn mark_loop(ctx: Ctx) -> anyhow::Result<()> {
    let dir = in_dir(&ctx.cfg.data_dir);
    if let Err(e) = make_in_dir(&dir) {
        warn!(error = %e, "cannot make the mark request dir; `linkwatch mark` cannot reach the service");
    }
    let due = Arc::new(Mutex::new(Due::default()));
    let started = ctx.live.read(|s| s.started);
    let open = desk().open_guarded(store_sink(ctx.store.clone(), due.clone(), started));
    let mut rx = ctx.shutdown.clone();
    let mut last_read: Option<std::time::Instant> = None;
    loop {
        let ready = due.lock().unwrap_or_else(|e| e.into_inner()).take_due(Utc::now());
        for m in ready {
            ctx.store.evidence(trigger(&m, Some(live_part(&ctx.live))));
        }
        if last_read.is_none_or(|t| t.elapsed() >= POLL) {
            last_read = Some(std::time::Instant::now());
            let d = dir.clone();
            let _ = tokio::task::spawn_blocking(move || take_requests(&d, desk())).await;
        }
        if sleep_or_stop(&mut rx, Duration::from_secs(1)).await {
            break;
        }
    }
    drop(open);
    // The session ends: the bundles of the marks that wait hold what is on disk now.
    for m in due.lock().unwrap_or_else(|e| e.into_inner()).take_all() {
        ctx.store.evidence(trigger(&m, Some(live_part(&ctx.live))));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t(s: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap() + TimeDelta::seconds(s)
    }

    fn req(at: i64, ago_s: u32, note: Option<&str>) -> MarkRequest {
        MarkRequest { v: MARK_REQUEST_VERSION, requested_at: t(at), ago_s, note: note.map(Into::into) }
    }

    /// A desk whose sink keeps the marks.
    fn open_desk() -> (Desk, Arc<Mutex<Vec<Mark>>>) {
        let got = Arc::new(Mutex::new(Vec::new()));
        let g = got.clone();
        let d = Desk::new();
        d.open(Arc::new(move |m| {
            g.lock().unwrap().push(m);
            true
        }));
        (d, got)
    }

    #[test]
    fn a_mark_is_at_the_request_time_minus_ago_and_a_double_click_is_one_mark() {
        let (d, got) = open_desk();
        let m = d.accept(&req(0, 30, Some("  call froze ")), MarkSource::Web, t(0)).unwrap();
        assert_eq!((m.at, m.note.as_deref(), m.late, m.source), (t(-30), Some("call froze"), false, MarkSource::Web));
        assert!(m.id.starts_with("m-20260301T115930Z-"), "{}", m.id);
        let again = d.accept(&req(9, 0, None), MarkSource::Web, t(9));
        assert_eq!(again, Err(Refused::Input(MarkRefusal::TooSoon(m.id.clone()))), "the id of the first");
        assert_eq!(d.accept(&req(20, 0, Some(&"x".repeat(201))), MarkSource::Web, t(20)), Err(Refused::Input(MarkRefusal::NoteTooLong)));
        assert_eq!(got.lock().unwrap().len(), 1, "a refused request records nothing");
    }

    /// Hard case: two marks in the same second (the second one with `ago_s`) are two marks with
    /// two ids and two triggers of the same onset; the store keys them `mark-<second>` and `-2`.
    #[test]
    fn two_marks_in_the_same_second_are_two_marks_and_two_triggers() {
        let (d, got) = open_desk();
        let a = d.accept(&req(0, 0, None), MarkSource::Web, t(0)).unwrap();
        let b = d.accept(&req(15, 15, None), MarkSource::Cli, t(15)).unwrap();
        assert_eq!(a.at, b.at);
        assert_ne!(a.id, b.id);
        let mut due = Due::default();
        got.lock().unwrap().drain(..).for_each(|m| due.push(m));
        assert!(due.take_due(t(59)).is_empty(), "the window ends at the mark time + 60 s");
        let triggers: Vec<Trigger> = due.take_due(t(60)).iter().map(|m| trigger(m, None)).collect();
        assert_eq!(triggers.len(), 2);
        assert!(triggers.iter().all(|x| x.kind == EvidenceKind::Mark && x.onset == t(0) && x.paths.is_empty()));
        assert_eq!(triggers[0].window(), (t(-120), t(60)));
    }

    #[test]
    fn no_session_no_mark_and_a_request_of_an_hour_ago_is_late() {
        assert_eq!(Desk::new().accept(&req(0, 0, None), MarkSource::Web, t(0)), Err(Refused::NotRunning));
        let (d, _) = open_desk();
        let m = d.accept(&req(0, 0, None), MarkSource::Cli, t(3601)).unwrap();
        assert!(m.late);
        let newer = MarkRequest { v: MARK_REQUEST_VERSION + 1, ..req(100, 0, None) };
        assert_eq!(d.accept(&newer, MarkSource::Cli, t(3700)), Err(Refused::Input(MarkRefusal::NewerVersion)));
    }

    #[test]
    fn the_request_files_are_read_oldest_first_and_every_file_is_deleted() {
        let data = tempfile::tempdir().unwrap();
        assert_eq!(write_request(data.path(), &req(0, 0, None)).unwrap_err().kind(), io::ErrorKind::NotFound, "the CLI makes no dir");
        let dir = in_dir(data.path());
        make_in_dir(&dir).unwrap();
        write_request(data.path(), &req(20, 0, Some("b"))).unwrap();
        write_request(data.path(), &req(0, 0, Some("a"))).unwrap();
        std::fs::write(dir.join("broken.json"), "{not json").unwrap();
        std::fs::write(dir.join("big.json"), vec![b' '; MARK_REQUEST_MAX_BYTES as usize + 1]).unwrap();
        let got: Vec<Option<String>> = read_requests(&dir).into_iter().filter_map(|(_, r)| r).map(|r| r.note).collect();
        assert_eq!(got, [Some("a".to_string()), Some("b".to_string())]);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "read, refused and broken files are all deleted");
    }
    /// Review 0428 r1 f7: a mark gets an id only when the store of the session takes it. A closed
    /// store gives no mark and keeps no gap, so the next request is not "too soon".
    #[tokio::test]
    async fn a_closed_store_gives_no_mark_and_no_gap() {
        let data = tempfile::tempdir().unwrap();
        let (ctx, _stop) = crate::fs_network_facts::ctx_on(data.path(), &[], crate::config::Config::default()).await;
        let d = Desk::new();
        d.open(store_sink(ctx.store.clone(), Arc::default(), None));
        (*ctx.store).clone().close(serde_json::json!({})).await.unwrap();
        assert_eq!(d.accept(&req(0, 0, None), MarkSource::Web, t(0)), Err(Refused::NotRunning), "no 200 for a lost mark");
        d.open(Arc::new(|_| true));
        assert!(d.accept(&req(5, 0, None), MarkSource::Web, t(5)).is_ok(), "the refused request set no gap");
    }

    /// Review 0428 r1 f7: when the mark task is aborted (a slow stop, a restart), its desk closes.
    #[tokio::test]
    async fn an_aborted_mark_task_closes_its_desk() {
        static D: Desk = Desk::new();
        let (opened, wait) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(async move {
            let _open = D.open_guarded(Arc::new(|_| true));
            let _ = opened.send(());
            std::future::pending::<()>().await
        });
        wait.await.unwrap();
        assert!(D.accept(&req(0, 0, None), MarkSource::Web, t(0)).is_ok(), "open while the task runs");
        task.abort();
        let _ = task.await;
        assert_eq!(D.accept(&req(60, 0, None), MarkSource::Web, t(60)), Err(Refused::NotRunning));
    }
}
