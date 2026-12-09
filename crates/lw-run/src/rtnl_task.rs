//! The rtnetlink listener on its own blocking thread (task 0421). It shares only the store queue
//! with the 1 s tick, and a send to that queue never blocks.

use super::*;
use lw_sense::rtnl_events::{self, Listener, Source};

pub(super) async fn rtnl_loop(ctx: Ctx) -> anyhow::Result<()> {
    let names: Vec<String> = ctx.ifaces.iter().map(|(n, _)| n.clone()).collect();
    tokio::task::spawn_blocking(move || {
        let stop = || stop_wanted(&ctx.shutdown);
        let wait = || {
            std::thread::sleep(IDLE);
            stop()
        };
        listen(|| rtnl_events::open(&names), |e| ctx.emit(EventKind::Rtnl(e)), wait, stop)
    })
    .await
    .context("rtnl thread")?
}

/// The stop request, or a run that was dropped without one. The runtime waits for this thread when
/// it shuts down, so the thread must end in both cases.
fn stop_wanted(shutdown: &watch::Receiver<bool>) -> bool {
    *shutdown.borrow() || shutdown.has_changed().is_err()
}

/// How long a listener that could not start waits between two looks at the stop request.
const IDLE: Duration = Duration::from_secs(1);

/// Stores the changes until the stop request. A listener that cannot start gives one `not_seen`
/// and then only waits: the run goes on, and these changes are unknown.
fn listen<S: Source>(
    mut open: impl FnMut() -> anyhow::Result<Listener<S>>,
    mut emit: impl FnMut(RtnlEvent),
    mut wait: impl FnMut() -> bool,
    stopping: impl Fn() -> bool,
) -> anyhow::Result<()> {
    let mut listener = match open() {
        Ok(l) => l,
        Err(e) => {
            warn!("rtnetlink events not seen: {e:#}");
            emit(RtnlEvent::new(RtnlChange::NotSeen, None));
            while !wait() {}
            return Ok(());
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
