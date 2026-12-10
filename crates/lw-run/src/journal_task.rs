//! The journal reader on its own blocking thread (task 0423). It shares only the store queue with
//! the 1 s tick, and a send to that queue never blocks. A poll takes at most about 1.25 s (1 s and
//! one library step of at most 0.25 s), and a pause looks every 0.25 s, so the thread sees the stop
//! request within about 1.25 s.

use super::*;
use lw_sense::journal::{self, OpenError, Polled, Reader};

mod limits {
    use std::time::Duration;

    /// The pause before a new try, after a journal that did not open or a failed poll.
    pub(super) const RETRY: Duration = Duration::from_secs(60);
    /// The pause after a poll that reached its entry bound: bounds the CPU of a burst.
    pub(super) const BUSY: Duration = Duration::from_secs(1);
    /// How often a pause looks for the stop request.
    pub(super) const IDLE: Duration = Duration::from_millis(250);
}

/// One poll of the journal: [`Reader`], or a script in a test.
trait Source {
    fn poll(&mut self) -> anyhow::Result<Polled>;
}

impl Source for Reader {
    fn poll(&mut self) -> anyhow::Result<Polled> {
        Reader::poll(self)
    }
}

pub(super) async fn journal_loop(ctx: Ctx) -> anyhow::Result<()> {
    tokio::task::spawn_blocking(move || {
        let stop = || stop_wanted(&ctx.shutdown);
        let pause = |d: Duration| {
            let mut left = d;
            while !left.is_zero() && !stop() {
                std::thread::sleep(limits::IDLE.min(left));
                left = left.saturating_sub(limits::IDLE);
            }
        };
        let open = |ifaces: &[(String, IfaceRole)]| Reader::open(&journal::default_dirs(), std::path::Path::new("/"), ifaces);
        follow(|| ctx.ifaces.get(), open, |e| ctx.emit(e), pause, stop)
    })
    .await
    .context("journal thread")
}

/// The stop request, or a run that was dropped without one. The runtime waits for this thread when
/// it shuts down, so the thread must end in both cases.
fn stop_wanted(shutdown: &watch::Receiver<bool>) -> bool {
    *shutdown.borrow() || shutdown.has_changed().is_err()
}

/// Stores the facts until the stop request. A journal that cannot open gives one `not_seen` (and
/// one log line); a failed poll gives a `gap`. Both get a new try after `RETRY`. The run goes on.
fn follow<S: Source>(
    ifaces: impl Fn() -> Arc<hot_add::IfaceRoles>,
    mut open: impl FnMut(&[(String, IfaceRole)]) -> Result<S, OpenError>,
    mut emit: impl FnMut(EventKind),
    mut pause: impl FnMut(Duration),
    stopping: impl Fn() -> bool,
) {
    let mut said_not_seen = false;
    let list = ifaces();
    while !stopping() {
        match open(&list) {
            Ok(mut reader) => {
                said_not_seen = false;
                while !stopping() {
                    match reader.poll() {
                        Ok(Polled { events, full, .. }) => {
                            events.into_iter().for_each(&mut emit);
                            if full {
                                pause(limits::BUSY);
                            }
                        }
                        Err(e) => {
                            warn!("journal reader stopped, it starts again at the tail: {e:#}");
                            emit(EventKind::LogFact(LogFact::new(LogTemplate::Gap)));
                            break;
                        }
                    }
                }
            }
            Err(OpenError { why, error }) if !said_not_seen => {
                info!("journal not read ({why:?}), retry every {} s: {error:#}", limits::RETRY.as_secs());
                emit(EventKind::LogFact(LogFact::not_seen(why)));
                said_not_seen = true;
            }
            Err(OpenError { error, .. }) => tracing::debug!("journal still not read: {error:#}"),
        }
        if !stopping() {
            pause(limits::RETRY);
        }
    }
}

#[cfg(test)]
#[path = "journal_task_tests.rs"]
mod tests;
