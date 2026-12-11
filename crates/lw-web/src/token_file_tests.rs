//! The token from the token file (task 0440, docs/design/web-token.md §2.8, §2.9; state table in
//! `tasks/0440-*.md`): a new token works without a restart, a bad or missing file never opens the UI.
//! Each test reads a token file that the test user owns: only the test switch of the owner rule
//! (`credentials::trust_test_dir`) lets it pass, and it exists only with debug assertions (task 0512).
#![cfg(debug_assertions)]

use super::test_util::{raw, status_and_body};
use super::*;
use lw_config::credentials::{self, FileToken, Secret};
use std::path::Path;

const OLD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa";
const NEW: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbb";
const CREATED: &str = "2026-12-08T10:00:00Z";

/// The reader of the binary (`src/cli/wire.rs`) in short.
fn read(path: &Path) -> TokenRead {
    match credentials::read(path) {
        FileToken::Missing => TokenRead::Missing,
        FileToken::Good(s) => TokenRead::Good(s.expose().to_string()),
        FileToken::Bad(m) | FileToken::NoAccess(m) => TokenRead::Bad(m),
    }
}

fn write(path: &Path, secret: &str) {
    credentials::write_atomic(path, &credentials::render(&Secret::new(secret.into()), CREATED), None).unwrap();
}

/// A server without a config token that reads `path` on every request (recheck interval 0).
async fn start_file(path: &Path) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let file = TokenFile { path: path.to_path_buf(), recheck: Duration::ZERO, read, open_if_missing: true };
    let opts = WebRouterOpts { token_file: Some(file), ..Default::default() };
    let d = PathBuf::from("/nonexistent");
    tokio::spawn(serve_on_with_opts(listener, Live::new(), d, None, None, None, opts, std::future::pending()));
    addr
}

async fn get(addr: SocketAddr, target: &str, cookie: Option<&str>) -> (u16, String) {
    let c = cookie.map_or(String::new(), |t| format!("Cookie: linkwatch_token={t}\r\n"));
    status_and_body(&raw(addr, &format!("GET {target} HTTP/1.1\r\nHost: {addr}\r\n{c}Connection: close\r\n\r\n")).await)
}

#[tokio::test]
async fn a_replaced_file_token_works_at_once_and_the_old_cookie_is_told_so() {
    let dir = tempfile::tempdir().unwrap();
    credentials::trust_test_dir(dir.path());
    let path = dir.path().join("web-credentials.toml");
    write(&path, OLD);
    let addr = start_file(&path).await;
    assert_eq!(get(addr, "/api/status", None).await.0, 401);
    assert_eq!(get(addr, "/api/status", Some(OLD)).await.0, 200);

    write(&path, NEW);
    let (code, page) = get(addr, "/", Some(OLD)).await;
    assert_eq!(code, 401);
    assert!(page.contains("no longer works"), "{page}");
    assert_eq!(get(addr, "/api/status", Some(OLD)).await.0, 401);
    assert_eq!(get(addr, "/api/status", Some(NEW)).await.0, 200);

    // A bad file after a good one keeps the last good token.
    std::fs::write(&path, format!("version = 2\n[[credential]]\nsecret = \"{OLD}\"\n")).unwrap();
    assert_eq!(get(addr, "/api/status", Some(NEW)).await.0, 200);
    assert_eq!(get(addr, "/api/status", Some(OLD)).await.0, 401);
    // A deleted file keeps it too: never open.
    std::fs::remove_file(&path).unwrap();
    assert_eq!(get(addr, "/api/status", Some(NEW)).await.0, 200);
    assert_eq!(get(addr, "/api/status", None).await.0, 401);
}

#[tokio::test]
async fn a_bad_file_at_start_shows_only_the_sign_in_page() {
    let dir = tempfile::tempdir().unwrap();
    credentials::trust_test_dir(dir.path());
    let path = dir.path().join("web-credentials.toml");
    let rows = [
        (
            "later version",
            format!("version = 2\n[[credential]]\nname = \"owner\"\nkind = \"owner\"\nsecret = \"{OLD}\"\ncreated = \"{CREATED}\"\n"),
        ),
        ("not TOML", "version = 1\n[[credential\n".to_string()),
    ];
    for (case, text) in rows {
        std::fs::write(&path, text).unwrap();
        let addr = start_file(&path).await;
        for cookie in [None, Some(""), Some(OLD)] {
            assert_ne!(get(addr, "/api/status", cookie).await.0, 200, "{case}, cookie {cookie:?}");
        }
        let (code, page) = get(addr, "/", None).await;
        assert_eq!(code, 401, "{case}");
        assert!(page.contains(r#"type="password""#), "{case}: {page}");
        let (code, _) = get(addr, &format!("/api/status?token={OLD}"), None).await;
        assert_eq!(code, 401, "{case}");
        // The page says the file on the device is bad and how to see why (review f2); it never
        // blames the token in the URL or the saved cookie.
        for (target, cookie) in [("/", None), (&*format!("/?token={OLD}"), None), ("/", Some(OLD)), ("/signin", None)] {
            let (_, page) = get(addr, target, cookie).await;
            assert!(page.contains("sudo linkwatch check"), "{case} {target}: {page}");
            for blame in ["This token is wrong", "no longer works"] {
                assert!(!page.contains(blame), "{case} {target}: {blame}");
            }
        }
    }
}

#[tokio::test]
async fn a_file_that_appears_after_start_turns_the_token_on() {
    let dir = tempfile::tempdir().unwrap();
    credentials::trust_test_dir(dir.path());
    let path = dir.path().join("web-credentials.toml");
    let addr = start_file(&path).await;
    // No file and no config token: as today (open; the listener is local by default).
    assert_eq!(get(addr, "/api/status", None).await.0, 200);
    write(&path, NEW);
    assert_eq!(get(addr, "/api/status", None).await.0, 401);
    assert_eq!(get(addr, "/api/status", Some(NEW)).await.0, 200);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(get(addr, "/api/status", None).await.0, 401, "a deleted file never opens the UI again");
}

#[tokio::test]
async fn an_open_live_stream_ends_soon_after_a_token_change() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let dir = tempfile::tempdir().unwrap();
    credentials::trust_test_dir(dir.path());
    let path = dir.path().join("web-credentials.toml");
    write(&path, OLD);
    let addr = start_file(&path).await;
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    let req = format!("GET /api/live HTTP/1.1\r\nHost: {addr}\r\nCookie: linkwatch_token={OLD}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut head = vec![0u8; 512];
    let n = s.read(&mut head).await.unwrap();
    assert!(String::from_utf8_lossy(&head[..n]).starts_with("HTTP/1.1 200"), "{}", String::from_utf8_lossy(&head[..n]));

    // `sudo linkwatch web token --new`: every captured copy of the old token stops (spec §6),
    // also a live stream that was opened with it.
    write(&path, NEW);
    let ended = tokio::time::timeout(Duration::from_secs(2), async {
        let mut buf = [0u8; 1024];
        while s.read(&mut buf).await.unwrap_or(0) > 0 {}
    })
    .await;
    assert!(ended.is_ok(), "the live stream is still open 2 s after the token change");
}
