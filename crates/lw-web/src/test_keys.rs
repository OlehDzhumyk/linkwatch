//! Helpers for the tests of the keys (tasks 0443, 0566): the key file in a temporary directory, a
//! server that can write it, and a request from any address.

use super::pairing_route_tests::{cookie_value, req};
use super::test_util::TOK;
use super::*;
use crate::caller::LocalAddr;
use crate::guests::{Clock, hash_hex, owner_fingerprint};
use lw_config::guests;
use std::path::Path;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tower_service::Service as _;

// ---------- the key file of the binary (`src/cli/wire.rs`) in short ----------

pub(super) fn to_web(f: guests::GuestsFile) -> GuestList {
    let entry = |g: guests::Guest| GuestEntry {
        name: g.name,
        kind: match g.kind {
            guests::Kind::Host => KeyKind::Host,
            guests::Kind::Full => KeyKind::Full,
            guests::Kind::View => KeyKind::View,
        },
        secret_sha256: g.secret_sha256,
        created: g.created,
        expires: g.expires,
        last_used: g.last_used,
        made_by: g.made_by,
        label: g.label,
        approved_by: g.approved_by,
    };
    GuestList {
        owner: f.owner,
        old_cookie_until: f.old_cookie_until,
        old_cookies_ended: f.old_cookies_ended,
        entries: f.guests.into_iter().map(entry).collect(),
    }
}

fn from_web(l: &GuestList) -> guests::GuestsFile {
    let entry = |e: GuestEntry| guests::Guest {
        name: e.name,
        kind: match e.kind {
            KeyKind::Host => guests::Kind::Host,
            KeyKind::Full => guests::Kind::Full,
            KeyKind::View => guests::Kind::View,
        },
        secret_sha256: e.secret_sha256,
        created: e.created,
        expires: e.expires,
        last_used: e.last_used,
        made_by: e.made_by,
        label: e.label,
        approved_by: e.approved_by,
    };
    let l = l.clone();
    guests::GuestsFile {
        owner: l.owner,
        old_cookie_until: l.old_cookie_until,
        old_cookies_ended: l.old_cookies_ended,
        guests: l.entries.into_iter().map(entry).collect(),
    }
}

fn read_guests(path: &Path) -> GuestsRead {
    match guests::read(path) {
        guests::GuestsRead::Missing => GuestsRead::Missing,
        guests::GuestsRead::Good(f) => GuestsRead::Good(to_web(f)),
        guests::GuestsRead::Bad(m) | guests::GuestsRead::NoAccess(m) => GuestsRead::Bad(m),
    }
}

pub(super) fn store(dir: &Path) -> GuestsStore {
    GuestsStore {
        path: guests::path(dir),
        recheck: Duration::ZERO,
        read: read_guests,
        write: |p, l| guests::write(p, &from_web(l)),
        check: |l| guests::validate(&from_web(l)),
    }
}

/// The key list in `dir`, or an empty one.
pub(super) fn keys_in(dir: &Path) -> GuestList {
    match read_guests(&guests::path(dir)) {
        GuestsRead::Missing => GuestList::default(),
        GuestsRead::Good(l) => l,
        GuestsRead::Bad(why) => panic!("not a good key file: {why}"),
    }
}

/// A clock at `now` (RFC 3339).
pub(super) fn clock_at(now: &str, synced: bool) -> Clock {
    Clock { now: now.parse().unwrap(), synced }
}

/// A key of the file for the browser secret `secret`; its life started now.
pub(super) fn key(name: &str, kind: KeyKind, secret: &str) -> GuestEntry {
    GuestEntry::new(name, kind, hash_hex(secret), &Clock { now: chrono::Utc::now(), synced: true }, "command")
}

/// A key list for the owner [`TOK`]; old cookies count.
pub(super) fn list(entries: Vec<GuestEntry>) -> GuestList {
    GuestList { owner: owner_fingerprint(TOK), entries, ..GuestList::default() }
}

pub(super) fn write_list(dir: &Path, list: &GuestList) {
    guests::write(&guests::path(dir), &from_web(list)).unwrap();
}

// ---------- servers ----------

/// A server that keeps its keys in a temporary directory of its own.
pub(super) async fn serve_keys(live: Live, token: Option<&str>, opts: WebRouterOpts) -> SocketAddr {
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let opts = WebRouterOpts { guests: Some(store(dir.path())), ..opts };
    let token = token.map(str::to_string);
    tokio::spawn(async move {
        let d = dir.path().to_path_buf();
        serve_on_with_opts(listener, live, d, None, token, None, opts, std::future::pending()).await
    });
    addr
}

/// Signs a browser in with the token [`TOK`] and gives its `Cookie` header: an own `full` key.
pub(super) async fn signed_in(addr: SocketAddr) -> String {
    let (c, head, _) = req(addr, "GET", &format!("/signin?token={TOK}"), &[], "").await;
    assert_eq!(c, 303, "{head}");
    let secret = cookie_value(&head, "linkwatch_token").unwrap_or_else(|| panic!("no key: {head}"));
    assert_ne!(secret, TOK, "the cookie holds the owner token");
    format!("Cookie: linkwatch_token={secret}")
}

/// An open live stream of a browser, after the head of its 200 answer.
pub(super) async fn open_live(addr: SocketAddr, cookie: &str) -> TcpStream {
    let mut s = TcpStream::connect(addr).await.unwrap();
    s.write_all(format!("GET /api/live HTTP/1.1\r\nHost: {addr}\r\n{cookie}\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut b = [0u8; 1];
        assert_eq!(tokio::time::timeout(Duration::from_secs(5), s.read(&mut b)).await.unwrap().unwrap(), 1);
        head.push(b[0]);
    }
    let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
    assert!(head.starts_with("http/1.1 200") && head.contains("text/event-stream"), "{head}");
    s
}

/// Longest wait for the end of a stream whose key no longer counts. Reason: the reject limit of
/// task 0566 ("a revoked key still reads `/api/live` after 2 s"); the server looks each 1 s.
const STREAM_END_LIMIT: Duration = Duration::from_secs(2);

/// Whether the server ends the stream within [`STREAM_END_LIMIT`].
pub(super) async fn ends(s: &mut TcpStream) -> bool {
    tokio::time::timeout(STREAM_END_LIMIT, s.read_to_end(&mut Vec::new())).await.is_ok()
}

/// The clock of the host in the live state.
pub(super) fn set_synced(live: &Live, synced: Option<bool>) {
    live.update(|s| s.host = Some(crate::model::HostSample { clock_synced: synced, ..Default::default() }));
}

// ---------- the home file of the binary in short ----------

thread_local! {
    /// The boot clock of [`home_store`], in ns.
    pub(super) static BOOT_NS: std::cell::Cell<u64> = const { std::cell::Cell::new(1_000_000_000_000) };
}

fn read_home(path: &Path) -> HomeRead {
    match lw_config::home::read(path) {
        lw_config::home::HomeRead::Missing => HomeRead::Missing,
        lw_config::home::HomeRead::Good(r) => HomeRead::Good(r),
        lw_config::home::HomeRead::Bad(why) | lw_config::home::HomeRead::NoAccess(why) => HomeRead::Bad(why),
    }
}

/// The home file in `dir`, looked at for each request.
pub(super) fn home_store(dir: &Path) -> HomeStore {
    let path = lw_config::home::path(dir);
    let (read, write) = (read_home as fn(&Path) -> HomeRead, lw_config::home::write);
    HomeStore { path, recheck: Duration::ZERO, read, write, boot_ns: || BOOT_NS.get(), scan_s: 1800, route: None }
}

// ---------- requests from any address, without a socket ----------

pub(super) const HOST: &str = "192.0.2.10:8080";
pub(super) const AT_HOST: &str = "192.0.2.10";
pub(super) const FAR: &str = "192.0.2.77";

/// The state of a server at [`HOST`] with the keys and the home file of `dir`.
pub(super) fn state_in(dir: &Path, live: Live) -> AppState {
    let opts = WebRouterOpts { guests: Some(store(dir)), home: Some(home_store(dir)), ..Default::default() };
    let (stop, stop_rx) = watch::channel(false);
    std::mem::forget(stop); // The server never stops in a test.
    AppState::new(live, dir.to_path_buf(), None, Some(TOK.into()), None, opts, stop_rx)
}

/// One answer: the status, the value of a new `linkwatch_token` cookie, and the body.
pub(super) struct Got {
    pub(super) code: u16,
    pub(super) cookie: Option<String>,
    /// The value of a new `linkwatch_pair` cookie.
    pub(super) pair: Option<String>,
    pub(super) location: String,
    /// The `Cache-Control` header; each of several values.
    pub(super) cache: String,
    pub(super) body: String,
}

/// Where a request comes from and where it goes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place<'a> {
    pub(super) peer: &'a str,
    /// The own address of the connection.
    pub(super) local: &'a str,
    /// The `Host` header.
    pub(super) host: &'a str,
}

/// A header line for [`ask`]: this POST has no `Origin`.
pub(super) const NO_ORIGIN: &str = "Origin: ";

/// One request to the router of `st` from `peer` to [`HOST`]. `headers`: lines `Name: value`; a POST
/// has the type of its JSON or form body, and the `Origin` of its host unless `headers` has one.
pub(super) async fn ask(st: &AppState, peer: &str, line: (&str, &str), headers: &[&str], body: &str) -> Got {
    ask_at(st, Place { peer, local: AT_HOST, host: HOST }, line, headers, body).await
}

/// [`ask`] at any place.
pub(super) async fn ask_at(st: &AppState, at: Place<'_>, line: (&str, &str), headers: &[&str], body: &str) -> Got {
    let mut r = axum::http::Request::builder().method(line.0).uri(line.1).header("Host", at.host);
    if line.0 == "POST" {
        let ctype = if body.starts_with('{') { "application/json" } else { "application/x-www-form-urlencoded" };
        r = r.header("Content-Type", ctype);
        if !headers.iter().any(|h| h.starts_with("Origin: ")) {
            r = r.header("Origin", format!("http://{}", at.host));
        }
    }
    for (k, v) in headers.iter().filter(|h| **h != NO_ORIGIN).map(|h| h.split_once(": ").unwrap()) {
        r = r.header(k, v);
    }
    let r = r
        .extension(axum::extract::ConnectInfo(SocketAddr::new(at.peer.parse().unwrap(), 40000)))
        .extension(LocalAddr(SocketAddr::new(at.local.parse().unwrap(), 8080)))
        .body(axum::body::Body::from(body.to_string()))
        .unwrap();
    let answer = router(st.clone()).call(r).await.unwrap();
    let header = |name: &str| answer.headers().get_all(name).iter().map(|v| v.to_str().unwrap().to_string()).collect::<Vec<_>>();
    let set = |name: &str| header("set-cookie").iter().find_map(|c| Some(c.strip_prefix(name)?.split(';').next()?.to_string()));
    let (cookie, pair) = (set("linkwatch_token="), set("linkwatch_pair="));
    let (code, location, cache) = (answer.status().as_u16(), header("location").concat(), header("cache-control").join(" + "));
    let bytes = axum::body::to_bytes(answer.into_body(), 1 << 20).await.unwrap();
    Got { code, cookie, pair, location, cache, body: String::from_utf8_lossy(&bytes).into_owned() }
}

/// The `Cookie` header with `secret`.
pub(super) fn with(secret: &str) -> String {
    format!("Cookie: linkwatch_token={secret}")
}

pub(super) const PHONE: &str = "User-Agent: Mozilla/5.0 (Linux; Android 15) AppleWebKit/537.36 Chrome/140.0 Mobile Safari/537.36";

/// A waiting browser at [`FAR`]: its code and its `Cookie` header.
pub(super) async fn waiting(st: &AppState) -> (String, String) {
    let got = ask(st, FAR, ("GET", "/signin"), &[PHONE], "").await;
    let code = got.body.split_once(r#"id="pair-code">"#).unwrap().1.split('<').next().unwrap().to_string();
    (code, format!("Cookie: linkwatch_pair={}", got.pair.unwrap()))
}
