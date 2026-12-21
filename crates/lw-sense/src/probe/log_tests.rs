//! Task 0546: the ISP hop walk logs no address at INFO or above (the repository is public and a
//! bug report holds the journal). Addresses are documentation ranges.

use super::*;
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

/// The lines of this thread while the guard lives. The two witnesses keep tracing from caching
/// "no subscriber" for a line (same reason as `lw-run` `tests/log_capture.rs`, tasks 0466, 0469).
fn capture() -> (Lines, tracing::subscriber::DefaultGuard) {
    static WITNESSES: OnceLock<[tracing::Dispatch; 2]> = OnceLock::new();
    WITNESSES.get_or_init(|| std::array::from_fn(|_| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default())));
    let lines = Lines::default();
    let guard = tracing::subscriber::set_default(lines.clone());
    (lines, guard)
}

/// An IPv6 gateway has no hop walk: the warning is at WARN, its text holds no address, and the
/// address is only at DEBUG.
#[tokio::test]
async fn the_ipv6_gateway_is_logged_at_debug_only() {
    let (lines, _g) = capture();
    let gw: IpAddr = "2001:db8::1".parse().unwrap();
    assert_eq!(discover_isp_hop("lo", gw, Duration::from_millis(10)).await, None);
    let all = lines.0.lock().unwrap().clone();
    assert!(all.iter().any(|(l, t)| *l == Level::WARN && t.contains("IPv6")), "{all:?}");
    for (l, t) in all.iter().filter(|(l, _)| *l <= Level::INFO) {
        assert!(!t.contains("2001:db8"), "address in a {l} line: {t:?}");
    }
    assert!(all.iter().any(|(l, t)| *l == Level::DEBUG && t.contains("2001:db8::1")), "{all:?}");
}
