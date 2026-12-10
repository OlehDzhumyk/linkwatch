//! The web rows of docs/FAILURE-SCENARIOS.md: F2 (hostile SSID text) and F4 (many or slow live
//! clients). The server runs on a local socket of the test host.

use super::*;
use crate::live::IfaceLive;
use crate::test_util::{get, json, note_env, raw, start};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

/// An SSID that runs script when a page writes it as HTML.
const HOSTILE_SSID: &str = r#"<script>alert(1)</script><img src=x onerror="alert(2)">"#;

#[tokio::test]
async fn fs_f02_a_hostile_ssid_reaches_the_page_as_data_and_no_ui_module_writes_html() {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    live.update(|s| {
        let wifi =
            crate::model::WifiStation { iface: "wlan0".into(), connected: true, ssid: Some(HOSTILE_SSID.into()), ..Default::default() };
        s.ifaces.insert("wlan0".into(), IfaceLive { name: "wlan0".into(), wifi: Some(wifi), ..Default::default() });
    });
    let (addr, stop) = start(live, d.path().to_path_buf(), None).await;

    // The API gives the SSID as a JSON string, byte for byte.
    let r = raw(addr, "GET /api/status HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n").await;
    assert!(r.to_ascii_lowercase().contains("content-type: application/json"), "{r}");
    let v = json(r.split_once("\r\n\r\n").unwrap().1);
    assert_eq!(v["ifaces"]["wlan0"]["wifi"]["ssid"], HOSTILE_SSID);

    // The UI writes text with `textContent`: no module served has an HTML sink.
    for (name, _) in UI_MODULES {
        let (c, js_body) = get(addr, &format!("/js/{name}")).await;
        assert_eq!(c, 200, "{name}");
        // Each sink runs text as HTML or code (0152 r3 f2).
        let sinks = [
            "innerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "document.write",
            "eval(",
            "createContextualFragment",
            "setHTMLUnsafe",
            "srcdoc",
            "new Function(",
        ];
        for bad in sinks {
            assert!(!js_body.contains(bad), "{name} uses {bad}");
        }
    }

    // A script that gets into the page all the same cannot run inline.
    let r = raw(addr, "GET / HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n").await.to_ascii_lowercase();
    let csp = r.lines().find_map(|l| l.strip_prefix("content-security-policy: ")).unwrap_or_else(|| panic!("no CSP: {r}"));
    assert!(csp.contains("default-src 'self'") && !csp.contains("unsafe-inline"), "{csp}");
    let _ = stop.send(());
}

/// The live feed records sent in one round, so the fast client never falls behind the feed of 1024.
const ROUND: usize = 500;
/// Rounds: about 20 MB of records, more than the socket buffers of one connection on loopback.
const ROUNDS: usize = 40;
/// The receive buffer of the slow client: small, so the server write blocks also on a host with
/// large TCP buffers (tuned `tcp_rmem` of 16 MB), and the slow client must lag (0152 r3 f1).
const SLOW_RCVBUF: u32 = 4096;
const WAIT: Duration = Duration::from_secs(30);

/// A live (SSE) client after the response head. HTTP/1.0: the body is the event stream, not chunked.
async fn live_client(addr: SocketAddr) -> (u16, BufReader<TcpStream>) {
    live_client_on(TcpStream::connect(addr).await.unwrap()).await
}

/// [`live_client`] with a receive buffer of [`SLOW_RCVBUF`], set before `connect`.
async fn slow_live_client(addr: SocketAddr) -> (u16, BufReader<TcpStream>) {
    let sock = tokio::net::TcpSocket::new_v4().unwrap();
    sock.set_recv_buffer_size(SLOW_RCVBUF).unwrap();
    live_client_on(sock.connect(addr).await.unwrap()).await
}

/// The live request on `s` and the response head.
async fn live_client_on(mut s: TcpStream) -> (u16, BufReader<TcpStream>) {
    s.write_all(b"GET /api/live HTTP/1.0\r\nHost: t\r\n\r\n").await.unwrap();
    let mut r = BufReader::new(s);
    let mut status = String::new();
    tokio::time::timeout(WAIT, r.read_line(&mut status)).await.unwrap().unwrap();
    let code = status.split(' ').nth(1).unwrap_or_else(|| panic!("no status: {status:?}")).parse().unwrap();
    loop {
        let mut line = String::new();
        if tokio::time::timeout(WAIT, r.read_line(&mut line)).await.unwrap().unwrap() == 0 || line == "\r\n" {
            return (code, r);
        }
    }
}

/// Reads `client` up to the line that contains `mark`. Returns the number of `lagged` events seen.
async fn read_to(client: &mut BufReader<TcpStream>, mark: &str) -> usize {
    let mut lagged = 0;
    let mut line = String::new();
    loop {
        line.clear();
        let n = tokio::time::timeout(WAIT, client.read_line(&mut line)).await.unwrap_or_else(|_| panic!("no {mark}")).unwrap();
        assert!(n > 0, "the stream ended before {mark}");
        lagged += usize::from(line.trim_end() == "event: lagged");
        if line.contains(mark) {
            return lagged;
        }
    }
}

#[tokio::test]
async fn fs_f04_a_slow_live_client_skips_records_and_the_fast_client_keeps_its_feed() {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    let (addr, stop) = start(live.clone(), d.path().to_path_buf(), None).await;
    let (_, mut fast) = live_client(addr).await;
    // The slow client reads nothing until the end.
    let (_, mut slow) = slow_live_client(addr).await;
    let filler = "x".repeat(1000);
    let mut seq = 0;
    for round in 0..ROUNDS {
        for _ in 0..ROUND {
            seq += 1;
            // The monitor side: a send never waits for a client.
            live.feed.send(Arc::new(note_env(seq, &filler))).unwrap();
        }
        let mark = format!("mark-{round:03}-end");
        seq += 1;
        live.feed.send(Arc::new(note_env(seq, &mark))).unwrap();
        assert_eq!(read_to(&mut fast, &mark).await, 0, "the fast client fell behind in round {round}");
    }
    let last = format!("mark-{:03}-end", ROUNDS - 1);
    assert!(read_to(&mut slow, &last).await > 0, "the slow client got every record: it must skip and get `lagged`");
    let _ = stop.send(());
}

#[tokio::test]
async fn fs_f04_more_live_clients_than_the_limit_get_503_until_one_leaves() {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    let (addr, stop) = start(live.clone(), d.path().to_path_buf(), None).await;
    let mut open = Vec::new();
    for i in 0..MAX_SSE {
        let (code, c) = live_client(addr).await;
        assert_eq!(code, 200, "client {i}");
        open.push(c);
    }
    let (code, mut over) = live_client(addr).await;
    assert_eq!(code, 503, "one client over the limit");
    let mut body = String::new();
    tokio::time::timeout(WAIT, over.read_to_string(&mut body)).await.unwrap().unwrap();
    assert!(body.contains("too many live clients"), "{body}");

    // A client leaves; the server sees it at its next write, and the place is free again.
    drop(open.pop());
    let mut every = tokio::time::interval(Duration::from_millis(50));
    let free = async {
        loop {
            every.tick().await;
            live.feed.send(Arc::new(note_env(1, "wake"))).unwrap();
            if live_client(addr).await.0 == 200 {
                return;
            }
        }
    };
    tokio::time::timeout(WAIT, free).await.expect("the place of the client that left is not free");
    let _ = stop.send(());
}
