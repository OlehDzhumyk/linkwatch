//! Task 0830: the "ready" notice to the service manager waits for the web server, at most 5 s; the
//! measurement never waits. One thread per test: the notices are recorded per thread. No test has a
//! `NOTIFY_SOCKET`, as `linkwatch run` by hand.

use super::*;
use crate::service_notice::State;
use crate::service_notice::seen::told;
use std::time::Instant;

/// A run of the monitor in this thread.
struct Running {
    _data: tempfile::TempDir,
    begin: Instant,
    feed: broadcast::Receiver<Arc<Envelope>>,
    ctl: control::ControlHandle,
    stop: mpsc::Sender<&'static str>,
    run: tokio::task::JoinHandle<anyhow::Result<()>>,
}

fn start(surface: Option<StartFrontend>) -> Running {
    let data = tempfile::tempdir().unwrap();
    let live = Live::new();
    let feed = live.feed.subscribe();
    let (ctl, ctl_rx) = control::channel();
    let (stop, stop_rx) = mpsc::channel(1);
    let begin = Instant::now();
    let run = tokio::spawn(run_with(test_config(data.path()), RunOpts::default(), live, (ctl.clone(), ctl_rx), stop_rx, surface));
    Running { _data: data, begin, feed, ctl, stop, run }
}

impl Running {
    async fn stop(self) {
        self.stop.send("test").await.unwrap();
        self.run.await.unwrap().unwrap();
    }
}

/// A surface that hands its [`Starting`] to the test and then runs until the stop.
fn slow_surface() -> (StartFrontend, oneshot::Receiver<Starting>) {
    let (tx, rx) = oneshot::channel();
    let surface: StartFrontend = Box::new(move |f: Frontend| {
        let Frontend { mut stop, starting, .. } = f;
        let _ = tx.send(starting);
        tokio::spawn(async move {
            let _ = stop.wait_for(|s| *s).await;
        })
    });
    (surface, rx)
}

async fn ready_comes(limit: Duration) {
    let ready = async {
        while told().is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(limit, ready).await.expect("no notice to the service manager");
    assert_eq!(told(), [State::Ready]);
}

#[tokio::test]
async fn ready_waits_for_the_web_server_and_the_measurement_does_not() {
    let _desk = crate::desk_lock::own_desk().await;
    let (surface, starting) = slow_surface();
    let mut m = start(Some(surface));
    let starting = starting.await.unwrap();
    next_sample(&mut m.feed).await;
    assert!(m.begin.elapsed() < Duration::from_secs(5), "the test host is too slow: the limit passed");
    assert_eq!(told(), [], "ready before the web server listens");
    drop(starting);
    ready_comes(Duration::from_secs(2)).await;
    m.stop().await;
    assert_eq!(told(), [State::Ready, State::Stopping]);
}

/// The web server is off, or it gave up at once (a busy port): nothing to wait for.
#[tokio::test]
async fn ready_comes_at_once_without_a_web_server() {
    let _desk = crate::desk_lock::own_desk().await;
    let gave_up: StartFrontend = Box::new(|_: Frontend| tokio::spawn(async {}));
    for surface in [None, Some(gave_up)] {
        crate::service_notice::seen::clear();
        let mut m = start(surface);
        ready_comes(Duration::from_secs(4)).await;
        next_sample(&mut m.feed).await;
        m.stop().await;
    }
}

#[tokio::test]
async fn ready_comes_after_5_s_when_the_web_server_hangs() {
    let _desk = crate::desk_lock::own_desk().await;
    let (surface, starting) = slow_surface();
    let mut m = start(Some(surface));
    let _hangs = starting.await.unwrap();
    next_sample(&mut m.feed).await;
    ready_comes(Duration::from_secs(15)).await;
    assert!(m.begin.elapsed() >= Duration::from_secs(5), "ready after {:?}", m.begin.elapsed());
    next_sample(&mut m.feed).await;
    m.stop().await;
}

/// A stop ends the wait at once and nothing says "ready" after it. A session switch only moves the
/// wait to the next session.
#[tokio::test]
async fn a_stop_or_a_switch_during_the_wait_works_at_once() {
    let _desk = crate::desk_lock::own_desk().await;
    let (surface, starting) = slow_surface();
    let mut m = start(Some(surface));
    let _hangs = starting.await.unwrap();
    next_sample(&mut m.feed).await;
    m.ctl.start_session(SessionRequest { point: Some("Desk".into()), ..Default::default() }).await.unwrap();
    assert_eq!(told(), [], "a switch is no start of the web server");
    let begin = m.begin;
    m.stop().await;
    assert!(begin.elapsed() < Duration::from_secs(5), "the stop waited for the web server: {:?}", begin.elapsed());
    assert_eq!(told(), [State::Stopping]);
}
