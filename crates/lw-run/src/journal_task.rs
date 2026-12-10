//! The journal reader on its own blocking thread (task 0423). It shares only the store queue with
//! the 1 s tick, and a send to that queue never blocks. A poll takes at most about 1.25 s (1 s and
//! one library step of at most 0.25 s), and a pause looks every 0.25 s, so the thread sees the stop
//! request within about 1.25 s. The journal filter names the paths of the run: a hot-added path
//! opens the reader again with the new list (task 0474), once the reader reached the tail (0476).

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
/// Each open reads the run list `ifaces` now; a path added later (hot add) opens the reader again
/// with the new list after the first poll that reached the tail, in this thread, with no `gap` and
/// no pause. A new reader starts at the tail: an open while the reader is behind would skip the
/// backlog (0474 r2 f1).
fn follow<S: Source>(
    ifaces: impl Fn() -> Arc<hot_add::IfaceRoles>,
    mut open: impl FnMut(&[(String, IfaceRole)]) -> Result<S, OpenError>,
    mut emit: impl FnMut(EventKind),
    mut pause: impl FnMut(Duration),
    stopping: impl Fn() -> bool,
) {
    let mut said_not_seen = false;
    while !stopping() {
        let list = ifaces();
        match open(&list) {
            Ok(reader) => {
                said_not_seen = false;
                // The list only grows, and a change is a new `Arc`.
                let changed = || !Arc::ptr_eq(&ifaces(), &list);
                if read(reader, changed, &mut emit, &mut pause, &stopping) {
                    info!("a path was added: the journal reader opens again with it");
                    continue;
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

/// Polls `reader` until the stop request or a failed poll (one `gap`). Returns true when the run
/// list `changed`: looked at after each poll that is not behind (and its pause), so two paths added
/// in one poll, or while the reader is behind, are one new open. The reader is closed on return,
/// before a new one opens.
fn read<S: Source>(
    mut reader: S,
    changed: impl Fn() -> bool,
    emit: &mut impl FnMut(EventKind),
    pause: &mut impl FnMut(Duration),
    stopping: &impl Fn() -> bool,
) -> bool {
    while !stopping() {
        match reader.poll() {
            Ok(Polled { events, full, behind, .. }) => {
                events.into_iter().for_each(&mut *emit);
                if full {
                    pause(limits::BUSY);
                }
                if !behind && changed() {
                    return true;
                }
            }
            Err(e) => {
                warn!("journal reader stopped, it starts again at the tail: {e:#}");
                emit(EventKind::LogFact(LogFact::new(LogTemplate::Gap)));
                return false;
            }
        }
    }
    false
}

#[cfg(test)]
#[path = "journal_task_tests.rs"]
mod tests;
