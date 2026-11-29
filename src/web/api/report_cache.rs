//! What the report tab keeps between requests: finished reports (`ReportCache`) and the
//! running session with its read positions (`RunningSession`).

use super::report_types::ReportResponse;
use super::{json_body, web_load_opts};
use crate::analyze::Report;
use crate::model::Verdict;
use crate::session::LiveSession;
use crate::verdict;
use axum::response::Response;
use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A report as the UI gets it, with what is needed to give it the headline of any later moment.
pub(crate) struct CachedReport {
    pub response: ReportResponse,
    /// The headline input of the report. A cached report may be up to [`REPORT_FRESH`] old, but
    /// its headline must never contradict the live status: the headline of a request is made
    /// from this basis and the live verdict of that request, the same way as for a fresh build.
    pub basis: verdict::Basis,
}

impl CachedReport {
    /// The report with the headline for the live verdict `live`.
    pub(crate) fn with_live(&self, live: Option<Verdict>) -> Cow<'_, ReportResponse> {
        let h = self.basis.headline(live);
        let r = &self.response;
        if h.verdict == r.verdict && h.code == r.verdict_code && h.args == r.verdict_args {
            return Cow::Borrowed(r);
        }
        let mut r = r.clone();
        r.set_headline(h);
        Cow::Owned(r)
    }

    /// The JSON response for the live verdict `live`.
    pub(crate) fn json(&self, live: Option<Verdict>) -> Response {
        json_body(&*self.with_live(live))
    }
}

const REPORT_CACHE_ENTRIES: usize = 8;

#[derive(Default)]
pub(crate) struct ReportCache {
    entries: VecDeque<(String, Arc<CachedReport>)>,
    /// Newest report per directory with its build time. The running session's files change every
    /// few seconds, so their stamp never repeats; this entry lets every viewer reuse one analysis
    /// for [`REPORT_FRESH`] instead of re-reading the whole session. It holds no verdict: each
    /// request puts its own live verdict on the report ([`CachedReport::with_live`]).
    fresh: HashMap<String, (std::time::Instant, Arc<CachedReport>)>,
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

/// The running session, read incrementally: each request reads only the lines that the monitor
/// wrote since the last one, instead of the whole session (docs/ROADMAP.md, "Live report cost").
/// Holds one session. It is dropped when another session is current, so a finished session
/// does not keep its analyzer in memory.
#[derive(Default)]
pub(crate) struct RunningSession(Option<(PathBuf, LiveSession)>);

impl RunningSession {
    /// Forgets the session unless its folder is `running`.
    pub(super) fn keep_only(&mut self, running: Option<&Path>) {
        if self.0.as_ref().is_some_and(|(d, _)| Some(d.as_path()) != running) {
            self.0 = None;
        }
    }

    #[cfg(test)]
    pub(super) fn is_held(&self) -> bool {
        self.0.is_some()
    }

    /// Reads the new lines of the session in `dir` and returns its report.
    pub(super) fn report(&mut self, dir: &Path) -> anyhow::Result<Report> {
        let live = match &mut self.0 {
            Some((d, live)) if d == dir => live,
            slot => &mut slot.insert((dir.to_path_buf(), LiveSession::open(dir, web_load_opts())?)).1,
        };
        live.refresh();
        Ok(live.report().report)
    }
}
