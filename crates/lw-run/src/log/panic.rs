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

/// What a run of address characters is, when it is an address: an IP address (with or without a
/// port) or a MAC address (six pairs of hex digits).
fn is_address(run: &str) -> bool {
    let t = run.trim_end_matches(['.', ':']);
    let mac = t.split([':', '-']).count() == 6 && t.split([':', '-']).all(|g| g.len() == 2 && g.bytes().all(|b| b.is_ascii_hexdigit()));
    mac || t.parse::<std::net::IpAddr>().is_ok() || t.parse::<std::net::SocketAddr>().is_ok()
}

/// `text` without addresses. A panic text comes from an `unwrap` or an `assert` and can hold the
/// address of the home network; the journal goes into public bug reports (task 0546). Other
/// private data (a name) cannot be found by its shape: that is why the text is an ERROR line only
/// and never reaches a report on its own.
pub(crate) fn scrub(text: &str) -> String {
    let in_address = |c: char| c.is_ascii_hexdigit() || matches!(c, '.' | ':' | '-' | '[' | ']');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let n = rest.find(|c| !in_address(c)).unwrap_or(rest.len());
        if n == 0 {
            let c = rest.chars().next().unwrap_or(' ');
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let (run, tail) = rest.split_at(n);
        if is_address(run) {
            out.push_str("<address>");
        } else {
            out.push_str(run);
        }
        rest = tail;
    }
    out
}

/// The one line of a panic, for the journal. The cause has no address.
pub(crate) fn line_of(thread: &str, at: &str, session: &str, cause: &str) -> String {
    format!("panic in thread {thread} at {at} (session {session}): {}", scrub(cause))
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
