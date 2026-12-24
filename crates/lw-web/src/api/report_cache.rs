//! What the report tab keeps between requests: finished reports (`ReportCache`) and the
//! running session with its read positions (`RunningSession`).

use super::attachment_response;
use super::report_types::ReportResponse;
use crate::analyze::Report;
use crate::session::windowed::WindowedSession;
use crate::session::{LiveSession, LoadOpts};
use crate::verdict::{self, LiveVerdict};
use axum::response::Response;
use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What the running monitor says now: its verdict. Default: no live verdict (a session that is
/// over). The start of the live outage comes from the report itself (`verdict::Basis`), not from
/// `LiveSnapshot::verdict_since`, which resets on every change of the verdict kind (task 0336).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Monitor {
    pub verdict: Option<LiveVerdict>,
}

impl Monitor {
    /// The headline of `basis` for this moment of the monitor.
    pub(crate) fn headline(self, basis: &verdict::Basis) -> verdict::Headline {
        basis.headline(self.verdict)
    }
}

/// A report as the UI gets it, with what is needed to give it the headline of any later moment.
pub(crate) struct CachedReport {
    pub response: ReportResponse,
    /// The headline input of the report. A cached report may be up to [`REPORT_FRESH`] old, but
    /// its headline must never contradict the live status: the headline of a request is made
    /// from this basis and the live verdict of that request, the same way as for a fresh build.
    pub basis: verdict::Basis,
}

impl CachedReport {
    /// The report with the headline for the monitor at the moment `live`.
    pub(crate) fn with_live(&self, live: Monitor) -> Cow<'_, ReportResponse> {
        let h = live.headline(&self.basis);
        let r = &self.response;
        if h.verdict == r.verdict && h.code == r.verdict_code && h.args == r.verdict_args {
            return Cow::Borrowed(r);
        }
        let mut r = r.clone();
        r.set_headline(h);
        Cow::Owned(r)
    }

    /// The JSON response for the monitor at the moment `live`, as `reader` may see it (task 0491).
    pub(crate) fn json(&self, live: Monitor, reader: &super::Reader) -> Response {
        super::guest_view::report_body(&self.with_live(live), reader)
    }
}

const REPORT_CACHE_ENTRIES: usize = 8;

/// Rendered exports kept. An export is the whole report as Markdown or JSON, so it is larger than
/// a [`ReportResponse`]; two cover one session in both formats, which is what a viewer asks for.
const EXPORT_CACHE_ENTRIES: usize = 2;

/// A report export, ready to send.
pub(crate) struct Export {
    pub content_type: &'static str,
    pub filename: String,
    pub body: Vec<u8>,
}

impl Export {
    pub(crate) fn response(&self) -> Response {
        attachment_response(self.content_type, &self.filename, self.body.clone())
    }
}

#[derive(Default)]
pub(crate) struct ReportCache {
    entries: VecDeque<(String, Arc<CachedReport>)>,
    /// Newest report per directory with its build time. The running session's files change every
    /// few seconds, so their stamp never repeats; this entry lets every viewer reuse one analysis
    /// for [`REPORT_FRESH`] instead of re-reading the whole session. It holds no verdict: each
    /// request puts its own live verdict on the report ([`CachedReport::with_live`]).
    fresh: HashMap<String, (std::time::Instant, Arc<CachedReport>)>,
    /// Newest exports with their build time; reused for [`REPORT_FRESH`], like `fresh`.
    exports: VecDeque<(String, std::time::Instant, Arc<Export>)>,
}

/// How long a report of a growing session is reused (1 min).
///
/// The running session is read incrementally ([`RunningSession`]): a request reads only the new
/// lines and runs the finishing stages, about 0.3 s for a 7-day, 2-interface, 1 s session on a
/// fast core (docs/ROADMAP.md, "Live report cost"; it was a full read of about 6 s, and 5 min
/// of reuse, when every request had to re-read the whole session). One minute keeps the cost to a
/// few percent of one core on a Raspberry Pi and keeps the report close to the live status.
/// Only one analysis runs at a time (`report_build` lock) and it runs in `spawn_blocking`.
/// `ReportResponse` has no age field, so the UI sees a report that is at most this old.
pub(crate) const REPORT_FRESH: std::time::Duration = std::time::Duration::from_secs(60);

impl ReportCache {
    pub(crate) fn get_fresh(&self, key: &str) -> Option<Arc<CachedReport>> {
        self.fresh.get(key).filter(|(t, _)| t.elapsed() < REPORT_FRESH).map(|(_, r)| r.clone())
    }

    pub(crate) fn put_fresh(&mut self, key: String, v: Arc<CachedReport>) {
        self.fresh.retain(|_, (t, _)| t.elapsed() < REPORT_FRESH);
        self.fresh.insert(key, (std::time::Instant::now(), v));
    }

    pub(crate) fn get_export(&self, key: &str) -> Option<Arc<Export>> {
        self.exports.iter().find(|(k, t, _)| k == key && t.elapsed() < REPORT_FRESH).map(|(_, _, e)| e.clone())
    }

    pub(crate) fn put_export(&mut self, key: String, v: Arc<Export>) {
        self.exports.retain(|(k, t, _)| *k != key && t.elapsed() < REPORT_FRESH);
        self.exports.push_back((key, std::time::Instant::now(), v));
        while self.exports.len() > EXPORT_CACHE_ENTRIES {
            self.exports.pop_front();
        }
    }

    /// Test helper: make a fresh entry look `age` old.
    #[cfg(test)]
    pub(crate) fn age_fresh(&mut self, key: &str, age: std::time::Duration) {
        if let Some((t, _)) = self.fresh.get_mut(key) {
            *t = std::time::Instant::now().checked_sub(age).unwrap_or(*t);
        }
    }

    pub(super) fn get(&mut self, key: &str) -> Option<Arc<CachedReport>> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        let e = self.entries.remove(i)?;
        let v = e.1.clone();
        self.entries.push_back(e);
        Some(v)
    }

    pub(super) fn put(&mut self, key: String, v: Arc<CachedReport>) {
        self.entries.retain(|(k, _)| *k != key);
        self.entries.push_back((key, v));
        while self.entries.len() > REPORT_CACHE_ENTRIES {
            self.entries.pop_front();
        }
    }
}

/// Size, modification time and name of every stream file: it changes when the session does.
pub(super) fn all_stream_files_stamp(dir: &Path) -> String {
    let mut parts: Vec<String> = crate::store::list_stream_files(dir)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| {
            let m = std::fs::metadata(&f.path).ok()?;
            let mtime = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
            Some(format!("{}:{}:{}", f.path.file_name()?.to_string_lossy(), m.len(), mtime))
        })
        .collect();
    parts.sort();
    parts.join(",")
}

/// How long the running session stays in memory without a request for its report (10 min).
///
/// The analyzer of a long session is tens of megabytes. A viewer that has the page open asks for
/// the report about once a minute ([`REPORT_FRESH`]), so ten minutes without a request mean that
/// nobody looks. The analyzer is then dropped; the next request reads the session again from the
/// start, which takes a few seconds (docs/ROADMAP.md, "Live report cost").
pub(crate) const RUNNING_IDLE_MAX: std::time::Duration = std::time::Duration::from_secs(600);

/// How often [`sweep_idle`] looks at the running session (1 min): small against
/// [`RUNNING_IDLE_MAX`], so an idle session is dropped at most a minute late.
const RUNNING_SWEEP: std::time::Duration = std::time::Duration::from_secs(60);

/// The running session, read incrementally: each request reads only the lines that the monitor
/// wrote since the last one, instead of the whole session (docs/ROADMAP.md, "Live report cost").
/// Holds one session. It is dropped when another session is current, so a finished session
/// does not keep its analyzer in memory, and when nobody asks for it ([`RUNNING_IDLE_MAX`]).
///
/// Continuous mode (retention on, ADR 0013 D5): only the analysis window is read, through
/// [`WindowedSession`], which builds each new window as a job of the heavy queue of the process.
pub(crate) struct RunningSession {
    held: Option<Held>,
    /// The heavy queue and the window of the process; `None` (tests, no run) is retention off.
    analysis: Option<lw_run::heavy_queue::Analysis>,
}

impl Default for RunningSession {
    fn default() -> Self {
        Self::with_analysis(lw_run::heavy_queue::installed())
    }
}

struct Held {
    dir: PathBuf,
    /// The whole session, read here (retention off).
    live: Option<LiveSession>,
    /// The analysis window (retention on).
    windowed: Option<WindowedSession>,
    /// The last request for the report.
    used: std::time::Instant,
}

impl RunningSession {
    pub(crate) fn with_analysis(analysis: Option<lw_run::heavy_queue::Analysis>) -> Self {
        Self { held: None, analysis }
    }

    /// Forgets the session unless its folder is `running`.
    pub(super) fn keep_only(&mut self, running: Option<&Path>) {
        if self.held.as_ref().is_some_and(|h| Some(h.dir.as_path()) != running) {
            self.held = None;
        }
    }

    /// Forgets the session when it was not asked for during `max_idle` before `now`.
    /// Returns whether it did.
    pub(super) fn drop_if_idle(&mut self, now: std::time::Instant, max_idle: std::time::Duration) -> bool {
        let idle = self.held.as_ref().is_some_and(|h| now.saturating_duration_since(h.used) >= max_idle);
        if idle {
            self.held = None;
        }
        idle
    }

    #[cfg(test)]
    pub(super) fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// Reads the new lines of the session in `dir` and returns its report.
    pub(super) fn report(&mut self, dir: &Path) -> anyhow::Result<Report> {
        self.report_at(dir, chrono::Utc::now())
    }

    /// [`RunningSession::report`] at the wall time `now` (the window moves with its UTC day).
    pub(super) fn report_at(&mut self, dir: &Path, now: chrono::DateTime<chrono::Utc>) -> anyhow::Result<Report> {
        if self.held.as_ref().is_some_and(|h| h.dir != dir) {
            self.held = None;
        }
        let used = std::time::Instant::now();
        let held = self.held.get_or_insert_with(|| Held { dir: dir.to_path_buf(), live: None, windowed: None, used });
        held.used = used;
        let days = self.analysis.as_ref().and_then(|a| crate::session::window::window_days(&a.retention, a.mem_total));
        if let (Some(a), Some(days)) = (&self.analysis, days) {
            let w = held.windowed.get_or_insert_with(|| WindowedSession::new(dir, days, a.queue.submitter()));
            return w.report_at(now);
        }
        // Retention off: no window, the whole session, read here (as before task 0326).
        let live = match &mut held.live {
            Some(l) => l,
            slot => slot.insert(LiveSession::open(dir, LoadOpts::default())?),
        };
        live.refresh();
        Ok(live.report().report)
    }
}

/// One look at the running session: drops it when it is idle. A session that a request is
/// reading right now holds the lock; it is in use, so it is left alone. Returns whether it dropped.
pub(super) fn sweep(slot: &std::sync::Mutex<RunningSession>, now: std::time::Instant) -> bool {
    match slot.try_lock() {
        Ok(mut r) => r.drop_if_idle(now, RUNNING_IDLE_MAX),
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner().drop_if_idle(now, RUNNING_IDLE_MAX),
        Err(std::sync::TryLockError::WouldBlock) => false,
    }
}

/// Task of the server: every [`RUNNING_SWEEP`] it drops the running session when it is idle.
/// It ends when the server stops or when the state is gone.
pub(crate) async fn sweep_idle(running: std::sync::Weak<std::sync::Mutex<RunningSession>>, mut stop: tokio::sync::watch::Receiver<bool>) {
    loop {
        tokio::select! {
            _ = tokio::time::sleep(RUNNING_SWEEP) => {}
            _ = stop.wait_for(|v| *v) => return,
        }
        let Some(slot) = running.upgrade() else { return };
        if sweep(&slot, std::time::Instant::now()) {
            tracing::debug!("web: the running session was not asked for; its analyzer is dropped");
        }
    }
}
