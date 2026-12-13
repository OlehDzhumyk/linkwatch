//! Task 0220 item 2 (H6): the nl80211 `scan` listener marks a tick for every Wi-Fi scan. A scan
//! by another program sets `scan_active` and `scan_external = Some(true)`; our own scan sets
//! `Some(false)`; a dead listener gives `None` (unknown), and the tick goes on.

use super::speedtest_tests::sample;
use super::*;
use crate::scan_watch::{ScanSource, ScanWatch, listen_once};
use lw_sense::wifi::{ScanEdge, ScanEvent};
use std::collections::VecDeque;

/// No such interface on a test host: `own_trigger` finds no sysfs index and uses the map.
const WLO: &str = "wlfake0";
const WLO_IDX: u32 = 3;

/// Scan events as the kernel would send them: one read per entry; an empty queue reads nothing.
struct FakeScans(VecDeque<anyhow::Result<Vec<ScanEvent>>>);

impl ScanSource for FakeScans {
    fn next_events(&mut self) -> anyhow::Result<Vec<ScanEvent>> {
        self.0.pop_front().unwrap_or_else(|| Ok(Vec::new()))
    }
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn start(ifindex: u32) -> ScanEvent {
    ScanEvent { ifindex, edge: ScanEdge::Start }
}

fn end(ifindex: u32) -> ScanEvent {
    ScanEvent { ifindex, edge: ScanEdge::End }
}

fn watch() -> ScanWatch {
    let w = ScanWatch::default();
    w.reindex(HashMap::from([(WLO_IDX, WLO.to_string())]));
    w.set_up(true);
    w
}

/// The `wlo1` and `eth0` samples of one tick that ran from `from` to `to` (monotonic), as the
/// tick loop stamps them. `ours`: our scan thread scans `wlo1` in this tick.
fn tick(w: &ScanWatch, ours: bool, from: Duration, to: Duration) -> (Sample, Sample) {
    let scanning = if ours { HashSet::from([WLO.to_string()]) } else { HashSet::new() };
    let at = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let facts = TickFacts {
        at,
        period: Duration::from_secs(1),
        overrun: false,
        host_late: false,
        speedtest_iface: None,
        scanning,
        scans: w.of_tick(from, to),
    };
    let (mut wifi, mut eth) = (sample(WLO, IfaceRole::Wifi, true), sample("eth0", IfaceRole::Ethernet, true));
    facts.stamp(&mut wifi);
    facts.stamp(&mut eth);
    (wifi, eth)
}

#[test]
fn an_external_scan_marks_the_tick_and_our_own_scan_is_not_external() {
    // An external scan starts at 10.2 s and ends at 12.8 s (NetworkManager, 2.6 s).
    let w = watch();
    let mut src = FakeScans(VecDeque::from([Ok(vec![start(WLO_IDX)]), Ok(vec![end(WLO_IDX)])]));
    listen_once(&w, &mut src, || ms(10_200)).unwrap();
    let (wifi, eth) = tick(&w, false, ms(10_000), ms(10_900));
    assert!(wifi.scan_active, "an external scan is a scan");
    assert_eq!(wifi.scan_external, Some(true));
    assert!(!eth.scan_active, "the scan loads only its own interface");
    assert_eq!(eth.scan_external, None, "a cable path has no scans");
    listen_once(&w, &mut src, || ms(12_800)).unwrap();
    let (wifi, _) = tick(&w, false, ms(12_000), ms(12_900));
    assert_eq!((wifi.scan_active, wifi.scan_external), (true, Some(true)), "the scan ended in this tick: it still loaded it");
    let (wifi, _) = tick(&w, false, ms(13_000), ms(13_900));
    assert_eq!((wifi.scan_active, wifi.scan_external), (false, Some(false)), "after the end: no scan, and the listener is up");

    // Our own scan: the scan thread notes its trigger before the kernel event.
    let w = watch();
    w.own_trigger(WLO, ms(20_000));
    let mut src = FakeScans(VecDeque::from([Ok(vec![start(WLO_IDX)])]));
    listen_once(&w, &mut src, || ms(20_050)).unwrap();
    let (wifi, _) = tick(&w, true, ms(20_000), ms(20_900));
    assert_eq!((wifi.scan_active, wifi.scan_external), (true, Some(false)), "our own scan is never external");

    // An external scan, then our trigger in it: the scan stays external.
    let w = watch();
    let mut src = FakeScans(VecDeque::from([Ok(vec![start(WLO_IDX)]), Ok(vec![start(WLO_IDX)])]));
    listen_once(&w, &mut src, || ms(30_000)).unwrap();
    w.own_trigger(WLO, ms(30_500));
    listen_once(&w, &mut src, || ms(30_550)).unwrap();
    let (wifi, _) = tick(&w, true, ms(30_000), ms(30_900));
    assert_eq!((wifi.scan_active, wifi.scan_external), (true, Some(true)));
}

#[test]
fn a_lost_end_event_clears_after_the_cap() {
    let w = watch();
    let mut src = FakeScans(VecDeque::from([Ok(vec![start(WLO_IDX)])]));
    listen_once(&w, &mut src, || ms(1_000)).unwrap();
    let cap = lw_sense::wifi::scan_limits::EXTERNAL_SCAN_MAX_S;
    let (wifi, _) = tick(&w, false, ms(1_000) + cap - ms(500), ms(1_000) + cap - ms(100));
    assert_eq!(wifi.scan_external, Some(true), "open up to the cap");
    let (wifi, _) = tick(&w, false, ms(1_000) + cap + ms(1_000), ms(1_000) + cap + ms(1_900));
    assert_eq!((wifi.scan_active, wifi.scan_external), (false, Some(false)), "no end event: closed after the cap");
}

#[test]
fn two_wifi_interfaces_keep_their_own_scans() {
    let w = watch();
    w.reindex(HashMap::from([(WLO_IDX, WLO.to_string()), (7, "wlx0".to_string())]));
    let mut src = FakeScans(VecDeque::from([Ok(vec![start(7)])]));
    listen_once(&w, &mut src, || ms(5_000)).unwrap();
    let (wifi, _) = tick(&w, false, ms(5_000), ms(5_900));
    assert_eq!((wifi.scan_active, wifi.scan_external), (false, Some(false)), "a scan of the other radio");
    let scans = w.of_tick(ms(5_000), ms(5_900));
    assert_eq!(scans.of("wlx0"), Some(Some(true)));
}

#[test]
fn a_listener_error_gives_unknown_and_the_tick_goes_on() {
    let w = watch();
    let mut src = FakeScans(VecDeque::from([Ok(vec![start(WLO_IDX)]), Err(anyhow::anyhow!("recv: ENOBUFS"))]));
    listen_once(&w, &mut src, || ms(1_000)).unwrap();
    assert!(listen_once(&w, &mut src, || ms(1_500)).is_err(), "the error reaches the task: its supervisor restarts it");
    let (wifi, eth) = tick(&w, false, ms(2_000), ms(2_900));
    assert_eq!(wifi.scan_external, None, "a dead listener knows nothing: unknown, never false");
    assert!(!wifi.scan_active, "no scan of ours and no listener");
    assert_eq!(eth.scan_external, None);
    // The restarted listener is up again: the tick knows again.
    w.set_up(true);
    let (wifi, _) = tick(&w, false, ms(3_000), ms(3_900));
    assert_eq!(wifi.scan_external, Some(true), "the scan open before the error is still open (cap 15 s)");
}

#[test]
fn a_wifi_interface_the_listener_does_not_know_yet_is_unknown() {
    // A hot-added Wi-Fi path before the listener maps its index: unknown, not "no scan".
    let w = watch();
    let mut src = FakeScans(VecDeque::from([Ok(vec![start(9)])]));
    listen_once(&w, &mut src, || ms(1_000)).unwrap();
    assert!(w.needs_index(), "an event of an unknown index asks for a new map");
    let scans = w.of_tick(ms(1_000), ms(1_900));
    assert_eq!(scans.of("wlx9"), None);
    w.reindex(HashMap::from([(WLO_IDX, WLO.to_string()), (9, "wlx9".to_string())]));
    assert!(!w.needs_index());
    assert_eq!(w.of_tick(ms(1_000), ms(1_900)).of("wlx9"), Some(Some(true)), "the scan seen before the map counts");
}

#[test]
fn an_old_session_line_without_the_field_loads_as_unknown() {
    let mut s = sample(WLO, IfaceRole::Wifi, true);
    s.scan_active = true;
    let mut v = serde_json::to_value(&s).unwrap();
    v.as_object_mut().unwrap().remove("scan_external");
    let old: Sample = serde_json::from_value(v).unwrap();
    assert_eq!(old.scan_external, None, "unknown, never false");
    let mut s = sample(WLO, IfaceRole::Wifi, true);
    s.scan_external = None;
    assert!(!serde_json::to_string(&s).unwrap().contains("scan_external"), "an unknown value writes no key");
}
