//! `linkwatch web token`: show the web token and the addresses to open, or replace the token
//! (`--new`). Task 0440, docs/design/web-token.md §5; the cases are the round 2b state table in
//! `tasks/0440-*.md`. The file format and its writer are in `lw_config::credentials` (one writer:
//! the postinst calls this command). The secret goes only to stdout, and only on success.

mod qr;

use lw_check::web_access::{self, Reach, UiAnswer, UpAddresses};
use lw_config::credentials::{self, FileToken};
use lw_config::{Config, LAN_LISTEN, Web};
use std::io::{BufRead, Write};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

const CONFIG_LINE: &str = "this token comes from the config file; `--new` does not change it";
pub(super) const SUDO_LINE: &str = "run with sudo (the token file is readable by root and the linkwatch group)";
pub(super) const PORT_BUSY: &str = "port busy, change [web] listen";
const UNREAD_LINE: &str = "The network interfaces of this computer cannot be read: it can have addresses that are not listed \
                           here. Look for them in the network settings of the system.";
const CHAT_LINE: &str = "Do not send this token in a chat: whoever has it controls the measurement.";

/// The flags of the command.
pub(crate) struct Opts {
    pub(crate) new: bool,
    pub(crate) yes: bool,
    pub(crate) qr: bool,
    pub(crate) quiet: bool,
}

/// The streams of the command.
pub(crate) struct Io<'a> {
    pub(crate) out: &'a mut dyn Write,
    pub(crate) err: &'a mut dyn Write,
    pub(crate) input: &'a mut dyn BufRead,
}

/// What the command asks the host. Tests give fakes; [`Host::system`] gives the real ones.
pub(crate) struct Host {
    pub(crate) path: PathBuf,
    pub(crate) read: fn(&Path) -> FileToken,
    pub(crate) write: fn(&Path, &str, Option<u32>) -> std::io::Result<()>,
    /// The group of a new file: `Some` when run as root, an error when that group is missing.
    pub(crate) group: fn() -> Result<Option<u32>, String>,
    pub(crate) answer: fn(SocketAddr) -> UiAnswer,
    /// The addresses to open; it takes `named`.
    pub(crate) addresses: fn(&[String]) -> UpAddresses,
    /// The names of `[[interfaces]]`: their addresses always show.
    pub(crate) named: Vec<String>,
    pub(crate) hostname: fn() -> Option<String>,
    /// RFC 3339 UTC time for `created`.
    pub(crate) now: fn() -> String,
    /// The terminal takes UTF-8 (the QR uses half blocks), else ASCII.
    pub(crate) utf8: bool,
}

impl Host {
    pub(crate) fn system(cfg: &Config) -> Self {
        Self {
            path: PathBuf::from(credentials::CREDENTIALS_PATH),
            read: credentials::read,
            write: credentials::write_atomic,
            group: service_group,
            answer: web_access::ui_answers,
            addresses: web_access::up_ipv4,
            named: cfg.interfaces.iter().map(|i| i.name.clone()).collect(),
            hostname: web_access::hostname,
            now: || chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            utf8: utf8_locale(),
        }
    }
}

/// Root writes the file for the service group; another user cannot change the owner.
fn service_group() -> Result<Option<u32>, String> {
    if !web_access::is_root() {
        return Ok(None);
    }
    web_access::group_id("linkwatch")
        .map(Some)
        .ok_or_else(|| "the group linkwatch does not exist: install the package, or run: sudo adduser --system --group linkwatch".into())
}

/// The first of `LC_ALL`, `LC_CTYPE`, `LANG` that is set names UTF-8.
fn utf8_locale() -> bool {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .is_some_and(|v| v.to_ascii_lowercase().replace('-', "").contains("utf8"))
}

/// The command with the real host and the standard streams; `Ok(false)` is exit code 1.
pub(crate) fn main(cfg: &Config, o: &Opts) -> anyhow::Result<bool> {
    let (stdout, stderr, stdin) = (std::io::stdout(), std::io::stderr(), std::io::stdin());
    let mut io = Io { out: &mut stdout.lock(), err: &mut stderr.lock(), input: &mut stdin.lock() };
    Ok(run(&cfg.web, o, &Host::system(cfg), &mut io))
}

fn say(w: &mut dyn Write, line: &str) {
    let _ = writeln!(w, "{line}");
}

/// Runs the command; false is exit code 1.
pub(crate) fn run(web: &Web, o: &Opts, host: &Host, io: &mut Io) -> bool {
    if let Some(tok) = &web.token {
        if o.new {
            say(io.err, &format!("error: {CONFIG_LINE}"));
            return false;
        }
        print_access(tok, web.resolve(&FileToken::Missing).listen, Some(CONFIG_LINE), web, o, host, io);
        return true;
    }
    if o.new { replace(web, o, host, io) } else { show(web, o, host, io) }
}

fn show(web: &Web, o: &Opts, host: &Host, io: &mut Io) -> bool {
    let file = (host.read)(&host.path);
    match &file {
        FileToken::Good(s) => {
            print_access(s.expose(), web.resolve(&file).listen, None, web, o, host, io);
            return true;
        }
        FileToken::Missing => say(io.err, "no web token yet. Make one: sudo linkwatch web token --new"),
        FileToken::Bad(why) => {
            say(io.err, &format!("error: the token file is not valid: {why}"));
            // A wrong owner or mode: the reason ends with its repair command, so advise no new token.
            if credentials::split_fix(why).1.is_none() {
                say(io.err, "replace it: sudo linkwatch web token --new (every device signs in again)");
            }
        }
        FileToken::NoAccess(_) => say(io.err, &format!("error: {SUDO_LINE}")),
    }
    false
}

/// `--new`: asks when the new file opens the UI to the network or drops credentials, then writes.
/// `moves` is only for that question; whether an address answers now is asked of the running
/// service ([`print_access`]).
fn replace(web: &Web, o: &Opts, host: &Host, io: &mut Io) -> bool {
    let old = (host.read)(&host.path);
    if let FileToken::NoAccess(_) = old {
        say(io.err, &format!("error: {SUDO_LINE}"));
        return false;
    }
    // Every good file gives the same plan; the secret does not matter here.
    let new_listen = web.resolve(&FileToken::Good(credentials::Secret::new(String::new()))).listen;
    let moves = web.enabled && web.resolve(&old).listen != new_listen;
    let lan =
        format!("The UI will listen on the home network ({new_listen}) after a restart: every device there can open the sign-in page.");
    let question = match &old {
        FileToken::Bad(why) => {
            let q = bad_file_question(&host.path, why);
            Some(if moves { format!("{q} {lan}") } else { q })
        }
        _ if moves => Some(lan),
        _ => None,
    };
    if let Some(q) = question
        && !confirm(&q, o, io)
    {
        say(io.err, "nothing changed");
        return false;
    }
    let Some(secret) = write_new(host, io) else { return false };
    if o.quiet {
        return true;
    }
    print_access(secret.expose(), new_listen, None, web, o, host, io);
    if !matches!(old, FileToken::Missing) {
        say(io.out, "Every device that signed in with the old token must sign in again.");
    }
    true
}

/// What `--new` over a bad file asks. It names the real cause: a wrong owner or mode has a repair
/// command, and only other refusals are about the content.
fn bad_file_question(path: &Path, reason: &str) -> String {
    match credentials::split_fix(reason) {
        (cause, Some(fix)) => {
            format!("{cause}. The repair for this is: {fix}. A new file replaces the token: every device signs in again.")
        }
        (_, None) => format!("{} holds credentials this version cannot read ({reason}). A new file replaces them.", path.display()),
    }
}

/// A new secret in a new file; None after an error (said on stderr, without the secret).
fn write_new(host: &Host, io: &mut Io) -> Option<credentials::Secret> {
    let group = match (host.group)() {
        Ok(g) => g,
        Err(e) => {
            say(io.err, &format!("error: {e}; nothing changed"));
            return None;
        }
    };
    let secret = match credentials::generate() {
        Ok(s) => s,
        Err(e) => {
            say(io.err, &format!("error: {e:#}; nothing changed"));
            return None;
        }
    };
    match (host.write)(&host.path, &credentials::render(&secret, &(host.now)()), group) {
        Ok(()) => Some(secret),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            say(io.err, &format!("error: {SUDO_LINE}"));
            None
        }
        Err(e) => {
            say(io.err, &format!("error: cannot write {}: {e}; nothing changed", host.path.display()));
            None
        }
    }
}

/// True with `--yes`, or when the person types `yes`. No terminal (end of input) is no.
fn confirm(question: &str, o: &Opts, io: &mut Io) -> bool {
    if !o.quiet {
        say(io.out, question);
    }
    o.yes || typed_yes(io)
}

/// True when the person types `yes`. No terminal (end of input) is no.
pub(super) fn typed_yes(io: &mut Io) -> bool {
    let _ = write!(io.out, "Type yes to go on: ");
    let _ = io.out.flush();
    let mut line = String::new();
    let _ = io.input.read_line(&mut line);
    line.trim() == "yes"
}

/// The token, the addresses to open, the QR and the warning. The addresses show only when the
/// running service answers there, or as "after the restart" when it still listens on loopback.
fn print_access(token: &str, listen: SocketAddr, note: Option<&str>, web: &Web, o: &Opts, host: &Host, io: &mut Io) {
    say(io.out, &format!("Token: {token}"));
    if let Some(n) = note {
        say(io.out, n);
    }
    if web.enabled {
        reach_and_addresses(token, listen, o, host, io);
    } else {
        say(io.out, "The web UI is off in the config ([web] enabled = false).");
    }
    say(io.out, CHAT_LINE);
}

fn reach_and_addresses(token: &str, listen: SocketAddr, o: &Opts, host: &Host, io: &mut Io) {
    // Only an unspecified address needs the interfaces: another one is the address to open.
    let not_asked = UpAddresses { found: Vec::new(), all_read: true };
    let UpAddresses { found: lan, all_read } = if listen.ip().is_unspecified() { (host.addresses)(&host.named) } else { not_asked };
    let (reach, asked) = web_access::reach(listen, lan.first().map(|(_, ip)| *ip), host.answer);
    let header = match reach {
        Reach::Open => "Open one of these addresses",
        Reach::AfterRestart => {
            say(io.out, "The service listens on the home network after its next start: sudo systemctl restart linkwatch");
            "After the restart, open one of these addresses"
        }
        Reach::Other => return say(io.out, &format!("Another program answers on {asked}: {PORT_BUSY}, then restart the service.")),
        Reach::Nothing => {
            return say(
                io.out,
                &format!(
                    "The UI does not answer on {asked}. Start the service: sudo systemctl start linkwatch. \
                     If it runs, the port was busy at its start: {PORT_BUSY}."
                ),
            );
        }
        Reach::Unknown => {
            return say(io.out, &format!("Unknown if the UI is open: {asked} did not answer in time. Run this command again."));
        }
    };
    let urls = urls(listen, lan, io);
    if !all_read {
        say(io.out, UNREAD_LINE);
        if urls.is_empty() {
            return; // not "no address found": nobody looked (task 0627)
        }
    }
    list_addresses(token, listen, &urls, header, o, host, io);
}

fn url(ip: std::net::IpAddr, port: u16) -> String {
    format!("http://{}/", SocketAddr::new(ip, port))
}

/// The addresses of `listen`: each address of `lan` for `0.0.0.0`. A loopback listen also says
/// how to open the UI to other devices.
fn urls(listen: SocketAddr, lan: Vec<(String, Ipv4Addr)>, io: &mut Io) -> Vec<(String, String)> {
    let port = listen.port();
    if listen.ip().is_loopback() {
        say(
            io.out,
            &format!(
                "The UI listens on this computer only ({listen}). To open it from other devices, remove the \
                 listen line under [web] in the config (or set listen = \"{LAN_LISTEN}\") and restart the service."
            ),
        );
        vec![(url(listen.ip(), port), "this computer".into())]
    } else if listen.ip().is_unspecified() {
        lan.into_iter().map(|(name, ip)| (url(ip.into(), port), name)).collect()
    } else {
        vec![(url(listen.ip(), port), String::new())]
    }
}

/// `header`, the addresses, the `.local` name, the address with the token and the QR.
fn list_addresses(token: &str, listen: SocketAddr, urls: &[(String, String)], header: &str, o: &Opts, host: &Host, io: &mut Io) {
    let port = listen.port();
    let Some((first, _)) = urls.first() else {
        say(
            io.out,
            "No home network IPv4 address found: connect the device to the network. Addresses of VPN and container \
             interfaces are not listed.",
        );
        return;
    };
    say(io.out, &format!("{header}, then paste the token on the sign-in page:"));
    for (u, name) in urls {
        say(io.out, &if name.is_empty() { format!("  {u}") } else { format!("  {u}  ({name})") });
    }
    if let Some(h) = (host.hostname)().filter(|_| listen.ip().is_unspecified()) {
        say(io.out, &format!("  http://{h}.local:{port}/  (works when the device announces mDNS, for example avahi)"));
    }
    let with_token = format!("{first}?token={token}");
    say(io.out, &format!("Or open the address with the token once: {with_token}"));
    if o.qr {
        match qr::render(&with_token, host.utf8) {
            Some(code) => {
                say(io.out, "Or scan this code with the phone camera:");
                let _ = io.out.write_all(code.as_bytes());
            }
            None => say(io.out, "The address is too long for a QR code."),
        }
    }
}

#[cfg(test)]
mod tests;
