//! A panic in the journal: its cause, where it happened and the session (task 0542).
//!
//! The default hook writes to stderr, with no level. Threads that catch the panic themselves
//! (the heavy queue, the web build thread) log only "a job panicked"; the hook runs before they
//! catch it, so it is the one place that sees the message.

use std::panic::PanicHookInfo;
use std::sync::Mutex;

static SESSION: Mutex<Option<String>> = Mutex::new(None);

/// Names the session that the run has now; the panic line shows it.
pub(crate) fn set_session(name: Option<String>) {
    *SESSION.lock().unwrap_or_else(|e| e.into_inner()) = name;
}

/// The text of a panic: the payload when it is a string, else "unknown".
pub(crate) fn cause(info: &PanicHookInfo<'_>) -> String {
    let p = info.payload();
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown".into())
}

/// The one line of a panic, for the journal.
pub(crate) fn line_of(thread: &str, at: &str, session: &str, cause: &str) -> String {
    format!("panic in thread {thread} at {at} (session {session}): {cause}")
}

fn line(info: &PanicHookInfo<'_>) -> String {
    let session = SESSION.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| "none".into());
    let at = info.location().map_or_else(|| "unknown place".to_string(), |l| format!("{}:{}", l.file(), l.line()));
    let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
    line_of(&thread, &at, &session, &cause(info))
}

/// Logs each panic as an ERROR line, then runs the previous hook.
pub fn install_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("{}", line(info));
        previous(info);
    }));
}
