//! Task 0546: an approval of a pairing code leaves no part of the code in a journal line at INFO
//! or above (the repository is public and a bug report holds the journal).

use crate::pairing_route_tests::{new_code, req};
use crate::test_util::{AUTH, JSON, TOK};
use crate::*;
#[path = "../../../lw-run/src/log/capture.rs"]
mod capture;
use capture::capture;

#[tokio::test]
async fn an_approval_logs_no_part_of_the_code_at_info_or_above() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let d = PathBuf::from("/nonexistent");
    let opts = WebRouterOpts::default();
    tokio::spawn(serve_on_with_opts(listener, Live::new(), d, None, Some(TOK.into()), None, opts, std::future::pending()));
    let (code, _wait) = new_code(addr, "/signin", &[]).await;
    let (lines, _g) = capture();
    let (c, _, b) = req(addr, "POST", "/api/pair/approve", &[AUTH, JSON], &format!(r#"{{"code":"{code}","kind":"full"}}"#)).await;
    assert_eq!(c, 200, "{b}");
    let head = &code[..4];
    for t in lines.visible() {
        assert!(!t.contains(head), "the start of the code in a line at INFO or above: {t:?}");
    }
}
