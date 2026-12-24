//! Task 0642: which ends of a download have the counters of the kernel, and that the rest of the
//! result does not depend on them.

use super::*;
use tokio::net::TcpListener;

const SIZE: usize = 200_000;

/// One answer for each path. `/limit` sends two bytes and then nothing, `/reset` two bytes and a reset.
async fn serve(mut s: TcpStream) {
    let mut req = [0u8; 1024];
    let n = s.read(&mut req).await.unwrap();
    let req = String::from_utf8_lossy(&req[..n]).into_owned();
    let path = req.split(' ').nth(1).unwrap_or_default();
    let two_of_many = "HTTP/1.1 200 OK\r\nContent-Length: 999999\r\n\r\nab";
    match path {
        "/all" => {
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {SIZE}\r\n\r\n");
            s.write_all(head.as_bytes()).await.unwrap();
            // The client can stop before the last byte.
            let _ = s.write_all(&vec![b'x'; SIZE]).await;
        }
        "/limit" => {
            s.write_all(two_of_many.as_bytes()).await.unwrap();
            // Until the client closes.
            let _ = s.read(&mut [0u8; 1]).await;
        }
        "/reset" => {
            s.write_all(two_of_many.as_bytes()).await.unwrap();
            s.set_zero_linger().unwrap();
        }
        "/cut" => s.write_all(two_of_many.as_bytes()).await.unwrap(),
        _ => s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").await.unwrap(),
    }
}

async fn get(url: String) -> SpeedResult {
    let opts = Opts { max_bytes: u64::MAX, timeout: Duration::from_secs(10), duration: Duration::from_millis(300), warmup: Duration::ZERO };
    download("lo", &[url], &opts).await
}

#[tokio::test]
async fn each_download_with_a_body_has_the_counters_of_its_connection() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            tokio::spawn(serve(s));
        }
    });
    let rows = [
        ("/all", SIZE as u64, false, true),
        ("/limit", 2, false, true),
        ("/reset", 2, true, true),
        ("/cut", 2, true, true),
        ("/none", 0, true, false),
    ];
    for (path, bytes, failed, body) in rows {
        let r = get(format!("http://{addr}{path}")).await;
        assert_eq!((r.bytes, r.err.is_some()), (bytes, failed), "{path}: {r:?}");
        assert_eq!(r.tcp.is_some(), body && cfg!(target_os = "linux"), "{path}: only Linux reads them: {r:?}");
        if let Some(tcp) = r.tcp {
            assert!(tcp.segments_in > 0 && tcp.segments_in >= tcp.out_of_order && tcp.pmtu > 0, "{path}: {tcp:?}");
        }
    }
    // A closed port: no open socket, so no counters, and the error is as before.
    let closed = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap();
    let r = get(format!("http://{closed}/all")).await;
    assert_eq!((r.err.as_deref(), r.tcp), (Some("refused"), None));
}
