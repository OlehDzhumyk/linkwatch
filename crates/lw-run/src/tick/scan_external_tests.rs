//! Task 0220 item 2 (H6): the nl80211 `scan` listener marks a tick for every Wi-Fi scan. A scan
//! by another program sets `scan_active` and `scan_external = Some(true)`; our own scan sets
//! `Some(false)`; a dead listener gives `None` (unknown), and the tick goes on.

use super::speedtest_tests::sample;
use super::*;
use crate::config::Classify;
use crate::scan_watch::{ScanSource, ScanTrigger, ScanWatch, listen_once, trigger_own_scan};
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

/// The facts of one tick that ran from `from` to `to` (monotonic). `ours`: our scan thread scans `wlo1` in this tick.
fn facts(w: &ScanWatch, ours: bool, from: Duration, to: Duration) -> TickFacts {
    let scanning = if ours { HashSet::from([WLO.to_string()]) } else { HashSet::new() };
    let at = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    TickFacts {
        now: at.into(),
        period: Duration::from_secs(1),
        overrun: false,
        host_late: false,
        speedtest_iface: None,
        scanning,
        scans: w.of_tick(from, to),
    }
}

/// The `wlo1` and `eth0` samples of this tick ([`facts`]), as the tick loop stamps them.
fn tick(w: &ScanWatch, ours: bool, from: Duration, to: Duration) -> (Sample, Sample) {
    let facts = facts(w, ours, from, to);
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

/// Task 0841: our scan just after the listener opened, in a tick after the 6 s of the scan thread and in the one that began
/// before the trigger. It is own activity, and nobody knows if another program scans.
#[test]
fn our_scan_just_after_an_open_is_own_activity_and_external_is_not_known() {
    let w = watch();
    w.opened(ms(10_000));
    let (wifi, _) = tick(&w, false, ms(11_000), ms(11_900));
    assert_eq!((wifi.scan_active, wifi.scan_external), (false, None), "no scan was heard");
    w.own_trigger(WLO, ms(12_500));
    listen_once(&w, &mut FakeScans(VecDeque::from([Ok(vec![start(WLO_IDX)])])), || ms(12_550)).unwrap();
    for from in [12_000, 19_000] {
        let (wifi, eth) = tick(&w, false, ms(from), ms(from + 900));
        assert_eq!((wifi.scan_active, wifi.scan_external), (true, None), "the tick from {from} ms");
        assert_eq!((eth.scan_active, eth.scan_external), (false, None));
    }
}

/// Review 0845 r1 f3: a tick from 99.5 to 100.4 s, and the listener opens its group at 100.0 s. Only a scan of ours that was
/// heard after the open is own activity. Before the open the index can be the one of another adapter.
#[test]
fn a_scan_from_before_the_open_is_not_ours() {
    /// The case; our triggers; the events before and after the open; whether our scan is in the tick.
    type Row<'a> = (&'a str, &'a [u64], &'a [(u64, ScanEdge)], &'a [(u64, ScanEdge)], bool);
    use ScanEdge::{End, Start};
    let rows: [Row; 6] = [
        ("an external scan ends at the open", &[], &[(99_000, Start), (100_000, End)], &[], false),
        ("an external scan ends just before the open", &[], &[(99_000, Start), (99_900, End)], &[], false),
        ("an external scan runs over the open", &[], &[(99_000, Start)], &[(100_200, End)], false),
        ("the start of a session in an external scan", &[], &[], &[(100_200, End)], false),
        ("our scan ends at the open", &[99_000], &[(99_000, Start), (100_000, End)], &[], false),
        ("an external scan ends at the open, then ours starts", &[100_100], &[(99_000, Start), (100_000, End)], &[(100_100, Start)], true),
    ];
    for (case, triggers, before, after, ours) in rows {
        let w = watch();
        let hear = |events: &[(u64, ScanEdge)]| {
            for &(at, edge) in events {
                if triggers.contains(&at) {
                    w.own_trigger(WLO, ms(at));
                }
                listen_once(&w, &mut FakeScans(VecDeque::from([Ok(vec![ScanEvent { ifindex: WLO_IDX, edge }])])), || ms(at)).unwrap();
            }
        };
        hear(before);
        w.opened(ms(100_000));
        hear(after);
        for carrier in [true, false] {
            let facts = facts(&w, false, ms(99_500), ms(100_400));
            let mut wifi = sample(WLO, IfaceRole::Wifi, true);
            wifi.link.as_mut().expect("a read link").carrier = carrier;
            facts.stamp(&mut wifi);
            assert_eq!((wifi.scan_active, wifi.scan_external), (ours, None), "{case}, carrier {carrier}");
        }
    }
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

/// What the live classifier made of one Wi-Fi tick ([`feed_wifi`]).
struct WifiTick {
    deb: PathState,
    own: bool,
    alert_candidate: bool,
}

/// One Wi-Fi tick `i` (monotonic `i` s, 1 s long) through the live classifier: stamped as the
/// tick loop does and fed to `set` with a good `eth0`. `linked`: the Wi-Fi has carrier.
/// `external`: another program scans `wlo1` in the tick. `ours`: our scan thread does.
/// `alert_candidate`: a failing live verdict and a tick class of evidence (the outage alert gate).
fn feed_wifi(set: &mut PathSet, w: &ScanWatch, i: u64, linked: bool, external: bool, ours: bool) -> WifiTick {
    let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let at = t0 + chrono::Duration::seconds(i as i64);
    if external {
        let mut src = FakeScans(VecDeque::from([Ok(vec![start(WLO_IDX)]), Ok(vec![end(WLO_IDX)])]));
        listen_once(w, &mut src, || ms(i * 1000 + 100)).unwrap();
        listen_once(w, &mut src, || ms(i * 1000 + 800)).unwrap();
    }
    let scanning = if ours { HashSet::from([WLO.to_string()]) } else { HashSet::new() };
    let facts = TickFacts {
        now: at.into(),
        period: Duration::from_secs(1),
        overrun: false,
        host_late: false,
        speedtest_iface: None,
        scanning,
        scans: w.of_tick(ms(i * 1000), ms(i * 1000 + 900)),
    };
    let mut hop = IspHop::new(None);
    set.begin_tick();
    let mut wifi = sample(WLO, IfaceRole::Wifi, linked);
    if !linked {
        let l = wifi.link.as_mut().expect("a read link");
        (l.carrier, l.ipv4, l.gateway, wifi.gw) = (false, None, None, None);
    }
    facts.stamp(&mut wifi);
    let fed = set.feed(&mut hop, &mut wifi, false, at).expect("a path of the run");
    let mut eth = sample("eth0", IfaceRole::Ethernet, true);
    facts.stamp(&mut eth);
    set.feed(&mut hop, &mut eth, false, at).expect("a path of the run");
    let tp = set.tick();
    let alert_candidate = tp.of_tick(false).failing() && tp.class() == TickClass::Evidence;
    WifiTick { deb: fed.debounced, own: fed.own, alert_candidate }
}

fn wifi_set() -> PathSet {
    let mut cfg = Classify::default();
    cfg.resolve(1000);
    let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    PathSet::new(&cfg, [WLO, "eth0"].into_iter(), t0)
}

/// Review 0220-i2 r1 f1: after the AP goes away, the supplicant scans again and again to
/// reconnect. Those scans are a result of the outage, not its cause: the live view must show
/// the lost link. Our own scan still marks our own activity.
#[test]
fn external_scans_while_the_wifi_link_is_lost_do_not_hide_the_outage() {
    // Hard case: link down + external rescans (each tick, and so a scan tail on each next tick).
    let (mut set, w) = (wifi_set(), watch());
    for i in 0..10 {
        assert_eq!(feed_wifi(&mut set, &w, i, true, false, false).deb, PathState::Ok, "tick {i}: warm up");
    }
    let down: Vec<WifiTick> = (10..16).map(|i| feed_wifi(&mut set, &w, i, false, true, false)).collect();
    assert_eq!(down[2].deb, PathState::LinkDown, "the third bad tick shows the lost link live");
    assert!(down.iter().all(|t| !t.own), "a rescan of a lost link is not our own activity");
    assert!(down[2..].iter().all(|t| t.alert_candidate), "the outage may alert");

    // Hard case: link up + external scan: masks as before (a scan can make the probes fail).
    let (mut set, w) = (wifi_set(), watch());
    assert!(feed_wifi(&mut set, &w, 0, true, true, false).own, "an external scan on a live link is a scan");
    assert!(feed_wifi(&mut set, &w, 1, true, false, false).own, "and its tail");

    // Hard case: link down + our own scan: still our own activity.
    let (mut set, w) = (wifi_set(), watch());
    assert!(feed_wifi(&mut set, &w, 0, false, false, true).own, "our scan on a lost link");
    assert!(feed_wifi(&mut set, &w, 1, false, true, true).own, "our scan and an external one in the same tick");

    // Hard case: listener down (scan_external None): only our own scan counts, as before 0220.
    let (mut set, w) = (wifi_set(), watch());
    w.set_up(false);
    let t = feed_wifi(&mut set, &w, 0, false, true, false);
    assert!(!t.own, "no listener: an external scan is not seen");
}

/// nl80211 as the kernel answers a trigger: the start event of the scan reaches the listener
/// before the trigger call returns.
struct FakeNl<'a> {
    watch: &'a ScanWatch,
    event_at: Duration,
}

impl ScanTrigger for FakeNl<'_> {
    fn trigger_scan(&mut self, _iface: &str) -> anyhow::Result<()> {
        let mut src = FakeScans(VecDeque::from([Ok(vec![start(WLO_IDX)])]));
        listen_once(self.watch, &mut src, || self.event_at)
    }
}

/// Review 0220-i2 r1 f4: the scan thread's trigger step notes our trigger before the kernel event.
#[test]
fn the_scan_thread_trigger_step_marks_its_scan_as_ours() {
    let w = watch();
    let mut nl = FakeNl { watch: &w, event_at: ms(40_020) };
    trigger_own_scan(&w, &mut nl, WLO, || ms(40_000)).unwrap();
    let (wifi, _) = tick(&w, false, ms(40_000), ms(40_900));
    assert_eq!((wifi.scan_active, wifi.scan_external), (true, Some(false)), "our trigger step: never external");
}

/// Records 60 ticks of `wlo1` and `eth0` into `dir`. In the ticks 3..8 the internet of `wlo1` is dead. Another program
/// scans `wlo1` from 2.1 s to 8.8 s. Returns the origin and the attribution of each `wlo1` episode in the report.
fn wlo1_episodes(dir: &std::path::Path, w: &ScanWatch) -> Vec<String> {
    use crate::model::{Envelope, Record};
    let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut lines = String::new();
    for i in 0..60u64 {
        for (tick, edge) in [(2, start(WLO_IDX)), (8, end(WLO_IDX))] {
            if tick == i {
                listen_once(w, &mut FakeScans(VecDeque::from([Ok(vec![edge])])), || ms(i * 1000 + 100 * (i - 1))).unwrap();
            }
        }
        let at = t0 + chrono::Duration::seconds(i as i64);
        let scans = w.of_tick(ms(i * 1000), ms(i * 1000 + 900));
        let period = Duration::from_secs(1);
        let facts =
            TickFacts { now: at.into(), period, overrun: false, host_late: false, speedtest_iface: None, scanning: HashSet::new(), scans };
        for (n, (name, role)) in [(WLO, IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)].into_iter().enumerate() {
            let mut s = sample(name, role, !(name == WLO && (3..8).contains(&i)));
            facts.stamp(&mut s);
            let env = Envelope { v: 1, run: "r1".into(), seq: 2 * i + 1 + n as u64, ts: at, mono_ns: 0, rec: Record::Sample(s) };
            lines += &(serde_json::to_string(&env).unwrap() + "\n");
        }
    }
    std::fs::write(dir.join("samples-20270115.jsonl"), lines).unwrap();
    let opts = lw_session::LoadOpts { reclassify: true, ..Default::default() };
    let episodes = lw_session::load(dir, &opts).unwrap().report.episodes;
    episodes.iter().filter(|e| e.iface == WLO).map(|e| format!("{:?} {:?}", e.origin, e.finding.attribution)).collect()
}

/// Review 0825 r2 f1: a scan of another program breaks the Wi-Fi in the first seconds of a session. The listener is
/// open for 1 s then. The report blames this host as in a later second, not the network.
#[test]
fn a_bad_time_in_a_scan_just_after_the_open_is_not_the_network() {
    let result = |w: ScanWatch| wlo1_episodes(tempfile::tempdir().unwrap().path(), &w);
    let just_open = watch();
    just_open.opened(ms(1_000));
    let deaf = watch();
    deaf.set_up(false);
    let known = result(watch());
    assert!(known.len() == 1 && known[0].starts_with("Observer"), "{known:?}");
    assert_eq!(result(just_open), known);
    assert!(result(deaf)[0].starts_with("Network"), "control: the scan decides");
}
