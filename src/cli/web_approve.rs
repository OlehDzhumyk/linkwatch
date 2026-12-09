//! `linkwatch web approve [<code>] [--view [--name <n>]]`: approve a waiting browser with full or
//! view-only access, or list them (task 0443 steps 2, 3, docs/design/web-pairing.md §6, §8). The waiting entries are in the memory of the service, so the
//! command asks its own listener over HTTP with `Authorization: Bearer <owner token>`. The token
//! goes only to that address (loopback or this host's own) and is never printed.

use super::web_token::{PORT_BUSY, SUDO_LINE};
use lw_check::web_access;
use lw_config::Web;
use lw_config::credentials::{self, FileToken};
use std::io::{Read as _, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Longest wait for the connect and for each read or write. Reason: the service is on this host;
/// it answers in milliseconds (the same limit as `web token` asks the UI with).
const ANSWER_TIMEOUT: Duration = Duration::from_secs(1);
/// The most bytes read of an answer: 8 waiting entries of about 200 bytes each.
const MAX_ANSWER_BYTES: u64 = 64 * 1024;
/// The most characters of a user agent printed.
const UA_PRINT_CHARS: usize = 60;

/// What the command asks the host. Tests give a fake token file.
pub(crate) struct Host {
    pub(crate) path: PathBuf,
    pub(crate) read: fn(&Path) -> FileToken,
}

impl Host {
    /// The real token file of a packaged install.
    pub(crate) fn real() -> Self {
        Self { path: PathBuf::from(credentials::CREDENTIALS_PATH), read: credentials::read }
    }
}

/// What an approval gives: full access (the owner token), or view only with a guest name (None:
/// the service names it `guest-<first 4 of the code>`).
pub(crate) enum Kind<'a> {
    Full,
    View(Option<&'a str>),
}

/// The command with the real token file; `Ok(false)` is exit code 1.
pub(crate) fn main(web: &Web, code: Option<&str>, kind: &Kind<'_>) -> anyhow::Result<bool> {
    let (stdout, stderr) = (std::io::stdout(), std::io::stderr());
    Ok(run_as(web, code, kind, &Host::real(), &mut stdout.lock(), &mut stderr.lock()))
}

pub(super) fn say(w: &mut dyn Write, line: &str) {
    let _ = writeln!(w, "{line}");
}

/// The owner token and the address of the service, after the token-free probe; None after an
/// error text (web off, no token, nobody or another program on the port).
pub(super) fn reach(web: &Web, host: &Host, err: &mut dyn Write) -> Option<(String, SocketAddr)> {
    if !web.enabled {
        say(err, "error: the web UI is off in the config ([web] enabled = false)");
        return None;
    }
    let file = if web.token.is_some() { FileToken::Missing } else { (host.read)(&host.path) };
    let token = owner_token(web, &file, err)?;
    let listen = web.resolve(&file).listen;
    let addr = web_access::probe_addr(listen);
    if let Err(e) = linkwatch_owns(listen, addr) {
        say(err, &e);
        return None;
    }
    Some((token, addr))
}

/// Runs the command with full access; false is exit code 1 (the tests of step 2 call it).
#[cfg(test)]
pub(crate) fn run(web: &Web, code: Option<&str>, host: &Host, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    run_as(web, code, &Kind::Full, host, out, err)
}

/// The JSON body of an approval. A name is sent only when it follows the rule of the file.
fn approve_body(code: &str, kind: &Kind<'_>) -> Result<String, String> {
    match kind {
        Kind::Full => Ok(format!(r#"{{"code":"{code}","kind":"full"}}"#)),
        Kind::View(None) => Ok(format!(r#"{{"code":"{code}","kind":"view"}}"#)),
        Kind::View(Some(n)) if lw_config::guests::name_ok(n) => Ok(format!(r#"{{"code":"{code}","kind":"view","name":"{n}"}}"#)),
        Kind::View(Some(_)) => Err("error: a name has 1 to 32 characters of a-z, 0-9 and -, for example phone-2".into()),
    }
}

/// Runs the command; false is exit code 1.
pub(crate) fn run_as(web: &Web, code: Option<&str>, kind: &Kind<'_>, host: &Host, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let code = match code.map(parse_code) {
        Some(None) => {
            say(err, "error: this is not a pairing code: a code has 8 characters (letters and digits), for example k7mq-2xfp");
            return false;
        }
        Some(Some(c)) => Some(c),
        None => None,
    };
    let body = match code.as_deref().map(|c| approve_body(c, kind)).transpose() {
        Ok(b) => b,
        Err(e) => {
            say(err, &e);
            return false;
        }
    };
    let Some((token, addr)) = reach(web, host, err) else { return false };
    let req = match &body {
        Some(b) => request("POST", "/api/pair/approve", addr, &token, Some(b)),
        None => request("GET", "/api/pair", addr, &token, None),
    };
    match exchange(addr, &req) {
        Err(e) => {
            say(err, &e);
            false
        }
        Ok(answer) => match &code {
            Some(c) => approved(c, addr, &answer, out, err),
            None => listed(addr, &answer, out, err),
        },
    }
}

/// The code in the form the service shows (`xxxx-xxxx`), read as the service reads it: case,
/// `-` and spaces do not matter; `o` is `0`, `i` and `l` are `1`.
fn parse_code(typed: &str) -> Option<String> {
    const ALPHABET: &str = "0123456789abcdefghjkmnpqrstvwxyz";
    let mut c = String::new();
    for ch in typed.chars().filter(|ch| *ch != '-' && !ch.is_whitespace()) {
        let ch = match ch.to_ascii_lowercase() {
            'o' => '0',
            'i' | 'l' => '1',
            ch => ch,
        };
        if !ALPHABET.contains(ch) {
            return None;
        }
        c.push(ch);
    }
    (c.len() == 8).then(|| format!("{}-{}", &c[..4], &c[4..]))
}

/// The owner token: `[web] token`, else the token file (needs sudo). None after an error text.
fn owner_token(web: &Web, file: &FileToken, err: &mut dyn Write) -> Option<String> {
    if let Some(t) = &web.token {
        return Some(t.clone());
    }
    match file {
        FileToken::Good(s) => return Some(s.expose().to_string()),
        FileToken::Missing => {
            say(
                err,
                "error: the web UI has no token, so every browser opens it without approval. Make one: sudo linkwatch web token --new",
            );
        }
        FileToken::Bad(why) => say(err, &format!("error: the token file is not valid: {why}")),
        FileToken::NoAccess(_) => say(err, &format!("error: {SUDO_LINE}")),
    }
    None
}

/// An HTTP/1.0 request, written by hand as `web_access::ui_answers` does. No `Origin`: the
/// service takes a request without it, as from any non-browser client.
pub(super) fn request(method: &str, path: &str, addr: SocketAddr, token: &str, json: Option<&str>) -> String {
    let mut r = format!("{method} {path} HTTP/1.0\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n");
    if let Some(body) = json {
        r.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()));
    } else {
        r.push_str("\r\n");
    }
    r
}

/// The status code and the body of the answer. The error texts never hold the token.
pub(super) struct Answer {
    pub(super) status: u16,
    pub(super) body: String,
}

fn no_service(addr: SocketAddr) -> String {
    format!("The linkwatch service does not answer on {addr}: sudo systemctl start linkwatch")
}

fn port_busy(addr: SocketAddr) -> String {
    format!("Another program answers on {addr}: {PORT_BUSY}, then restart the service.")
}

/// The token-free probe first: when the service is stopped, another local program may hold the
/// port, and the owner token must not reach it.
fn linkwatch_owns(listen: SocketAddr, addr: SocketAddr) -> Result<(), String> {
    match web_access::ui_answers(listen) {
        web_access::UiAnswer::Linkwatch => Ok(()),
        web_access::UiAnswer::Other => Err(port_busy(addr)),
        web_access::UiAnswer::Nothing | web_access::UiAnswer::Unknown => Err(no_service(addr)),
    }
}

pub(super) fn exchange(addr: SocketAddr, req: &str) -> Result<Answer, String> {
    let no_service = no_service(addr);
    let mut s = TcpStream::connect_timeout(&addr, ANSWER_TIMEOUT).map_err(|_| no_service.clone())?;
    let _ = s.set_read_timeout(Some(ANSWER_TIMEOUT));
    let _ = s.set_write_timeout(Some(ANSWER_TIMEOUT));
    s.write_all(req.as_bytes()).map_err(|_| no_service.clone())?;
    let mut buf = Vec::new();
    let _ = s.take(MAX_ANSWER_BYTES).read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let busy = || port_busy(addr);
    let (head, body) = text.split_once("\r\n\r\n").ok_or_else(|| if buf.is_empty() { no_service.clone() } else { busy() })?;
    let status = head.split(' ').nth(1).and_then(|c| c.parse().ok()).ok_or_else(busy)?;
    Ok(Answer { status, body: body.to_string() })
}

/// Printable ASCII only, at most [`UA_PRINT_CHARS`]: a user agent comes from any browser on the
/// network and must not reach the terminal as control characters.
pub(super) fn printable(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(UA_PRINT_CHARS).collect()
}

pub(super) fn field<'a>(v: &'a serde_json::Value, key: &str) -> &'a str {
    v.get(key).and_then(serde_json::Value::as_str).unwrap_or("")
}

pub(super) fn error_text(addr: SocketAddr, a: &Answer, out_err: &mut dyn Write) {
    let reason = serde_json::from_str::<serde_json::Value>(&a.body).ok().map(|v| printable(field(&v, "error")));
    match (a.status, reason) {
        (401, _) => say(out_err, "error: the service refused the token; if it changed in the last 2 s, run the command again"),
        (_, Some(why)) if !why.is_empty() => say(out_err, &format!("error: the service on {addr} said: {why}")),
        _ => say(out_err, &port_busy(addr)),
    }
}

fn approved(code: &str, addr: SocketAddr, a: &Answer, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    match a.status {
        200 => {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&a.body) else {
                say(err, &port_busy(addr));
                return false;
            };
            let (ua, ip) = (printable(field(&v, "user_agent")), printable(field(&v, "ip")));
            let access = match field(&v, "kind") {
                "view" => format!("view-only access as {} (revoke: sudo linkwatch web revoke {0})", printable(field(&v, "name"))),
                _ => "full access".to_string(),
            };
            say(out, &format!("Approved {code} ({ua}, {ip}): {access}. The browser opens the UI within 2 s."));
            true
        }
        404 => {
            say(err, &format!("No waiting sign-in with code {code}. Codes live 5 minutes: reload the sign-in page for a new code."));
            false
        }
        409 if a.body.contains("already approved") => {
            say(err, &format!("Code {code} is already approved."));
            false
        }
        _ => {
            error_text(addr, a, err);
            false
        }
    }
}

fn listed(addr: SocketAddr, a: &Answer, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let list = (a.status == 200).then(|| serde_json::from_str::<Vec<serde_json::Value>>(&a.body).ok()).flatten();
    let Some(list) = list else {
        error_text(addr, a, err);
        return false;
    };
    if list.is_empty() {
        say(out, "No browser waits for approval. Open the UI on the new browser: its sign-in page shows a code.");
        return true;
    }
    say(out, "Browsers that wait for approval (approve one: sudo linkwatch web approve <code>):");
    for e in &list {
        let age = e.get("age_s").and_then(serde_json::Value::as_u64).unwrap_or(0);
        let (code, ip, ua) = (printable(field(e, "code")), printable(field(e, "ip")), printable(field(e, "user_agent")));
        say(out, &format!("  {code}  {age} s  {ip}  {ua}"));
    }
    true
}

#[cfg(test)]
mod tests;
