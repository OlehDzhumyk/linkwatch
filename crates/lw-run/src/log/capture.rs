//! The one log capture of the tests (task 0552). `lw-sense` and `lw-web` take this file with
//! `#[path]`: a test crate shared by them would be a new crate for 60 lines. It uses `tracing` only.

use std::fmt::{Debug, Write as _};
use std::sync::{Arc, Mutex, OnceLock};
use tracing::field::{Field, Visit};
use tracing::{Level, span};

/// The lines of one capture: the level and the text with all fields (`name=value `).
#[derive(Clone, Default)]
pub(crate) struct Lines(Arc<Mutex<Vec<(Level, String)>>>);

struct Text(String);
impl Visit for Text {
    fn record_debug(&mut self, f: &Field, v: &dyn Debug) {
        let _ = write!(self.0, "{}={v:?} ", f.name());
    }
}

impl tracing::Subscriber for Lines {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn event(&self, e: &tracing::Event<'_>) {
        let mut t = Text(String::new());
        e.record(&mut t);
        self.0.lock().unwrap_or_else(|x| x.into_inner()).push((*e.metadata().level(), t.0));
    }
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

impl Lines {
    /// Every line so far.
    pub(crate) fn lines(&self) -> Vec<(Level, String)> {
        self.0.lock().unwrap_or_else(|x| x.into_inner()).clone()
    }

    /// The text of the lines at INFO, WARN and ERROR: what `journalctl` shows by default.
    pub(crate) fn visible(&self) -> Vec<String> {
        self.lines().into_iter().filter(|(l, _)| *l <= Level::INFO).map(|(_, t)| t).collect()
    }
}

/// Captures what the current thread logs while the guard lives.
///
/// Task 0466: tracing stores, for each log line, whether a subscriber wants it, at the first call
/// of the line. With one subscriber in the process (tracing-core 0.1.36 `JustOne`), it asks only
/// the subscriber of the thread of that first call. A capture that is the only subscriber then
/// loses each line that a thread without a capture called first. The witnesses live for the whole
/// process: with them, a capture is never the only subscriber, so tracing asks all of them.
///
/// Task 0469: there are two witnesses. A new subscriber sets `JustOne` when the process has at
/// most one subscriber after it. With one witness, the flag stays on until the first capture
/// registers, and a thread that read it before then could cache "no" after the capture's rebuild.
/// With two, the flag is already off when the first capture starts. A thread that read the flag
/// before the second witness could still store its result late; the capture's own start rebuilds
/// every stored result.
pub(crate) fn capture() -> (Lines, tracing::subscriber::DefaultGuard) {
    static WITNESSES: OnceLock<[tracing::Dispatch; 2]> = OnceLock::new();
    WITNESSES.get_or_init(|| std::array::from_fn(|_| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default())));
    let lines = Lines::default();
    let guard = tracing::subscriber::set_default(lines.clone());
    (lines, guard)
}
