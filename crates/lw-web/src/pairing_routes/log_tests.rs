//! The journal lines of the web server at INFO or above hold no pairing code (task 0546), no peer
//! address and no listen address (task 0552), and no data directory (task 0560): the repository is public and a bug report holds the
//! journal. Addresses are documentation ranges.

use crate::pairing_route_tests::{new_code, pair, req};
use crate::test_util::{AUTH, JSON, TOK};
use crate::*;
#[path = "../../../lw-run/src/log/capture.rs"]
mod capture;
pub(crate) use capture::capture;

/// Task 0568: 4 characters are enough to approve, so they are in no line at any level.
#[tokio::test]
async fn a_match_an_approval_and_a_reject_log_no_part_of_the_code() {
    let addr = crate::test_keys::serve_keys(Live::new(), Some(TOK), WebRouterOpts::default()).await;
    let (lines, _g) = capture();
    let (code, _wait) = new_code(addr, "/signin", &[]).await;
    let (c, _, b) = req(addr, "POST", "/api/pair/match", &[AUTH, JSON], &format!(r#"{{"code":"{code}"}}"#)).await;
    assert_eq!(c, 200, "{b}");
    let id = crate::test_util::json(&b)["id"].as_str().unwrap().to_string();
    let bodies = [("approve", format!(r#"{{"code":"{code}","kind":"full"}}"#)), ("reject", format!(r#"{{"id":"{id}"}}"#))];
    for (what, body) in bodies {
        let (c, _, b) = req(addr, "POST", &format!("/api/pair/{what}"), &[AUTH, JSON], &body).await;
        assert_eq!(c, 200, "{what}: {b}");
    }
    let shown = lines.visible();
    assert!(shown.iter().any(|t| t.contains("approved")) && shown.iter().any(|t| t.contains("rejected")), "{shown:?}");
    for (level, t) in lines.lines() {
        assert!(!t.contains(&code[..4]), "the start of the code in a {level} line: {t:?}");
    }
}

/// The code of a sign-in link is in no line, not even at DEBUG or TRACE: made, wrong, used, used again.
#[tokio::test]
async fn a_sign_in_link_logs_no_code() {
    let addr = crate::test_keys::serve_keys(Live::new(), Some(TOK), WebRouterOpts::default()).await;
    let (lines, _g) = capture();
    let (c, _, b) = req(addr, "POST", "/api/host/link", &[AUTH, JSON], "{}").await;
    assert_eq!(c, 200, "{b}");
    let code = crate::test_util::json(&b)["code"].as_str().unwrap().to_string();
    for (sent, want) in [("abcdefghijklmnopqrstuvwxyz", 403), (code.as_str(), 303), (code.as_str(), 403)] {
        assert_eq!(req(addr, "GET", &format!("/open?code={sent}"), &[], "").await.0, want);
    }
    assert_eq!(lines.visible().iter().filter(|t| t.contains("link")).count(), 2, "made and used: {:?}", lines.visible());
    for (level, t) in lines.lines() {
        assert!(!t.contains(&code[..4]), "the start of the code in a {level} line: {t:?}");
    }
}

/// Hard cases: an IPv4 peer and an IPv4-mapped IPv6 peer reach the limit; the WARN line stays.
#[test]
fn a_peer_with_too_many_wrong_tokens_is_not_named_at_info_or_above() {
    let g = crate::token_guard::TokenGuard::new();
    let (lines, _g) = capture();
    for peer in ["192.0.2.77", "::ffff:198.51.100.77"] {
        let ip: std::net::IpAddr = peer.parse().unwrap();
        for n in 0..crate::limits::WRONG_TOKEN_MAX {
            let _ = g.check(ip, Some(format!("wrong-{n}").as_bytes()));
        }
    }
    let shown = lines.visible();
    assert_eq!(shown.iter().filter(|t| t.contains("wrong tokens")).count(), 2, "{shown:?}");
    for t in &shown {
        assert!(!t.contains("192.0.2") && !t.contains("198.51.100"), "a peer address in a line at INFO or above: {t:?}");
    }
}

/// Hard cases: a loopback listener (the INFO line) and a listener on every address with no token
/// (the INFO line and the WARN line). The port stays in the INFO line.
#[tokio::test]
async fn the_listen_address_is_not_in_a_line_at_info_or_above() {
    for (bind, warns) in [("127.0.0.1:0", 0), ("0.0.0.0:0", 1)] {
        let listener = TcpListener::bind(bind).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (lines, _g) = capture();
        let serve = serve_on_with_opts(
            listener,
            Live::new(),
            PathBuf::from("/nonexistent"),
            None,
            None,
            None,
            WebRouterOpts::default(),
            std::future::ready(()),
        );
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), serve).await;
        let shown = lines.visible();
        assert!(shown.iter().any(|t| t.contains("UI on port") && t.contains(&addr.port().to_string())), "{bind}: {shown:?}");
        assert_eq!(shown.iter().filter(|t| t.contains("without a token")).count(), warns, "{bind}: {shown:?}");
        for t in &shown {
            assert!(!t.contains(&addr.ip().to_string()), "{bind}: the listen address in a line at INFO or above: {t:?}");
        }
    }
}

/// Task 0560: the guests file cannot be written (a directory has the name of its temporary file).
/// The line names the file, not the data directory. Rows: an absolute and a relative data directory.
#[tokio::test]
async fn a_view_only_approval_that_was_not_claimed_logs_no_data_directory() {
    let d = tempfile::tempdir().unwrap();
    let absolute = d.path().join("lw-anna");
    std::fs::create_dir(&absolute).unwrap();
    let up: PathBuf = std::env::current_dir().unwrap().components().skip(1).map(|_| "..").collect();
    let relative = up.join(absolute.strip_prefix("/").unwrap());
    std::fs::create_dir(absolute.join(".web-guests.toml.new")).unwrap();
    for data_dir in [absolute, relative] {
        assert!(data_dir.is_dir(), "{}", data_dir.display());
        let (addr, _) = crate::guest_tests::start(&data_dir, false).await;
        let (code, wait) = new_code(addr, "/signin", &[]).await;
        let (c, _, b) =
            req(addr, "POST", "/api/pair/approve", &[AUTH, JSON], &format!(r#"{{"code":"{code}","kind":"view","name":"guest-a"}}"#)).await;
        assert_eq!(c, 200, "{b}");
        let (lines, _g) = capture();
        let (c, _, _) = req(addr, "GET", "/signin/pair/done", &[&pair(&wait)], "").await;
        assert_eq!(c, 200, "the sign-in page again");
        let shown: Vec<_> = lines.visible().into_iter().filter(|t| t.contains("was not claimed")).collect();
        assert_eq!(shown.len(), 1, "{:?}", lines.visible());
        assert!(
            shown[0].contains("cannot write <dir>/web-guests.toml: ") || shown[0].contains("cannot write web-guests.toml: "),
            "{shown:?}"
        );
        for t in lines.visible() {
            assert!(!t.contains("lw-anna") && !t.contains(&d.path().display().to_string()), "a data directory at INFO or above: {t:?}");
        }
    }
}
