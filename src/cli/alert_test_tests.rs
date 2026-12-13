//! Task 0520: the printed line and the exit code, also against a fake webhook that answers 401.

use super::render;
use lw_config::Config;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[test]
fn the_line_is_sent_or_failed_and_the_exit_follows() {
    let rows: [(Result<u16, String>, &str, bool); 3] = [
        (Ok(200), "sent: 200", true),
        (Ok(204), "sent: 204", true),
        (Err("webhook returned HTTP 401".into()), "failed: webhook returned HTTP 401", false),
    ];
    for (result, line, ok) in rows {
        assert_eq!(render(result.clone()), (line.to_string(), ok), "{result:?}");
    }
}

async fn answer_with(status: u16) -> u16 {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0").await else { panic!("no local port") };
    let Ok(addr) = listener.local_addr() else { panic!("no local address") };
    let port = addr.port();
    tokio::spawn(async move {
        let Ok((mut sock, _)) = listener.accept().await else { return };
        let mut buf = vec![0u8; 8192];
        let _ = sock.read(&mut buf).await;
        let _ = sock.write_all(format!("HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await;
    });
    port
}

async fn line_for(status: u16) -> (String, bool) {
    let port = answer_with(status).await;
    let mut cfg = Config::default();
    cfg.alerts.enabled = true;
    cfg.alerts.webhook_url = Some(format!("http://127.0.0.1:{port}/topic-fixture"));
    render(lw_run::alert_test(&cfg).await)
}

#[tokio::test]
async fn a_200_webhook_prints_sent_and_exits_zero() {
    assert_eq!(line_for(200).await, ("sent: 200".to_string(), true));
}

#[tokio::test]
async fn a_401_webhook_prints_failed_never_sent_and_exits_non_zero() {
    let (line, ok) = line_for(401).await;
    assert!(line.starts_with("failed: ") && line.contains("401"), "{line}");
    assert!(!line.contains("sent"), "a refused push must never read as sent: {line}");
    assert!(!ok, "a failed push exits non-zero");
    assert!(!line.contains("topic-fixture"), "no URL path in the line: {line}");
}
