//! The `connect_status` events that wait for the name of their device (tasks 0677 and 0845).

use super::*;

const SECOND: Duration = Duration::from_secs(1);
/// The device of a second path of the run, and a device without an interface name.
const WPA_OTHER: &str = "/fi/w1/wpa_supplicant1/Interfaces/2";
const WPA_NAMELESS: &str = "/fi/w1/wpa_supplicant1/Interfaces/3";

/// Two paths, each with its wpa_supplicant interface.
fn two_devices() -> Rig {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi), ("wlx1", IfaceRole::Wifi)]);
    rig.names.borrow_mut().extend([(WPA_PATH.into(), "wlo1".into()), (WPA_OTHER.into(), "wlx1".into())]);
    rig
}

/// The interface and the status code of a `connect_status`.
type Stored<'a> = (Option<&'a str>, Option<u16>);

/// Each `connect_status`, and the sum of the lost counts.
fn codes_and_lost(stored: &[ManagerEvent]) -> (Vec<Stored<'_>>, u64) {
    let codes = stored.iter().filter(|e| e.change == ManagerChange::ConnectStatus);
    let lost = stored.iter().filter_map(|e| e.lost).sum();
    (codes.map(|e| (e.iface.as_deref(), e.assoc_status)).collect(), lost)
}

/// Rejects of task 0845: a code whose lookup takes 5 s has the time of its signal, not of the answer.
/// A code of a second device waits for two lookups. The disconnect in the same signal keeps its time.
#[tokio::test(start_paused = true)]
async fn a_status_code_has_the_time_of_its_signal_not_of_its_name() {
    let rig = two_devices();
    // The first lookup is the one of the disconnect: it takes no time.
    rig.slow.borrow_mut().extend([Duration::ZERO, 5 * SECOND, 5 * SECOND]);
    let steps = vec![
        Step::Sleep(SECOND),
        Step::Msg(wpa_at(WPA_PATH, &[("DisconnectReason", 3), ("AssocStatusCode", 17)])),
        Step::Sleep(SECOND),
        Step::Msg(wpa_at(WPA_OTHER, &[("AssocStatusCode", 18)])),
        Step::Sleep(6 * SECOND),
        Step::Sleep(6 * SECOND),
    ];
    let stored = rig.run_timed(steps).await;
    let got: Vec<_> = stored.iter().map(|(at, e)| (at.as_secs(), e.change, e.iface.as_deref(), e.assoc_status)).collect();
    let want = [
        (1, ManagerChange::Disconnect, Some("wlo1"), None),
        (1, ManagerChange::ConnectStatus, Some("wlo1"), Some(17)),
        (2, ManagerChange::ConnectStatus, Some("wlx1"), Some(18)),
    ];
    assert_eq!(got, want);
}

/// Review of 0677, r3 f2: the answer for one device is not the name of the other device that waits.
#[tokio::test(start_paused = true)]
async fn the_answer_of_a_lookup_is_only_for_the_codes_of_its_device() {
    let rig = two_devices();
    rig.slow.borrow_mut().push_back(SECOND);
    let steps = vec![
        Step::Msg(wpa_at(WPA_PATH, &[("AssocStatusCode", 17)])),
        Step::Msg(wpa_at(WPA_OTHER, &[("AssocStatusCode", 18)])),
        Step::Sleep(5 * SECOND),
    ];
    let stored = rig.run(steps).await;
    assert_eq!(codes_and_lost(&stored), (vec![(Some("wlo1"), Some(17)), (Some("wlx1"), Some(18))], 0));
}

/// Review of 0677, r3 f3: more codes than the list holds are counted as lost at once. The device has no
/// name, so the codes of the list itself give no line and no count: only the bound of the list counts.
#[tokio::test(start_paused = true)]
async fn codes_over_the_bound_of_the_waiting_list_are_counted_as_lost() {
    const OVER: u32 = 7;
    let rig = two_devices();
    rig.slow.borrow_mut().push_back(SECOND);
    let codes = 1..=(limits::CONNECT_PER_WINDOW + OVER) as i32;
    let mut steps: Vec<_> = codes.map(|c| Step::Msg(wpa_at(WPA_NAMELESS, &[("AssocStatusCode", c)]))).collect();
    steps.push(Step::Sleep(5 * SECOND));
    let stored = rig.run(steps).await;
    assert_eq!(codes_and_lost(&stored), (vec![], OVER.into()));
}

/// Review of 0677, r3 f4: the device paths of a new connection can be other devices, so a code that waits
/// from the old one gets no name of the new one. It is counted as lost.
#[tokio::test(start_paused = true)]
async fn a_new_connection_counts_the_waiting_codes_as_lost() {
    let rig = two_devices();
    rig.slow.borrow_mut().push_back(60 * SECOND);
    let first =
        vec![Step::Msg(wpa_at(WPA_PATH, &[("AssocStatusCode", 17)])), Step::Sleep(SECOND), Step::Rename(WPA_PATH, "wlx1"), Step::End];
    let second = vec![Step::Msg(wpa_at(WPA_PATH, &[("AssocStatusCode", 18)])), Step::Sleep(SECOND)];
    let (stored, _) = rig.run_with(0, vec![first, second], |_| {}).await;
    assert_eq!(codes_and_lost(&stored), (vec![(Some("wlx1"), Some(18))], 1));
}

/// The line of an event that waited has both clocks of its signal; the line of another event has the time of the write.
#[tokio::test]
async fn the_line_of_an_event_that_waited_has_the_clocks_of_its_signal() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(dir.path(), &[], Config::default()).await;
    let mut feed = ctx.live.feed.subscribe();
    let ev = |code| {
        let ev = ManagerEvent::new(ManagerSource::WpaSupplicant, ManagerChange::ConnectStatus);
        EventKind::Manager(ManagerEvent { assoc_status: Some(code), ..ev })
    };
    let ts = "2026-01-01T00:00:00.123456Z".parse().unwrap();
    store_event(&ctx, ev(17), Some(MadeAt { ts, mono_ns: 7 }));
    store_event(&ctx, ev(18), None);
    let mut lines = Vec::new();
    while lines.len() < 2 {
        let env = tokio::time::timeout(10 * SECOND, feed.recv()).await.unwrap().unwrap();
        if matches!(env.rec, Record::Event(EventKind::Manager(_))) {
            lines.push(env);
        }
    }
    assert_eq!((lines[0].ts.to_rfc3339(), lines[0].mono_ns), ("2026-01-01T00:00:00.123+00:00".into(), 7));
    assert!(lines[1].ts > lines[0].ts && lines[1].mono_ns > 7 && lines[1].seq > lines[0].seq, "{lines:?}");
}
