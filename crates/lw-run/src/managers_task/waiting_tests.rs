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

/// Task 0845 f1: the bound in `docs/CONTRACTS.md`. A code is stored when its name comes, so with more than one device it
/// also waits for the lookups before its own, each at most `CALL`.
#[tokio::test(start_paused = true)]
async fn a_status_code_waits_for_the_lookups_of_the_devices_before_it() {
    let rig = two_devices();
    let call = managers::limits::CALL;
    rig.slow.borrow_mut().extend([call, call]);
    let steps = vec![
        Step::Msg(wpa_at(WPA_PATH, &[("AssocStatusCode", 17)])),
        Step::Msg(wpa_at(WPA_OTHER, &[("AssocStatusCode", 18)])),
        Step::Sleep(call),
        Step::Sleep(call),
    ];
    let stored = rig.run_timed(steps).await;
    let got: Vec<_> = stored.iter().map(|(at, e)| (at.as_secs(), e.iface.as_deref(), e.assoc_status)).collect();
    assert_eq!(got, [(call.as_secs(), Some("wlo1"), Some(17)), (2 * call.as_secs(), Some("wlx1"), Some(18))]);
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
    let (stored, _) = rig.run_with(0, vec![first, second], || {}).await;
    assert_eq!(codes_and_lost(&stored), (vec![(Some("wlx1"), Some(18))], 1));
}
