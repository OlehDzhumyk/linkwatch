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

/// The listener that `open` gives, after as many tries as it needs. None: a stop came, or an error that
/// more tries do not repair. `starting` ends with the first try, so "ready" never waits for a later one.
/// Each cause that is tried again has one line in the journal, not one for each try.
pub(super) async fn listen<F, Fut>(open: F, starting: Starting, mut stop: watch::Receiver<bool>) -> Option<TcpListener>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = io::Result<TcpListener>>,
{
    // Biased: no try after a stop.
    tokio::select! {
        biased;
        _ = stop.wait_for(|s| *s) => None,
        listener = tries(open, starting) => listener,
    }
}

async fn tries<F, Fut>(mut open: F, starting: Starting) -> Option<TcpListener>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = io::Result<TcpListener>>,
{
    let mut starting = Some(starting);
    let mut pause = FIRST_PAUSE;
    let mut logged = Vec::new(); // at most one entry for each kind of `passes`
    loop {
        let tried = open().await;
        if let Err(e) = &tried {
            if !passes(e.kind()) {
                tracing::error!("web UI not available: {e}; the service does not try again: correct the cause, then restart the service");
            } else if !logged.contains(&e.kind()) {
                logged.push(e.kind());
                tracing::error!("web UI not available: {e}; the service tries again, at most {} s apart", LONGEST_PAUSE.as_secs());
            }
        }
        // The kernel takes connections from here on, or the first try failed (task 0830).
        drop(starting.take());
        match tried {
            Ok(listener) => return Some(listener),
            Err(e) if !passes(e.kind()) => return None,
            Err(_) => tokio::time::sleep(pause).await,
        }
        pause = (pause * 2).min(LONGEST_PAUSE);
    }
}

/// The cause can end while the service runs: another program closes the port, or the network gives this
/// host the address. An address with a typing error looks the same as one that is not there yet.
fn passes(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::AddrInUse | ErrorKind::AddrNotAvailable)
}

#[cfg(test)]
mod tests;
