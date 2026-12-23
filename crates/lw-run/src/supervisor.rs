//! How the long-running tasks run and stop: the restart after an error or a panic, the sleep that
//! ends at the stop request, and the signals that ask for the stop.

use crate::model::EventKind;
use crate::{Ctx, log, store};
use futures::FutureExt;
use std::panic::AssertUnwindSafe;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tracing::error;

/// The stop request, or a run dropped without one (closed channel, task 0437 item 2): loops end.
pub(super) fn stop_wanted(shutdown: &watch::Receiver<bool>) -> bool {
    *shutdown.borrow() || shutdown.has_changed().is_err()
}

/// Sleep that ends early on shutdown. Returns true if shutdown was requested.
pub(super) async fn sleep_or_stop(rx: &mut watch::Receiver<bool>, d: Duration) -> bool {
    if *rx.borrow() {
        return true;
    }
    tokio::select! {
        _ = tokio::time::sleep(d) => *rx.borrow(),
        r = rx.changed() => r.is_err() || *rx.borrow(),
    }
}

/// The time stamp of the session, for a journal line (never the point or the label).
fn session_name_opt(ctx: &Ctx) -> Option<String> {
    ctx.live.read(|s| s.session.as_ref().map(|m| store::session_id::stamp_of(&m.session)))
}

fn session_name(ctx: &Ctx) -> String {
    session_name_opt(ctx).unwrap_or_else(|| "none".into())
}

/// Run `make()` forever until shutdown, restarting after errors or panics with backoff.
pub(super) async fn supervise<F, Fut>(name: &'static str, ctx: Ctx, make: F)
where
    F: Fn(Ctx) -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<()>>,
{
    let mut backoff = Duration::from_secs(1);
    loop {
        log::panic::set_session(session_name_opt(&ctx));
        let started = std::time::Instant::now();
        let res = AssertUnwindSafe(make(ctx.clone())).catch_unwind().await;
        if ctx.stopping() {
            return;
        }
        let err = match res {
            Ok(Ok(())) => "task ended".to_string(),
            Ok(Err(e)) => format!("{e:#}"),
            Err(p) => format!("panic: {}", log::panic::scrub(&log::panic::payload_text(&*p))),
        };
        error!(task = name, session = %session_name(&ctx), err = %crate::log::panic::scrub(&err), "task stopped, restarting");
        ctx.emit(EventKind::TaskRestart { task: name.into(), error: err });
        if started.elapsed() > Duration::from_secs(60) {
            backoff = Duration::from_secs(1);
        }
        let mut rx = ctx.shutdown.clone();
        if sleep_or_stop(&mut rx, backoff).await {
            return;
        }
        backoff = (backoff * 2).min(Duration::from_secs(60));
    }
}

/// Sends a stop reason for every SIGTERM/SIGINT/SIGHUP. The handlers are installed once, so
/// no signal is lost between sessions.
#[cfg(unix)]
pub(super) async fn signal_task(tx: mpsc::Sender<&'static str>) {
    use tokio::signal::unix::{SignalKind, signal};
    let (Ok(mut term), Ok(mut int), Ok(mut hup)) =
        (signal(SignalKind::terminate()), signal(SignalKind::interrupt()), signal(SignalKind::hangup()))
    else {
        // Cannot install handlers: fall back to ctrl-c only.
        let _ = tokio::signal::ctrl_c().await;
        let _ = tx.send("interrupt").await;
        return;
    };
    loop {
        let r = tokio::select! {
            _ = term.recv() => "sigterm",
            _ = int.recv() => "sigint",
            _ = hup.recv() => "sighup",
        };
        if tx.send(r).await.is_err() {
            return;
        }
    }
}

/// Another system: stop on ctrl-c only.
#[cfg(not(unix))]
pub(super) async fn signal_task(tx: mpsc::Sender<&'static str>) {
    let _ = tokio::signal::ctrl_c().await;
    let _ = tx.send("interrupt").await;
}
