//! Task 0815: the log line of a failed speed test address names its position, not the address.

use crate::{Opts, download};
use std::time::Duration;
#[path = "../../lw-run/src/log/capture.rs"]
mod capture;
use capture::capture;

/// None of these addresses opens a connection.
#[tokio::test]
async fn a_failed_address_is_logged_by_its_position() {
    let urls = ["https://fake-1.example.com/fake", "ftp://fake-2.example.com/fake", "http://fake@fake-3.example.com/"].map(String::from);
    let limit = Duration::from_secs(1);
    let (lines, _g) = capture();
    let r = download("lo", &urls, &Opts { max_bytes: 1, timeout: limit, duration: limit, warmup: limit }).await;
    assert_eq!(r.err.as_deref(), Some("bad_url"));
    assert!(lines.visible().is_empty(), "a debug line only: {:?}", lines.visible());
    let ours: Vec<String> = lines.lines().into_iter().map(|(_, t)| t).filter(|t| t.contains("speed test url failed")).collect();
    let want = [("speed.urls[0]", "https_unsupported"), ("speed.urls[1]", "bad_url"), ("speed.urls[2]", "bad_url")];
    assert_eq!(ours.len(), want.len(), "{ours:?}");
    for (line, (place, err)) in ours.iter().zip(want) {
        assert!(line.contains(&format!("url={place} ")) && line.contains(err) && !line.contains("fake"), "want {place} {err}: {line}");
    }
}
