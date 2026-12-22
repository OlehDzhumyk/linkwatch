//! Task 0520: the test push against a fake webhook on 127.0.0.1. Fixture values only.

use super::*;
use crate::config::AlertLang;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const TOKEN: &str = "tok-fixture-4711";
const TOPIC: &str = "topic-fixture-secret";

/// A fake webhook: answers `status` to each request (or never, for `None`) and keeps each request.
struct Fake {
    port: u16,
    seen: Arc<Mutex<Vec<String>>>,
}

/// A listener on a free local port.
async fn bind() -> (TcpListener, u16) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0").await else { panic!("no local port") };
    let Ok(addr) = listener.local_addr() else { panic!("no local address") };
    (listener, addr.port())
}

async fn fake(status: Option<u16>) -> Fake {
    let (listener, port) = bind().await;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let keep = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { return };
            let keep = keep.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let mut got = 0;
                while got < buf.len() {
                    let Ok(n) = sock.read(&mut buf[got..]).await else { return };
                    got += n;
                    let text = String::from_utf8_lossy(&buf[..got]).to_string();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let want = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|v| v.parse().ok()).unwrap_or(0);
                    if body.len() >= want {
                        break;
                    }
                }
                if let Ok(mut all) = keep.lock() {
                    all.push(String::from_utf8_lossy(&buf[..got]).to_string());
                }
                match status {
                    Some(s) => {
                        let _ =
                            sock.write_all(format!("HTTP/1.1 {s} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await;
                    }
                    // Hold the connection open with no answer: the client must time out.
                    None => std::future::pending::<()>().await,
                }
            });
        }
    });
    Fake { port, seen }
}

fn cfg(port: u16) -> Config {
    let mut c = Config::default();
    c.alerts.enabled = true;
    c.alerts.webhook_url = Some(format!("http://127.0.0.1:{port}/{TOPIC}"));
    c.alerts.bearer_token = Some(TOKEN.into());
    c
}

#[tokio::test]
async fn a_200_answer_is_sent_with_the_token_and_one_push() {
    let f = fake(Some(200)).await;
    assert_eq!(alert_test(&cfg(f.port)).await, Ok(200));
    let seen = f.seen.lock().unwrap();
    assert_eq!(seen.len(), 1, "one test push, no more");
    assert!(seen[0].starts_with(&format!("POST /{TOPIC} ")), "the push goes to the configured topic");
    assert!(seen[0].contains(&format!("Authorization: Bearer {TOKEN}")), "the configured token is sent");
}

#[tokio::test]
async fn a_401_answer_is_a_failure_that_names_the_status_and_hides_url_and_token() {
    let f = fake(Some(401)).await;
    let err = alert_test(&cfg(f.port)).await.expect_err("401 must not be sent");
    assert!(err.contains("401"), "the status is named: {err}");
    for secret in [TOKEN, TOPIC, "127.0.0.1"] {
        assert!(!err.contains(secret), "the text shows no URL part and no token");
    }
}

#[tokio::test]
async fn the_language_of_alerts_picks_the_text() {
    let en = fake(Some(200)).await;
    alert_test(&cfg(en.port)).await.unwrap();
    let uk = fake(Some(200)).await;
    let mut c = cfg(uk.port);
    c.alerts.lang = AlertLang::Uk;
    alert_test(&c).await.unwrap();
    let body = |f: &Fake| f.seen.lock().unwrap()[0].split_once("\r\n\r\n").unwrap().1.to_string();
    assert!(!body(&en).chars().any(|c| ('а'..='я').contains(&c)), "English text has no Cyrillic: {}", body(&en));
    assert!(body(&uk).chars().any(|c| ('а'..='я').contains(&c)), "Ukrainian text has Cyrillic: {}", body(&uk));
}

#[tokio::test]
async fn alerts_off_sends_no_push_and_says_so() {
    let f = fake(Some(200)).await;
    let mut c = cfg(f.port);
    c.alerts.enabled = false;
    let err = alert_test(&c).await.expect_err("alerts are off");
    // A connect attempt would end in a send error or a timeout, not in this text.
    assert!(err.contains("enabled"), "the text names the setting: {err}");
    assert!(f.seen.lock().unwrap().is_empty(), "no connection, no push");
}

#[tokio::test]
async fn enabled_with_no_url_fails_without_a_push() {
    let mut c = Config::default();
    c.alerts.enabled = true;
    assert!(alert_test(&c).await.expect_err("no URL").contains("webhook_url"));
    c.alerts.webhook_url = Some("  ".into());
    assert!(alert_test(&c).await.is_err());
}

#[tokio::test]
async fn a_server_that_never_answers_ends_in_a_timeout_failure() {
    let f = fake(None).await;
    let err = alert_test(&cfg(f.port)).await.expect_err("no answer");
    assert!(err.contains("timed out"), "{err}");
}

#[tokio::test]
async fn a_refused_connection_is_a_failure_without_the_secrets() {
    let (closed, port) = bind().await;
    drop(closed);
    let err = alert_test(&cfg(port)).await.expect_err("nobody listens");
    for secret in [TOKEN, TOPIC] {
        assert!(!err.contains(secret), "{err}");
    }
}

#[test]
fn the_scrub_removes_the_url_and_the_token_from_any_text() {
    let c = cfg(1234);
    let url = c.alerts.webhook_url.clone().unwrap();
    let text = scrub(&format!("error for {url} with {TOKEN} and /{TOPIC}"), &c.alerts);
    for secret in [TOKEN, TOPIC, "127.0.0.1"] {
        assert!(!text.contains(secret), "{text}");
    }
}

/// A webhook with no topic has the path `/`: it holds no secret, and the text stays readable.
#[test]
fn the_scrub_keeps_the_slashes_of_a_text_when_the_webhook_has_no_path() {
    let mut c = cfg(1234);
    for url in ["http://192.0.2.7:1234", "http://192.0.2.7:1234/"] {
        c.alerts.webhook_url = Some(url.into());
        let text = scrub(&format!("HTTP/1.1 answer 404 from {url}, read/write with {TOKEN}"), &c.alerts);
        assert_eq!(text, "HTTP/1.1 answer 404 from <webhook>, read/write with <token>", "{url}");
    }
}
