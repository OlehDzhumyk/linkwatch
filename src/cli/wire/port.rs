//! The port of the web UI (task 0846). A port that is busy at the start, or an address that is not on
//! this host yet, is tried again until the server has it: a restart would make a gap in the measurement.

use lw_run::Starting;
use std::future::Future;
use std::io::{self, ErrorKind};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::watch;

/// The pause after the first failed try; each next one is twice as long. An address comes, and an old
/// process ends, within some seconds after a start.
const FIRST_PAUSE: Duration = Duration::from_secs(2);
/// The longest pause. A person who made the port free waits at most this long for the UI, and one bind
/// in a minute costs the measurement nothing.
pub(crate) const LONGEST_PAUSE: Duration = Duration::from_secs(60);

/// The port that the server got.
pub(super) struct Taken {
    pub(super) listener: TcpListener,
    /// The first try failed: what the start check says about the port is old.
    pub(super) late: bool,
}

/// The listener that `open` gives, after as many tries as it needs. None: a stop came, or an error that
/// more tries do not repair. `starting` ends with the first try, so "ready" never waits for a later one.
/// Each cause that is tried again has one line in the journal, not one for each try.
pub(super) async fn listen<F, Fut>(open: F, starting: Starting, mut stop: watch::Receiver<bool>) -> Option<Taken>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = io::Result<TcpListener>>,
{
    // Biased: no try after a stop.
    tokio::select! {
        biased;
        _ = stop.wait_for(|s| *s) => None,
        taken = tries(open, starting) => taken,
    }
}

async fn tries<F, Fut>(mut open: F, starting: Starting) -> Option<Taken>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = io::Result<TcpListener>>,
{
    let mut starting = Some(starting);
    let mut pause = FIRST_PAUSE;
    let mut logged = Vec::new(); // at most one entry for each `Passes`
    loop {
        let tried = open().await;
        let late = starting.is_none();
        if let Err(e) = &tried {
            log_failed(e, &mut logged);
        }
        // The kernel takes connections from here on, or the first try failed (task 0830).
        drop(starting.take());
        match tried {
            Ok(listener) => return Some(Taken { listener, late }),
            Err(e) if Passes::of(e.kind()).is_none() => return None,
            Err(_) => tokio::time::sleep(pause).await,
        }
        pause = (pause * 2).min(LONGEST_PAUSE);
    }
}

/// A cause that can end while the service runs, so the port is tried again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Passes {
    /// Another program holds the port.
    Busy,
    /// The network did not give this host the address yet. A wrong address looks the same.
    NotHere,
}

impl Passes {
    fn of(kind: ErrorKind) -> Option<Self> {
        match kind {
            ErrorKind::AddrInUse => Some(Self::Busy),
            ErrorKind::AddrNotAvailable => Some(Self::NotHere),
            _ => None,
        }
    }
}

/// The journal line of a failed try; none when `logged` has its cause.
fn log_failed(e: &io::Error, logged: &mut Vec<Passes>) {
    let longest = LONGEST_PAUSE.as_secs();
    let cause = Passes::of(e.kind());
    if let Some(cause) = cause {
        if logged.contains(&cause) {
            return;
        }
        logged.push(cause);
    }
    match cause {
        Some(Passes::Busy) => tracing::error!("web UI not available: {e}; the service tries again, at most {longest} s apart"),
        Some(Passes::NotHere) => tracing::error!(
            "web UI not available: {e}; the address of [web] listen is not on this computer yet, or it is wrong. The service tries \
             again, at most {longest} s apart; correct a wrong address in the config, then restart the service"
        ),
        None => tracing::error!(
            "web UI not available: {e}; the service does not try again: correct the cause or [web] listen in the config, then restart \
             the service"
        ),
    }
}

#[cfg(test)]
mod tests;
