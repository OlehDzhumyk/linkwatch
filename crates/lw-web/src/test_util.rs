//! Helpers for the web tests: a local server and a minimal HTTP/1.1 client.
//! Used by `web/tests.rs` (server level) and `web/api/tests/` (one file per tab).

use super::*;
use crate::model::{Envelope, EventKind, Record, SessionMeta};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub(super) async fn start(live: Live, data_dir: PathBuf, site: Option<Arc<Site>>) -> (SocketAddr, tokio::sync::oneshot::Sender<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    tokio::spawn(async move {
        serve_on(listener, live, data_dir, site, None, None, async move {
            let _ = rx.await;
        })
        .await
        .unwrap();
    });
    (addr, tx)
}

/// Like [`start`], and gives the state of the server: a test can hold its locks.
pub(super) async fn start_with_state(live: Live, data_dir: PathBuf) -> (SocketAddr, AppState, tokio::sync::oneshot::Sender<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let (_stop_tx, stop_rx) = watch::channel(false);
    let state = AppState::new(live, data_dir, None, None, None, WebRouterOpts::default(), stop_rx);
    let app = router(state.clone());
    tokio::spawn(async move {
        axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
            .with_graceful_shutdown(async move {
                let _ = rx.await;
            })
            .await
            .unwrap();
    });
    (addr, state, tx)
}

pub(super) async fn get(addr: SocketAddr, path: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).await.unwrap();
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut buf)).await.unwrap().unwrap();
    let text = String::from_utf8_lossy(&buf).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    let code = head.split(' ').nth(1).unwrap().parse().unwrap();
    (code, body.to_string())
}

pub(super) fn json(body: &str) -> serde_json::Value {
    serde_json::from_str(body).unwrap_or_else(|e| panic!("bad json {e}: {body}"))
}

pub(super) fn note_env(seq: u64, text: &str) -> Envelope {
    Envelope { v: 1, run: "r".into(), seq, ts: chrono::Utc::now(), mono_ns: 0, rec: Record::Event(EventKind::Note { text: text.into() }) }
}

pub(super) async fn raw(addr: SocketAddr, req: &str) -> String {
    let mut s = TcpStream::connect(addr).await.unwrap();
    s.write_all(req.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut buf)).await.unwrap().unwrap();
    String::from_utf8_lossy(&buf).into_owned()
}

// ---------- measurement control: token, fake run loop, POST ----------

pub(super) const TOK: &str = "abcdefghijklmnop1234";
pub(super) const AUTH: &str = "Authorization: Bearer abcdefghijklmnop1234";
pub(super) const JSON: &str = "Content-Type: application/json";

/// `target` as a guest asks it (task 0840): each stored session id of `ids` becomes the id that a
/// guest has for it. A longer id stands before one that is a part of it.
pub(super) fn guest_target(target: &str, ids: &[(&str, &str)]) -> String {
    ids.iter().fold(target.to_string(), |t, (stored, shown)| t.replace(stored, shown))
}

pub(super) fn meta_at(id: &str, point: Option<&str>, started: chrono::DateTime<chrono::Utc>) -> SessionMeta {
    SessionMeta {
        v: 1,
        session: id.into(),
        started,
        host: "h".into(),
        version: "0".into(),
        point: point.map(Into::into),
        label: None,
        note: None,
        config: serde_json::json!({}),
        host_id: None,
        tz_offset_s: None,
        clock_synced: None,
        network: None,
        targets: Vec::new(),
        signals: None,
        adapters: Vec::new(),
    }
}

pub(super) type Counter = Arc<std::sync::atomic::AtomicUsize>;

/// Server with optional token and a fake run loop that answers every switch with `new-<n>-<point>`.
pub(super) async fn start_control(site: Option<Arc<Site>>, token: Option<&str>) -> (SocketAddr, tempfile::TempDir, Counter) {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    live.update(|s| s.session = Some(meta_at("cur", Some("B1/F2/R3"), chrono::Utc::now())));
    let (ctl, mut rx) = crate::control::channel();
    let count: Counter = Arc::default();
    let c2 = count.clone();
    tokio::spawn(async move {
        while let Some(crate::control::Command::StartSession { req, reply }) = rx.recv().await {
            let n = c2.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let _ = reply.send(Ok(format!("new-{n}-{}", req.point.unwrap_or_default().replace(['/', ' '], "_"))));
        }
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (dd, tok) = (d.path().to_path_buf(), token.map(str::to_string));
    tokio::spawn(serve_on(listener, live, dd, site, tok, Some(ctl), std::future::pending()));
    (addr, d, count)
}

pub(super) fn status_and_body(text: &str) -> (u16, String) {
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    (head.split(' ').nth(1).unwrap().parse().unwrap(), body.to_string())
}

pub(super) async fn post(addr: SocketAddr, path: &str, headers: &[&str], body: &str) -> (u16, String) {
    let mut req = format!("POST {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
    for h in headers {
        req.push_str(h);
        req.push_str("\r\n");
    }
    req.push_str("\r\n");
    req.push_str(body);
    status_and_body(&raw(addr, &req).await)
}

pub(super) async fn get_auth(addr: SocketAddr, path: &str) -> (u16, String) {
    status_and_body(&raw(addr, &format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\n{AUTH}\r\nConnection: close\r\n\r\n")).await)
}

pub(super) fn example_site() -> Arc<Site> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/site.toml");
    Arc::new(Site::load(&path).unwrap())
}

pub(super) fn switches(c: &Counter) -> usize {
    c.load(std::sync::atomic::Ordering::SeqCst)
}

// ---------- connections from more than one address (task 0501) ----------

/// A connection to `addr` from the loopback address `src` (Linux answers on all of 127.0.0.0/8).
pub(super) async fn connect_from(src: std::net::Ipv4Addr, addr: SocketAddr) -> TcpStream {
    let s = tokio::net::TcpSocket::new_v4().unwrap();
    s.bind(SocketAddr::new(src.into(), 0)).unwrap();
    s.connect(addr).await.unwrap()
}

/// The status of `GET path` from `src`; None when the server closed the connection with no answer.
pub(super) async fn status_from(src: std::net::Ipv4Addr, addr: SocketAddr, path: &str) -> Option<u16> {
    let mut s = connect_from(src, addr).await;
    let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.ok()?;
    let mut buf = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut buf)).await.ok()?.ok()?;
    let text = String::from_utf8_lossy(&buf);
    text.split(' ').nth(1)?.parse().ok()
}

/// A connection from `src` that sends a full `POST path` header with `Content-Length: 100` and
/// then 1 byte of the body: the rest never comes. A connection the server closed at once is
/// returned too (its writes may fail).
pub(super) async fn slow_body(src: std::net::Ipv4Addr, addr: SocketAddr, path: &str, headers: &[&str]) -> TcpStream {
    let mut s = connect_from(src, addr).await;
    let mut req = format!("POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Length: 100\r\n");
    for h in headers {
        req.push_str(h);
        req.push_str("\r\n");
    }
    req.push_str("\r\nt");
    let _ = s.write_all(req.as_bytes()).await;
    s
}
