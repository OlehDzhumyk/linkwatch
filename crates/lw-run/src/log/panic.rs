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

/// True when `t` is an IP address (with or without a port) or a MAC address (six pairs of hex digits).
fn is_address(t: &str) -> bool {
    let mac = t.split([':', '-']).count() == 6 && t.split([':', '-']).all(|g| g.len() == 2 && g.bytes().all(|b| b.is_ascii_hexdigit()));
    mac || t.parse::<std::net::IpAddr>().is_ok() || t.parse::<std::net::SocketAddr>().is_ok()
}

/// The part of `run` (a run of address characters) that is an address: the run itself, or the run
/// without a leading `:[.-` (`ip:192.0.2.1`) and a trailing `]` (`[192.0.2.1]`). Byte range.
fn address_span(run: &str) -> Option<(usize, usize)> {
    let whole = run.trim_end_matches(['.', ':']);
    if is_address(whole) {
        return Some((0, whole.len()));
    }
    let lead = run.len() - run.trim_start_matches([':', '[', '.', '-']).len();
    let core = run[lead..].trim_end_matches([']', '.', ':']);
    is_address(core).then_some((lead, lead + core.len()))
}

/// `text` without addresses. A panic text comes from an `unwrap` or an `assert` and can hold the
/// address of the home network; the journal goes into public bug reports (task 0546). An address
/// is replaced only when no letter or digit touches it (`core::cell` stays). Other private data
/// (a name) cannot be found by its shape.
pub(crate) fn scrub(text: &str) -> String {
    let in_address = |c: char| c.is_ascii_hexdigit() || matches!(c, '.' | ':' | '-' | '[' | ']');
    let touches = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut prev: Option<char> = None;
    while !rest.is_empty() {
        let n = rest.find(|c| !in_address(c)).unwrap_or(rest.len());
        let n = if n == 0 { rest.chars().next().map_or(1, char::len_utf8) } else { n };
        let (run, tail) = rest.split_at(n);
        match address_span(run) {
            Some((s, e))
                if !touches(run[..s].chars().next_back().or(prev)) && !touches(run[e..].chars().next().or(tail.chars().next())) =>
            {
                out.push_str(&run[..s]);
                out.push_str("<address>");
                out.push_str(&run[e..]);
            }
            _ => out.push_str(run),
        }
        prev = run.chars().next_back();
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
