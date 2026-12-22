//! Task 0457 reject (1) through the whole run: zero paths at start, a path is added during the
//! session, then it joins another network. Design (b): no split at the add; the target watch takes
//! the new path, so the change splits the session as for a start path.

use super::*;

/// The `targets` of `meta.json` in `dir`, as interface names.
fn meta_target_ifaces(dir: &Path) -> Vec<String> {
    let meta: Option<SessionMeta> = std::fs::read(dir.join("meta.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
    meta.map(|m| m.targets.into_iter().map(|t| t.iface).collect()).unwrap_or_default()
}

fn events_of(dir: &Path) -> Vec<EventKind> {
    store::read::iter(dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(ev) => Some(ev),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_path_added_after_the_start_gets_targets_and_splits_on_another_network() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let cfg = Arc::new(test_config(d.path()));
    let p = Arc::new(Process::new(cfg, Vec::new(), Live::new()));
    let (_ctl, mut ctl_rx) = control::channel();
    let (stop, mut stop_rx) = mpsc::channel(1);
    let pp = p.clone();
    let run = tokio::spawn(async move { session_loop(&pp, SessionRequest::default(), false, &mut stop_rx, &mut ctl_rx).await });
    let mut feed = p.live.feed.subscribe();
    let first = wait_session(&p.live, None).await;
    let tx = watch_of(&p, &first.session).await;
    let first_dir = d.path().join(&first.session);
    assert!(meta_target_ifaces(&first_dir).is_empty(), "zero paths at start");

    // The hot add (the rescan filter has its own tests in hot_add_tests.rs).
    assert_eq!(p.ifaces.add_new(vec![("lo".into(), IfaceRole::Ethernet)]).len(), 1);
    tx.send(gateway_read("02:00:00:00:00:01")).await.unwrap();
    poll_for("the added path never reached meta.json targets", || meta_target_ifaces(&first_dir).contains(&"lo".to_string()).then_some(()))
        .await;
    // The fingerprint: the loop of the gateway checks reads the live list, so the added path
    // fills it (`network_info`, merged into the session network by the loader).
    poll_for("no network_info of the added path", || {
        std::iter::from_fn(|| feed.try_recv().ok()).find_map(|env| match &env.rec {
            Record::Event(EventKind::NetworkInfo { fingerprint }) => fingerprint.subnet.clone(),
            _ => None,
        })
    })
    .await;
    for _ in 0..2 {
        if tx.send(gateway_read("02:00:00:00:00:02")).await.is_err() {
            break; // a real read of `lo` already confirmed the change: the session ended
        }
    }
    let second = wait_session(&p.live, Some(&first.session)).await;
    stop.send("test").await.unwrap();
    run.await.unwrap().unwrap();

    assert_eq!(stop_reasons(&first_dir), ["network_changed"]);
    let changes = events_of(&first_dir).into_iter().filter(|e| matches!(e, EventKind::NetworkChange(c) if c.iface == "lo")).count();
    assert_eq!(changes, 1);
    let second_dir = d.path().join(&second.session);
    assert_eq!(meta_target_ifaces(&second_dir), ["lo"], "the new session starts with the full list");
    // The new session has the fingerprint of the added path in `meta.json` from the start.
    assert!(second.network.as_ref().is_some_and(|n| n.subnet.is_some()), "{:?}", second.network);
}
