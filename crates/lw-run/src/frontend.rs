//! The seam between the monitor and a surface. `run` starts no web server and imports no surface:
//! the binary gives [`super::run`] a [`StartFrontend`], and `run` hands it what a surface may use
//! for the whole process (across session switches).

use crate::control::ControlHandle;
use crate::live::Live;
use crate::site::Site;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::watch;
use tokio::task::JoinHandle;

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
}

/// Starts the surface as a task. `run` waits a short time for the task after it set `stop`.
pub type StartFrontend = Box<dyn FnOnce(Frontend) -> JoinHandle<()> + Send>;
