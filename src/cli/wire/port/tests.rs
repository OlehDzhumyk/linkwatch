//! The tries for the port of the web UI, with a clock that jumps over the pauses and results that the
//! test chooses.

use super::*;
use crate::cli::test_log::Log;
use lw_run::SurfaceStart;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

/// What one try gives; None is a free port.
type Try = Option<ErrorKind>;

async fn result_of(t: Try) -> io::Result<TcpListener> {
    match t {
        None => TcpListener::bind("127.0.0.1:0").await,
        Some(kind) => Err(io::Error::new(kind, "test cause")),
    }
}

/// Task 0849 f2: "ready" waits for the first try, and for nothing after it.
#[tokio::test(start_paused = true)]
async fn the_start_is_over_directly_after_the_first_try() {
    for first in [None, Some(ErrorKind::AddrInUse), Some(ErrorKind::PermissionDenied)] {
        let (starting, start) = SurfaceStart::begin();
        let (_stop, stop) = watch::channel(false);
        let (bound, mut gate) = oneshot::channel::<Try>();
        let open = move || {
            let gate = std::mem::replace(&mut gate, oneshot::channel().1);
            // The later tries of a busy port: the gate of the test is used, so they stay busy.
            async move { result_of(gate.await.unwrap_or(Some(ErrorKind::AddrInUse))).await }
        };
        let server = tokio::spawn(async move {
            let _listener = listen(open, starting, stop).await;
            std::future::pending::<()>().await // the server runs on
        });
        assert!(timeout(Duration::from_secs(1), start.over()).await.is_err(), "{first:?}: over before the port was tried");
        bound.send(first).unwrap();
        assert!(timeout(Duration::from_millis(100), start.over()).await.is_ok(), "{first:?}: the start waits for more than the first try");
        server.abort();
    }
}

/// Runs the tries with the results `plan`: the listener, and the log. Each try is told on `tried`.
async fn run(plan: &[Try], tried: mpsc::UnboundedSender<()>) -> (Option<TcpListener>, Log) {
    let log = Log::default();
    let _capture = log.capture();
    let (starting, _start) = SurfaceStart::begin();
    let (_stop, stop) = watch::channel(false);
    let mut rest = plan.iter();
    let open = || {
        tried.send(()).unwrap();
        result_of(*rest.next().expect("a try after the last one of the plan"))
    };
    let listener = listen(open, starting, stop).await;
    assert_eq!(rest.len(), 0, "the tries ended early");
    (listener, log)
}

#[tokio::test(start_paused = true)]
async fn a_busy_port_is_tried_until_it_is_free_with_one_line() {
    let mut plan = vec![Some(ErrorKind::AddrInUse); 8];
    plan.push(None);
    let (told, mut tried) = mpsc::unbounded_channel();
    let near = Duration::from_millis(100);
    let pauses = async {
        tried.recv().await.unwrap();
        for pause in [2, 4, 8, 16, 32, 60, 60, 60].map(Duration::from_secs) {
            assert!(timeout(pause - near, tried.recv()).await.is_err(), "a try before {pause:?}");
            assert!(timeout(near * 2, tried.recv()).await.is_ok(), "no try after {pause:?}");
        }
    };
    let ((listener, log), ()) = tokio::join!(run(&plan, told), pauses);
    assert!(listener.is_some());
    let lines = log.lines_with("web UI not available");
    assert!(lines.len() == 1 && lines[0].contains("test cause; the service tries again, at most 60 s apart"), "{lines:?}");
}

/// The address comes, but another program has the port there: the journal has both causes, once each.
#[tokio::test(start_paused = true)]
async fn an_address_that_comes_later_gets_the_server() {
    let (absent, busy) = (Some(ErrorKind::AddrNotAvailable), Some(ErrorKind::AddrInUse));
    let (told, _tried) = mpsc::unbounded_channel();
    let (listener, log) = run(&[absent, absent, busy, absent, busy, None], told).await;
    assert!(listener.is_some());
    assert_eq!(log.lines_with("web UI not available").len(), 2, "{}", log.text());
}

#[tokio::test(start_paused = true)]
async fn an_error_that_no_try_repairs_has_one_line_and_no_next_try() {
    for kind in [ErrorKind::PermissionDenied, ErrorKind::InvalidInput, ErrorKind::Unsupported] {
        let (told, _tried) = mpsc::unbounded_channel();
        let (listener, log) = run(&[Some(kind)], told).await;
        assert!(listener.is_none());
        let lines = log.lines_with("web UI not available");
        assert!(lines.len() == 1 && lines[0].contains("test cause; the service does not try again"), "{kind}: {lines:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_stop_ends_the_pause_at_once() {
    let (starting, start) = SurfaceStart::begin();
    let (stop_tx, stop) = watch::channel(false);
    let tries = tokio::spawn(listen(|| result_of(Some(ErrorKind::AddrInUse)), starting, stop));
    start.over().await;
    stop_tx.send(true).unwrap();
    let ended = timeout(Duration::from_millis(100), tries).await.expect("the stop waits for the pause of 2 s");
    assert!(ended.unwrap().is_none());
}

/// The kinds that decide come from the kernel, through the error that names the address.
#[tokio::test]
async fn the_bind_of_the_web_server_gives_the_cause() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let rows = [(taken.local_addr().unwrap(), ErrorKind::AddrInUse), ("192.0.2.1:0".parse().unwrap(), ErrorKind::AddrNotAvailable)];
    for (addr, kind) in rows {
        let e = lw_web::bind(addr).await.unwrap_err();
        assert_eq!(e.kind(), kind, "{e}");
        assert!(passes(e.kind()) && e.to_string().contains(&format!("cannot listen on {addr}")), "{e}");
    }
}
