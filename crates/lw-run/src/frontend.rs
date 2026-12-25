//! The seam between the monitor and a surface. `run` starts no web server and imports no surface:
//! the binary gives [`super::run`] a [`StartFrontend`], and `run` hands it what a surface may use
//! for the whole process (across session switches).

use crate::control::ControlHandle;
use crate::live::Live;
use crate::site::Site;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// The longest wait of the "ready" notice for the start of the surface (task 0830). A web server
/// listens within milliseconds, so 5 s is only for a very busy host. It is far below the start limit of
/// systemd (`TimeoutStartSec`, 90 s): a surface that hangs never makes the start of the service fail.
const START_LIMIT: Duration = Duration::from_secs(5);

/// What a surface gets from the monitor.
pub struct Frontend {
    /// The live state. The surface keeps its clone across session switches.
    pub live: Live,
    pub data_dir: PathBuf,
    /// The site model, when the configuration names one that loads.
    pub site: Option<Arc<Site>>,
    /// Sends "start a new session" to the monitor.
    pub control: ControlHandle,
    /// Turns true when the process stops: the surface must end its task then.
    pub stop: watch::Receiver<bool>,
    /// The surface drops it when it listens or gave up.
    pub starting: Starting,
}

/// The surface is still starting while this value lives. A surface that ends or panics drops it too,
/// so no way out of the start can be forgotten.
pub struct Starting {
    _alive: watch::Sender<()>,
}

/// The monitor's side of [`Starting`]. The default is a run without a surface: nothing to wait for.
#[derive(Clone, Default)]
pub(crate) struct SurfaceStart(Option<(watch::Receiver<()>, Instant)>);

impl SurfaceStart {
    /// The start of a surface begins now.
    pub(crate) fn begin() -> (Starting, Self) {
        let (alive, seen) = watch::channel(());
        (Starting { _alive: alive }, Self(Some((seen, Instant::now() + START_LIMIT))))
    }

    /// Ends when the surface listens or gave up, and at the latest [`START_LIMIT`] after the begin.
    pub(crate) async fn over(&self) {
        let Some((seen, until)) = &self.0 else { return };
        let mut seen = seen.clone();
        let dropped = async { while seen.changed().await.is_ok() {} };
        if tokio::time::timeout_at(*until, dropped).await.is_err() {
            tracing::warn!("the web server did not start within {} s; the service is ready without it", START_LIMIT.as_secs());
        }
    }
}

/// Starts the surface as a task. `run` waits a short time for the task after it set `stop`.
pub type StartFrontend = Box<dyn FnOnce(Frontend) -> JoinHandle<()> + Send>;
