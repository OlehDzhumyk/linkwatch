//! The live analysis of the running session in continuous mode (ADR 0013 D5): an incremental
//! reader ([`LiveSession`]) of the analysis window only, rebuilt when the window moves.
//!
//! The window moves on a new UTC day, or when a pass deletes a day inside it. Then the old
//! analyzer gives its last report and is dropped, and the analyzer of the new window is built as
//! one job of the heavy queue of the process (never on the tick task, never two analyzers at
//! once). While it builds, a request gets the last finished report, marked old with the finding
//! `f_report_rebuilding`; a request with no finished report waits for the build. A report is
//! never served half built. A failed build serves the last report, and the next request tries again.

use crate::analyze::Report;
use crate::{LiveSession, LoadOpts};
use chrono::{DateTime, NaiveDate, Utc};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

/// One job of the heavy queue.
pub type Job = Box<dyn FnOnce() + Send>;
/// Puts a job on the heavy queue; `false` when the queue is gone.
pub type Submit = Arc<dyn Fn(Job) -> bool + Send + Sync>;

type Built = anyhow::Result<LiveSession>;

/// The days that one analyzer reads: the first day of the window, and the oldest day file on or
/// after it (it changes when a pass deletes a day inside the window).
#[derive(Debug, Clone, Copy)]
struct Window {
    from_day: NaiveDate,
    first_kept: Option<NaiveDate>,
}

impl Window {
    fn of(dir: &Path, days: u32, today: NaiveDate) -> Self {
        let from_day = crate::window::first_day(today, days);
        let files = crate::store::list_stream_files(dir).unwrap_or_default();
        Self { from_day, first_kept: files.iter().map(|f| f.day).filter(|d| *d >= from_day).min() }
    }

    /// The same data is read: the first day read is the same. A session shorter than the window
    /// keeps its analyzer over a day change (review r1 f10).
    fn reads_as(&self, other: &Window) -> bool {
        self.first_kept == other.first_kept
    }
}

/// The running session read through its analysis window.
pub struct WindowedSession {
    dir: PathBuf,
    days: u32,
    submit: Submit,
    /// `None` while a new window is built.
    live: Option<LiveSession>,
    /// The window of `live`, or of the build that runs.
    window: Option<Window>,
    /// The end of the build that runs.
    building: Option<mpsc::Receiver<Built>>,
    /// The last finished report and when it was made.
    last: Option<(Report, DateTime<Utc>)>,
    /// The last build failed and no build runs now.
    failed: bool,
}

impl WindowedSession {
    /// The session in `dir` with a window of `days` days, built with `submit`.
    pub fn new(dir: &Path, days: u32, submit: Submit) -> Self {
        Self { dir: dir.to_path_buf(), days, submit, live: None, window: None, building: None, last: None, failed: false }
    }

    /// The report at the wall time `now` (the window ends on its UTC day).
    pub fn report_at(&mut self, now: DateTime<Utc>) -> anyhow::Result<Report> {
        let want = Window::of(&self.dir, self.days, now.date_naive());
        if let Some(early) = self.take_build()? {
            return Ok(early);
        }
        if self.live.is_some() && self.window.is_some_and(|w| w.reads_as(&want)) {
            return Ok(self.fresh(now));
        }
        // The window moved, or the last build failed: the last report of the old analyzer, then
        // the analyzer goes before the new one is built.
        if let Some(mut old) = self.live.take() {
            old.refresh();
            self.last = Some((old.report().report, now));
        }
        self.window = Some(want);
        self.failed = false;
        self.building = Some(self.build(want.from_day));
        match self.take_build()? {
            Some(old) => Ok(old),
            None => Ok(self.fresh(now)),
        }
    }

    /// The report of the analyzer that is built; it becomes the last report.
    fn fresh(&mut self, now: DateTime<Utc>) -> Report {
        let Some(live) = self.live.as_mut() else { return Report::default() };
        live.refresh();
        let rep = live.report().report;
        self.last = Some((rep.clone(), now));
        rep
    }

    /// Takes the end of the build that runs. `Some(report)`: the build is not done (or failed),
    /// serve this old report. `None`: no build runs now.
    fn take_build(&mut self) -> anyhow::Result<Option<Report>> {
        let Some(rx) = &self.building else { return Ok(None) };
        let got = if self.last.is_some() { rx.try_recv().ok() } else { rx.recv().ok() };
        match got {
            Some(Ok(live)) => {
                (self.live, self.building) = (Some(live), None);
                Ok(None)
            }
            Some(Err(e)) => {
                (self.building, self.failed) = (None, true);
                tracing::warn!(error = %e, "the report window could not be built; the next request tries again");
                self.old_report().map(Some).ok_or(e)
            }
            None if self.last.is_some() => Ok(self.old_report()),
            None => {
                self.building = None;
                anyhow::bail!("the build of the report window stopped")
            }
        }
    }

    /// The last finished report, with the finding that says it is old.
    fn old_report(&self) -> Option<Report> {
        let (rep, at) = self.last.as_ref()?;
        let mut rep = rep.clone();
        let at = at.format("%Y-%m-%d %H:%M").to_string();
        let m = if self.failed {
            crate::msg!(
                "f_report_build_failed",
                "This report was made at {at} UTC: the report of the new analysis window could not be made; the next request tries again.",
                at = at,
            )
        } else {
            crate::msg!(
                "f_report_rebuilding",
                "This report was made at {at} UTC: the analysis window moved, and a new report is being built.",
                at = at,
            )
        };
        rep.findings.insert(0, m.text.clone());
        rep.findings_msg.insert(0, m);
        Some(rep)
    }

    /// Builds the analyzer of the window from `from_day` as a job of the queue; when the queue is
    /// gone, here.
    fn build(&self, from_day: NaiveDate) -> mpsc::Receiver<Built> {
        let job = |tx: mpsc::Sender<Built>| {
            let dir = self.dir.clone();
            move || {
                let live = LiveSession::open_from(&dir, LoadOpts::default(), Some(from_day)).map(|mut l| {
                    l.refresh();
                    l
                });
                let _ = tx.send(live);
            }
        };
        let (tx, rx) = mpsc::channel();
        if (self.submit)(Box::new(job(tx))) {
            return rx;
        }
        tracing::warn!("the heavy queue is gone; the report window is built in the request");
        let (tx, rx) = mpsc::channel();
        job(tx)();
        rx
    }
}
