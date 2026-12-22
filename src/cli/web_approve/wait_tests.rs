//! Task 0596: the commands and the real web server while another program on this computer, or a client
//! of a proxy on it, sends wrong tokens from 127.0.0.1.

use super::test_util::{TOKEN, good, host, web};
use super::*;
use crate::cli::{web_approve, web_guests, web_open};
use std::io::Read as _;

/// The status of `GET /api/status` with `token` as Bearer, from 127.0.0.1.
fn status(port: u16, token: &str) -> u16 {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut s = TcpStream::connect(addr).unwrap();
    assert_eq!(s.local_addr().unwrap().ip(), Ipv4Addr::LOCALHOST);
    s.write_all(request("GET", "/api/status", addr, token, None).as_bytes()).unwrap();
    let mut text = String::new();
    s.read_to_string(&mut text).unwrap();
    text.split(' ').nth(1).unwrap().parse().unwrap()
}

/// The web server of the service on a free port of `ip`, with its key file in `dir`; it listens.
async fn start(ip: &str, dir: &Path) -> SocketAddr {
    let free = std::net::TcpListener::bind((ip, 0)).unwrap().local_addr().unwrap();
    let opts = lw_web::WebRouterOpts { guests: Some(crate::cli::wire::guests_store(dir)), ..Default::default() };
    let (dir, never) = (dir.to_path_buf(), std::future::pending());
    tokio::spawn(lw_web::serve_with_router(free, Default::default(), dir, None, Some(TOKEN.into()), None, opts, never));
    let up = async {
        while tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, free.port())).await.is_err() {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), up).await.unwrap();
    free
}

#[tokio::test(flavor = "multi_thread")]
async fn the_commands_work_while_wrong_tokens_come_from_this_computer() {
    type Command = fn(&Web, &Host, &mut Vec<u8>, &mut Vec<u8>) -> bool;
    let rows: [(Command, &str); 4] = [
        (|w, h, o, e| web_open::run(w, h, o, e), "/open?code="),
        (|w, h, o, e| web_approve::run(w, None, h, o, e), "No browser waits for approval"),
        (|w, h, o, e| web_guests::list(w, web_guests::Show::All, h, o, e), "No device has its own sign-in yet"),
        (|w, h, o, e| web_guests::revoke(w, &web_guests::Revoke::All, h, o, e), "Revoked every device"),
    ];
    for ip in ["127.0.0.1", "0.0.0.0", "::"] {
        let dir = tempfile::tempdir().unwrap();
        let listen = start(ip, dir.path()).await;
        tokio::task::block_in_place(|| {
            for i in 0..10 {
                assert_eq!(status(listen.port(), &format!("wrong-token-{i:02}-0123456789")), 401, "{ip}: guess {i}");
            }
            assert_eq!(status(listen.port(), TOKEN), 429, "{ip}: 127.0.0.1 does not wait");
            for (command, want) in rows {
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let ok = command(&web(listen), &host(good), &mut out, &mut err);
                let (out, err) = (String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap());
                assert!(ok && out.contains(want), "{ip}, {want}: {out} {err}");
            }
            assert_eq!(status(listen.port(), TOKEN), 429, "{ip}: a command ended the wait of 127.0.0.1");
        });
    }
}
