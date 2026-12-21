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

/// The text of a panic payload: the payload when it is a string, else "unknown". The hook and
/// the supervisor (a caught panic) read it here.
pub(crate) fn payload_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown".into())
}

/// `text` as a reader who is not the owner may see it. A panic text comes from an `unwrap` or an
/// `assert` and can hold the address of the home network; the journal goes into public bug reports
/// (task 0546). The one masker of free text finds the values (task 0553). Other private data (a
/// name) cannot be found by its shape.
pub(crate) fn scrub(text: &str) -> String {
    lw_model::mask_text(text, lw_model::Audience::Guest).into_owned()
}

/// The one line of a panic, for the journal. The cause has no address.
pub(crate) fn line_of(thread: &str, at: &str, session: &str, cause: &str) -> String {
    format!("panic in thread {thread} at {at} (session {session}): {}", scrub(cause))
}

fn line(info: &PanicHookInfo<'_>) -> String {
    let session = SESSION.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| "none".into());
    let at = info.location().map_or_else(|| "unknown place".to_string(), |l| format!("{}:{}", l.file(), l.line()));
    let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
    line_of(&thread, &at, &session, &payload_text(info.payload()))
}

/// Logs each panic as an ERROR line, then runs the previous hook.
pub fn install_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("{}", line(info));
        previous(info);
    }));
}
