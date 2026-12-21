//! Task 0546: an approval of a pairing code leaves no part of the code in a journal line at INFO
//! or above (the repository is public and a bug report holds the journal).

use crate::pairing_route_tests::{new_code, req};
use crate::test_util::{AUTH, JSON, TOK};
use crate::*;
use std::fmt::{Debug, Write as _};
use std::sync::{Arc, Mutex, OnceLock};
use tracing::field::{Field, Visit};
use tracing::{Level, span};

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<(Level, String)>>>);

struct Text(String);
impl Visit for Text {
    fn record_debug(&mut self, f: &Field, v: &dyn Debug) {
        let _ = write!(self.0, "{}={v:?} ", f.name());
    }
}

impl tracing::Subscriber for Lines {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn event(&self, e: &tracing::Event<'_>) {
        let mut t = Text(String::new());
        e.record(&mut t);
        self.0.lock().unwrap_or_else(|x| x.into_inner()).push((*e.metadata().level(), t.0));
    }
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

/// The lines of this thread while the guard lives (witnesses: see `lw-run` `tests/log_capture.rs`).
fn capture() -> (Lines, tracing::subscriber::DefaultGuard) {
    static WITNESSES: OnceLock<[tracing::Dispatch; 2]> = OnceLock::new();
    WITNESSES.get_or_init(|| std::array::from_fn(|_| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default())));
    let lines = Lines::default();
    let guard = tracing::subscriber::set_default(lines.clone());
    (lines, guard)
}

#[tokio::test]
async fn an_approval_logs_the_start_of_the_code_at_debug_only() {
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
    let all = lines.0.lock().unwrap().clone();
    for (l, t) in all.iter().filter(|(l, _)| *l <= Level::INFO) {
        assert!(!t.contains(head), "the start of the code in a {l} line: {t:?}");
    }
    assert!(all.iter().any(|(l, t)| *l == Level::DEBUG && t.contains(head)), "no DEBUG line with the code start: {all:?}");
}
