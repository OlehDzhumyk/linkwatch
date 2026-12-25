//! `linkwatch web approve [<code>] [--view [--name <n>]]`: approve a waiting browser with full or
//! view-only access, or list them (task 0443 steps 2, 3, docs/design/web-pairing.md §6, §8). The waiting entries are in the memory of the service, so the
//! command asks its own listener over HTTP with `Authorization: Bearer <owner token>`. The token
//! goes only to a socket of the service user ([`Service::exchange`]) and is never printed.

use super::web_down::{not_listening, other_program};
use super::web_token::SUDO_LINE;
use super::wire::port::LONGEST_PAUSE;
use lw_check::service_socket::{Refusal, ServiceUser, Sockets};
use lw_check::web_access::{self, UiAnswer};
use lw_config::credentials::{self, FileToken};
use lw_config::{Config, Web};
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};

mod own_source;

/// The most bytes read of an answer: 8 waiting entries of about 200 bytes each.
const MAX_ANSWER_BYTES: usize = 64 * 1024;
/// The most characters of a user agent printed.
const UA_PRINT_CHARS: usize = 60;

/// What the command asks the host. Tests give a fake token file and can change the socket tables.
pub(crate) struct Host {
    pub(crate) path: PathBuf,
    pub(crate) read: fn(&Path) -> FileToken,
    /// The data directory of the service: its owner is the service user.
    pub(crate) data_dir: PathBuf,
    pub(crate) sockets: Box<dyn Fn() -> Result<Sockets, Refusal>>,
}

impl Host {
    /// The real token file of a packaged install and the real sockets.
    pub(crate) fn real(data_dir: &Path) -> Self {
        Self {
            path: PathBuf::from(credentials::CREDENTIALS_PATH),
            read: credentials::read,
            data_dir: data_dir.to_path_buf(),
            sockets: Box::new(Sockets::read),
        }
    }
}

/// What an approval gives: a key for full access, or one for view only with a guest name (None:
/// the service names it `guest-<first 4 of the code>`).
pub(crate) enum Kind<'a> {
    Full,
    View(Option<&'a str>),
}

/// The command with the real token file; `Ok(false)` is exit code 1.
pub(crate) fn main(cfg: &Config, code: Option<&str>, kind: &Kind<'_>) -> anyhow::Result<bool> {
    let (stdout, stderr) = (std::io::stdout(), std::io::stderr());
    Ok(run_as(&cfg.web, code, kind, &Host::real(&cfg.data_dir), &mut stdout.lock(), &mut stderr.lock()))
}

pub(super) fn say(w: &mut dyn Write, line: &str) {
    let _ = writeln!(w, "{line}");
}

/// The service of this host. The token is private: [`Service::exchange`] is the only way to send it.
pub(super) struct Service<'a> {
    token: String,
    pub(super) addr: SocketAddr,
    /// The IPv4 address to ask first ([`own_source`]): `addr`, or 127.0.0.1 for `listen = "[::]"`.
    v4: Option<SocketAddr>,
    host: &'a Host,
}

/// The owner token and the address of the service; None after an error text (web off, no token).
/// It sends nothing.
pub(super) fn reach<'a>(web: &Web, host: &'a Host, err: &mut dyn Write) -> Option<Service<'a>> {
    if !web.enabled {
        say(err, "error: the web UI is off in the config ([web] enabled = false)");
        return None;
    }
    let file = if web.token.is_some() { FileToken::Missing } else { (host.read)(&host.path) };
    let token = owner_token(web, &file, err)?;
    let listen = web.resolve(&file).listen;
    let addr = web_access::probe_addr(listen);
    let v4 = if listen.ip().is_unspecified() { SocketAddr::new(Ipv4Addr::LOCALHOST.into(), listen.port()) } else { addr };
    Some(Service { token, addr, v4: Some(v4).filter(SocketAddr::is_ipv4), host })
}

impl Service<'_> {
    /// Sends one request with the owner token and reads the answer. Every command that sends the
    /// token does it here, on a connection that [`Service::connect`] checked.
    pub(super) fn exchange(&self, method: &str, path: &str, json: Option<&str>) -> Result<Answer, String> {
        let mut s = self.connect()?;
        s.write_all(request(method, path, self.addr, &self.token, json).as_bytes()).map_err(|_| closed(self.addr))?;
        read_answer(s, self.addr)
    }

    /// A connection whose other end is a socket of the service (task 0575). When the service is
    /// stopped, any local user can hold the port and answer the public marker, so the kernel must
    /// say who holds it: before the connect, and again on this same connection after the marker.
    /// Both checks are about `to`, the address that this connection goes to.
    fn connect(&self) -> Result<TcpStream, String> {
        let addr = self.addr;
        let refused = |r: Refusal| refusal_text(addr, &r);
        let user = ServiceUser::of(&self.host.data_dir).map_err(refused)?;
        let now = (self.host.sockets)().map_err(refused)?;
        now.listeners(addr, user).map_err(refused)?;
        let v4 = self.v4.filter(|to| now.listeners(*to, user).is_ok());
        let (mut s, to) = match v4.and_then(|to| Some((own_source::connect(to)?, to))) {
            Some(connected) => connected,
            None => {
                (web_access::connect(addr).map_err(|why| if why == UiAnswer::Unknown { slow(addr) } else { not_listening(addr) })?, addr)
            }
        };
        match web_access::ui_on(&mut s, addr) {
            UiAnswer::Linkwatch => {}
            UiAnswer::Other => return Err(other_program(addr)),
            UiAnswer::Nothing => return Err(not_listening(addr)),
            UiAnswer::Unknown => return Err(slow(addr)),
        }
        let own = s.local_addr().map_err(|_| not_listening(addr))?;
        // The marker came, so the connection is accepted. Its row must have the service user. Uid 0
        // counts only when root listens on the address: a socket that the kernel accepted for
        // another user shows uid 0 too. The limit that stays: root started the service by hand.
        let now = (self.host.sockets)().map_err(refused)?;
        for listens in [addr, to] {
            now.listeners(listens, user).map_err(refused)?;
        }
        now.connection(to, own, user).map_err(refused)?;
        Ok(s)
    }
}

/// Runs the command with full access; false is exit code 1 (the tests of step 2 call it).
#[cfg(all(test, target_os = "linux"))]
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
            say(
                err,
                "error: this is not a pairing code: a code has 8 characters (letters and digits), for example k7mq-2xfp; the first 4 are enough",
            );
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
    let Some(service) = reach(web, host, err) else { return false };
    let addr = service.addr;
    let answer = match &body {
        Some(b) => service.exchange("POST", "/api/pair/approve", Some(b)),
        None => service.exchange("GET", "/api/pair", None),
    };
    match answer {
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

/// The code in the form the service shows (`xxxx-xxxx`), or its first 4 characters, read as the
/// service reads it: case, `-` and spaces do not matter; `o` is `0`, `i` and `l` are `1`.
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
    match c.len() {
        4 => Some(c),
        8 => Some(format!("{}-{}", &c[..4], &c[4..])),
        _ => None,
    }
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

/// An HTTP/1.0 request, written by hand as `web_access::ui_on` does. No `Origin`: the
/// service takes a request without it, as from any non-browser client.
fn request(method: &str, path: &str, addr: SocketAddr, token: &str, json: Option<&str>) -> String {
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

/// Something listens on `addr`, as the socket tables say, but its answer did not come in time: the
/// service is slow, not stopped. The token is not sent yet.
fn slow(addr: SocketAddr) -> String {
    let limit = web_access::ANSWER_TIMEOUT.as_secs();
    format!(
        "error: a program of the service user or of root listens on {addr}, but it did not answer in {limit} s. Nothing was sent or \
         changed: run the command again in some seconds"
    )
}

/// The request is sent and the answer did not come in time: a change can be done already.
fn no_answer(addr: SocketAddr) -> String {
    let limit = web_access::ANSWER_TIMEOUT.as_secs();
    format!(
        "error: no full answer from the service on {addr} in {limit} s. A change can be done already: look before you try again: \
         {LOOK_FIRST}"
    )
}

/// The request with the token went out, or a part of it, and the service closed the connection with no
/// answer (task 0849 f1). It held the port a moment ago, so this is no busy port.
fn closed(addr: SocketAddr) -> String {
    format!(
        "error: the service on {addr} closed the connection and gave no answer; possibly it stopped or restarted just now. A change can \
         be done already: look before you try again: {LOOK_FIRST}"
    )
}

/// The commands that show if a change is done.
const LOOK_FIRST: &str = "sudo linkwatch web devices, or sudo linkwatch web home";

/// A 404 for the route of a command.
pub(super) const OLDER_SERVICE: &str = "error: the running service is older than this command: sudo systemctl restart linkwatch";

/// Why nothing was sent and what to do.
fn refusal_text(addr: SocketAddr, why: &Refusal) -> String {
    let port = addr.port();
    let (cause, fix) = match why {
        Refusal::NoListener => return not_listening(addr),
        Refusal::Foreign { uid, service } => (
            format!(
                "a program of user id {uid} holds port {port}, but the owner of the data directory, who must run the service, has user id {service}"
            ),
            // A process name proves nothing, and the uid can be of an attacker: the text must not
            // say "if it is linkwatch" or advise a new owner for the directory.
            format!(
                "Find its process id: sudo ss -ltnp 'sport = :{port}'. Compare it with MainPID of the service: systemctl show -p \
                 MainPID,User linkwatch. If they differ, stop that program; its name proves nothing. If the service runs, it then takes the \
                 port itself after at most {} s; if it is stopped: sudo systemctl start linkwatch",
                LONGEST_PAUSE.as_secs()
            ),
        ),
        Refusal::NotAccepted => (
            format!("the connection to {addr} does not end at a program of the linkwatch service"),
            format!(
                "If the service restarted just now, run the command again. Else look for a port forward or a firewall rule for port {port}"
            ),
        ),
        Refusal::Unreadable(what) => (
            format!("cannot see which program holds port {port}: {what}"),
            "Run the command on the Linux computer of the service, outside a sandbox".into(),
        ),
        Refusal::NoServiceUser(what) => (
            format!("the owner of the data directory is the user of the service, but {what}"),
            "Use the config of the service (--config), or name its data directory (--data-dir)".into(),
        ),
    };
    format!("error: the web token was not sent: {cause}. {fix}.")
}

fn read_answer(mut s: TcpStream, addr: SocketAddr) -> Result<Answer, String> {
    let (buf, read) = web_access::read_answer(&mut s, MAX_ANSWER_BYTES);
    if read.is_err_and(|e| web_access::timed_out(&e)) {
        return Err(no_answer(addr));
    }
    let text = String::from_utf8_lossy(&buf);
    let busy = || other_program(addr);
    let (head, body) = text.split_once("\r\n\r\n").ok_or_else(|| if buf.is_empty() { closed(addr) } else { busy() })?;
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

/// The wrong-token limit of the service (`token_guard::too_many`, a plain text). The command
/// has the address of other programs only when [`own_source`] does not work: then a program or a client
/// of a proxy on this computer can use up the tries.
fn too_many_wrong(body: &str) -> String {
    let wait = body.split_once("wait ").and_then(|(_, t)| t.split(' ').next()?.parse::<u16>().ok());
    let wait = wait.map_or_else(|| "one minute".into(), |s| format!("{s} s"));
    format!(
        "error: too many wrong tokens came from the address of this command (a program or a proxy on this computer can send them). \
         Wait {wait}, then run the command again"
    )
}

pub(super) fn error_text(addr: SocketAddr, a: &Answer, out_err: &mut dyn Write) {
    let reason = serde_json::from_str::<serde_json::Value>(&a.body).ok().map(|v| printable(field(&v, "error")));
    match (a.status, reason) {
        (401, _) => say(out_err, "error: the service refused the token; if it changed in the last 2 s, run the command again"),
        (429, None) => say(out_err, &too_many_wrong(&a.body)),
        (_, Some(why)) if !why.is_empty() => say(out_err, &format!("error: the service on {addr} said: {why}")),
        _ => say(out_err, &other_program(addr)),
    }
}

fn approved(code: &str, addr: SocketAddr, a: &Answer, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    match a.status {
        200 => {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&a.body) else {
                say(err, &other_program(addr));
                return false;
            };
            let (ua, ip) = (printable(field(&v, "user_agent")), printable(field(&v, "ip")));
            // The whole code, also when the person typed 4 characters.
            let whole = printable(field(&v, "code"));
            let code = if whole.is_empty() { code } else { &whole };
            let access = if field(&v, "kind") == "view" { "view-only access" } else { "full access" };
            let access = format!("{access} as {} (revoke: sudo linkwatch web revoke {0})", printable(field(&v, "name")));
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

// Another OS has no socket tables: there the commands always refuse (`lw_check::service_socket`).
#[cfg(test)]
#[cfg(target_os = "linux")]
pub(super) mod test_util;
#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests;
#[cfg(test)]
#[cfg(target_os = "linux")]
mod wait_tests; // task 0596
