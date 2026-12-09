//! The rtnetlink listener on its own blocking thread (task 0421). It shares only the store queue
//! with the 1 s tick, and a send to that queue never blocks.

use super::*;
use crate::hot_add::IfaceList;
use lw_sense::rtnl_events::{self, Listener, Source};

pub(super) async fn rtnl_loop(ctx: Ctx) -> anyhow::Result<()> {
    tokio::task::spawn_blocking(move || {
        let stop = || stop_wanted(&ctx.shutdown);
        follow(&ctx.ifaces, stop, rtnl_events::open, |e| ctx.emit(EventKind::Rtnl(e)), || std::thread::sleep(IDLE))
    })
    .await
    .context("rtnl thread")?
}

/// Known limit (task 0463, review f3): a reopen takes a new snapshot as its baseline
/// (`Listener::new`), so a link, address or route change of a start path between the last receive
/// of the old socket and that snapshot is not emitted. The gap runs from the end of the old listen
/// to the new snapshot, and a hot add is rare. A fix needs a change in lw-sense (carry the old
/// baseline into the new listener); task 0463 does not touch that crate. No test: it would pin a
/// known defect.
///
/// The listener follows the paths of the run: a path added during the run (task 0457) ends the
/// listen, and the next one opens with the new list. The list only grows. `open` opens a listener
/// for the names, `idle` is the pause of one wait.
fn follow<S: Source>(
    list: &IfaceList,
    stop: impl Fn() -> bool,
    mut open: impl FnMut(&[String]) -> anyhow::Result<Listener<S>>,
    mut emit: impl FnMut(RtnlEvent),
    idle: impl Fn(),
) -> anyhow::Result<()> {
    // One flag for the run: a reopen after a hot add must not say `NotSeen` again (review f5).
    let mut not_seen = false;
    loop {
        let names: Vec<String> = list.get().iter().map(|(n, _)| n.clone()).collect();
        let end = || stop() || list.get().len() != names.len();
        let wait = || {
            idle();
            end()
        };
        listen(|| open(&names), &mut emit, wait, end, &mut not_seen)?;
        if stop() {
            return Ok(());
        }
    }
}

/// The stop request, or a run that was dropped without one. The runtime waits for this thread when
/// it shuts down, so the thread must end in both cases.
fn stop_wanted(shutdown: &watch::Receiver<bool>) -> bool {
    *shutdown.borrow() || shutdown.has_changed().is_err()
}

/// How long a listener that could not start waits between two looks at the stop request.
const IDLE: Duration = Duration::from_secs(1);
/// Looks at the stop request between two tries to open (`IDLE` each, so one try each 60 s). The
/// first snapshot can time out at a busy start; a fault that stays costs one try a minute.
const RETRY_WAITS: u32 = 60;

/// Stores the changes until the stop request. A listener that cannot start gives one `not_seen`
/// (`not_seen` says it was given already; an open that works clears it), then it is opened again
/// every `RETRY_WAITS` waits: the run goes on, and these changes are unknown until it opens. `wait`
/// ends the wait with `true` at the stop request.
fn listen<S: Source>(
    mut open: impl FnMut() -> anyhow::Result<Listener<S>>,
    mut emit: impl FnMut(RtnlEvent),
    mut wait: impl FnMut() -> bool,
    stopping: impl Fn() -> bool,
    not_seen: &mut bool,
) -> anyhow::Result<()> {
    let mut listener = loop {
        match open() {
            Ok(l) => {
                *not_seen = false;
                break l;
            }
            Err(e) if !*not_seen => {
                warn!("rtnetlink events not seen, retry every {RETRY_WAITS} s: {e:#}");
                emit(RtnlEvent::new(RtnlChange::NotSeen, None));
                *not_seen = true;
            }
            Err(e) => tracing::debug!("rtnetlink events still not seen: {e:#}"),
        }
        for _ in 0..RETRY_WAITS {
            if wait() {
                return Ok(());
            }
        }
    };
    while !stopping() {
        listener.next_events()?.into_iter().for_each(&mut emit);
    }
    listener.flush().into_iter().for_each(emit);
    Ok(())
}

#[cfg(test)]
#[path = "rtnl_task_tests.rs"]
mod tests;
