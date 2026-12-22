//! Task 0552 (review 0546 r1 f1): the journal lines of a session name it by its time stamp. The
//! session name ends with the point, a place in the home, and the journal goes into public bug
//! reports. Names are invented.

use super::*;
use crate::log::capture::capture;
use tracing::instrument::WithSubscriber;

/// A session starts, the network splits it, the run stops. Hard cases: a point with `_` and `-`;
/// the WARN note of the split names the session before by its stamp; the stored note by its full name.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_session_lines_have_the_time_stamp_and_no_point() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let cfg = Arc::new(test_config(d.path()));
    let p = Arc::new(Process::new(cfg.clone(), resolve_ifaces(&cfg), Live::new()));
    let params = SessionRequest { point: Some("kitchen_wifi-2".into()), ..Default::default() };
    let (_ctl, mut ctl_rx) = control::channel();
    let (stop, mut stop_rx) = mpsc::channel(1);
    let (lines, _g) = capture();
    let pp = p.clone();
    let looped = async move { session_loop(&pp, params, false, &mut stop_rx, &mut ctl_rx).await };
    let run = tokio::spawn(looped.with_subscriber(lines.clone()));
    let first = wait_session(&p.live, None).await;
    send_split(&watch_of(&p, &first.session).await).await;
    let second = wait_session(&p.live, Some(&first.session)).await;
    stop.send("test").await.unwrap();
    run.await.unwrap().unwrap();

    let shown = lines.visible();
    let stamps = [store::session_id::stamp_of(&first.session), store::session_id::stamp_of(&second.session)];
    // In order: the lines of the first session, then of the second; the note names the first.
    for (word, n) in [("monitor running", 2), ("stopping session", 2), ("network differs from session", 1)] {
        let found: Vec<_> = shown.iter().filter(|l| l.contains(word)).collect();
        assert_eq!(found.len(), n, "{word}: {shown:?}");
        for (l, stamp) in found.iter().zip(&stamps) {
            assert!(l.contains(stamp.as_str()), "{word}: {l}");
        }
    }
    for l in &shown {
        assert!(!l.contains("kitchen"), "a point in a journal line: {l}");
    }
    // The stored note keeps the full name of the session before (review 0552 r1 f2): only the
    // journal line is cut to the stamp.
    let notes: Vec<String> = store::read::iter(&d.path().join(&second.session), Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::Note { text }) => Some(text),
            _ => None,
        })
        .collect();
    assert!(notes.iter().any(|n| n.contains(&format!("network differs from session {}:", first.session))), "{notes:?}");
}
