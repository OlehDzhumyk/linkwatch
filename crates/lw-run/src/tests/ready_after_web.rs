//! Task 0830: the "ready" notice to the service manager waits for the web server, at most 5 s; the
//! measurement never waits. One thread per test: the notices are recorded per thread. No test has a
//! `NOTIFY_SOCKET`, as `linkwatch run` by hand.

use super::*;
use crate::frontend::tests::LIMIT;
use crate::service_notice::State;
use crate::service_notice::seen::{clear, told};

/// The limit of the wait in a test that must not reach it.
const NEVER: Duration = Duration::from_secs(3600);
/// The longest wait for something that comes within a few seconds.
const PATIENCE: Duration = Duration::from_secs(20);

/// A run of the monitor in this thread.
struct Running {
    _data: tempfile::TempDir,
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
    let run = tokio::spawn(run_with(test_config(data.path()), RunOpts::default(), live, (ctl.clone(), ctl_rx), stop_rx, surface));
    Running { _data: data, feed, ctl, stop, run }
}

impl Running {
    async fn stop(self) {
        self.stop.send("test").await.unwrap();
        tokio::time::timeout(PATIENCE, self.run).await.expect("the stop waits for the web server").unwrap().unwrap();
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

fn told_now() -> Vec<State> {
    told().borrow().clone()
}

async fn ready_comes() {
    let mut told = told();
    let ready = tokio::time::timeout(PATIENCE, told.wait_for(|t| !t.is_empty())).await.expect("no notice to the service manager");
    assert_eq!(*ready.unwrap(), [State::Ready]);
}

#[tokio::test]
async fn ready_waits_for_the_web_server_and_the_measurement_does_not() {
    let _desk = crate::desk_lock::own_desk().await;
    LIMIT.set(NEVER);
    let (surface, starting) = slow_surface();
    let mut m = start(Some(surface));
    let starting = starting.await.unwrap();
    next_sample(&mut m.feed).await;
    assert_eq!(told_now(), [], "ready before the web server listens");
    drop(starting);
    ready_comes().await;
    m.stop().await;
    assert_eq!(told_now(), [State::Ready, State::Stopping]);
}

/// The web server is off, or it gave up at once (a busy port): nothing to wait for.
#[tokio::test]
async fn ready_comes_at_once_without_a_web_server() {
    let _desk = crate::desk_lock::own_desk().await;
    LIMIT.set(NEVER);
    let gave_up: StartFrontend = Box::new(|_: Frontend| tokio::spawn(async {}));
    for surface in [None, Some(gave_up)] {
        clear();
        let mut m = start(surface);
        ready_comes().await;
        next_sample(&mut m.feed).await;
        m.stop().await;
    }
}

#[tokio::test]
async fn ready_comes_at_the_limit_when_the_web_server_hangs() {
    let _desk = crate::desk_lock::own_desk().await;
    LIMIT.set(Duration::from_millis(200));
    let (surface, starting) = slow_surface();
    let mut m = start(Some(surface));
    let _hangs = starting.await.unwrap();
    next_sample(&mut m.feed).await;
    ready_comes().await;
    next_sample(&mut m.feed).await;
    m.stop().await;
}

/// Task 0849 f5: the stop and the end of the start come in one poll of the run. The stop wins.
#[tokio::test]
async fn a_stop_wins_over_the_end_of_the_start() {
    let _desk = crate::desk_lock::own_desk().await;
    LIMIT.set(NEVER);
    let (surface, starting) = slow_surface();
    let mut m = start(Some(surface));
    let starting = starting.await.unwrap();
    next_sample(&mut m.feed).await;
    // One thread and no await between the two: the run sees both together.
    m.stop.try_send("test").unwrap();
    drop(starting);
    tokio::time::timeout(PATIENCE, m.run).await.expect("the run does not stop").unwrap().unwrap();
    assert_eq!(told_now(), [State::Stopping]);
}

/// A stop ends the wait at once and nothing says "ready" after it. A session switch only moves the
/// wait to the next session.
#[tokio::test]
async fn a_stop_or_a_switch_during_the_wait_works_at_once() {
    let _desk = crate::desk_lock::own_desk().await;
    LIMIT.set(NEVER);
    let (surface, starting) = slow_surface();
    let mut m = start(Some(surface));
    let _hangs = starting.await.unwrap();
    next_sample(&mut m.feed).await;
    let switch = m.ctl.start_session(SessionRequest { point: Some("Desk".into()), ..Default::default() });
    tokio::time::timeout(PATIENCE, switch).await.expect("the switch waits for the web server").unwrap();
    assert_eq!(told_now(), [], "a switch is no start of the web server");
    m.stop().await;
    assert_eq!(told_now(), [State::Stopping]);
}
