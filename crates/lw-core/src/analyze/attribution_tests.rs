//! One test per scenario A1-A34 of docs/INCIDENT-ATTRIBUTION.md (section 7), plus end-to-end
//! tests through the `Analyzer` for A10, A21, A22, A28 and A31. Masking (section 10, phase 1):
//! M1, M2, M3, M5, M11.

use super::attribution::*;
use super::*;
use crate::classify::is_bad;

mod dns_class;
mod driver_reset_bound;
mod headline_trust;
mod late_ticks;
mod wan_uptime;

const TOL: f64 = 0.01;

fn wifi(ticks: u32) -> IncidentFacts {
    IncidentFacts::new(IfaceRole::Wifi, ticks)
}
fn eth(ticks: u32) -> IncidentFacts {
    IncidentFacts::new(IfaceRole::Ethernet, ticks)
}
/// Ethernet ok: one comparable path, none failed.
fn eth_ok(mut f: IncidentFacts) -> IncidentFacts {
    f.comparable_paths = 1;
    f
}
fn failed(iface: &str, role: IfaceRole, self_traffic: bool) -> OtherFailure {
    OtherFailure { iface: iface.into(), role, self_traffic }
}
/// The other path is out too.
fn both_out(mut f: IncidentFacts) -> IncidentFacts {
    let (name, role) = if f.role == IfaceRole::Wifi { ("eth0", IfaceRole::Ethernet) } else { ("wlo1", IfaceRole::Wifi) };
    f.other_failed = vec![failed(name, role, false)];
    f.comparable_paths = 1;
    f
}
/// `ticks` late ticks of one tick each (1 s, no longer gap).
fn late(f: &mut IncidentFacts, ticks: u32) {
    f.own.overrun = ticks;
    f.own.overrun_ms = u64::from(ticks) * 1000;
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < TOL
}

#[test]
fn a01_scan_covers_short_wifi_drop() {
    let mut f = eth_ok(wifi(4));
    f.own.scan = 3;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverConfirmed, "{r:#?}");
}

#[test]
fn a02_scan_covers_only_part_of_long_outage() {
    let mut f = eth_ok(wifi(40));
    f.own.scan = 3;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::HostAndNetwork, "{r:#?}");
    assert!(near(r.host_s, 5.0), "{r:#?}");
    assert!(near(r.network_s, 35.0), "{r:#?}");
}

/// Task 0204 item 4: the scan base and the scan tail both stand for the time after the last scan
/// tick, so the larger counts, never the sum. (bad Wi-Fi ticks, scan ticks, tail ticks, host s)
#[test]
fn a02b_the_scan_tail_replaces_the_scan_base() {
    for (ticks, scan, tail, host_s) in [(5, 0, 3, 3.0), (8, 2, 3, 5.0), (8, 2, 1, 4.0), (8, 4, 0, 6.0)] {
        let mut f = eth_ok(wifi(ticks));
        (f.own.scan, f.own.scan_tail) = (scan, tail);
        let r = attribute(&f);
        assert!(near(r.host_s, host_s), "scan {scan}, tail {tail}: {r:#?}");
        assert_ne!(r.attribution, Attribution::ObserverConfirmed, "scan {scan}, tail {tail}: {r:#?}");
    }
}

#[test]
fn a03_wifi_scan_cannot_break_ethernet() {
    let mut f = eth_ok(eth(10));
    f.own.scan = 5;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
}

#[test]
fn a04_suspend_explains_both_paths() {
    for f in [wifi(20), eth(20)] {
        let mut f = both_out(f);
        f.suspend_near = true;
        let r = attribute(&f);
        assert_eq!(r.attribution, Attribution::ObserverConfirmed, "{:?}: {r:#?}", f.role);
    }
}

#[test]
fn a05_throttling_with_router_log_is_network() {
    let mut f = wifi(20);
    f.throttled_near = true;
    f.router_hit = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::NetworkDespiteHost, "{r:#?}");
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
}

#[test]
fn a06_two_late_ticks_do_not_excuse_30s_outage() {
    let mut f = eth_ok(wifi(30));
    late(&mut f, 2);
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::NetworkDespiteHost, "{r:#?}");
}

#[test]
fn a07_mostly_late_ticks_confirm_observer() {
    let mut f = eth_ok(wifi(30));
    late(&mut f, 25);
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverConfirmed, "{r:#?}");
}

#[test]
fn a08_own_traffic_on_this_path_only() {
    let mut f = eth_ok(wifi(10));
    f.own.self_traffic = 10;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverConfirmed, "{r:#?}");
}

#[test]
fn a09_clean_path_failing_too_makes_it_mixed() {
    let mut f = both_out(wifi(10));
    f.own.self_traffic = 10;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::HostAndNetwork, "{r:#?}");
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
}

#[test]
fn a10_driver_reset_after_start_is_a_consequence() {
    let mut f = eth_ok(wifi(40));
    f.driver_reset = Some(DriverReset { offset_s: 20.0, cause: None });
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert!(r.evidence.iter().any(|e| e.msg.code == "a_driver_reset_after"), "{r:#?}");
}

/// Review 9 S-C: the reset of a wired or USB adapter (it went away) is not a "Wi-Fi driver"
/// reset; the text is role-neutral, the same in Rust and on the page.
#[test]
fn a11_driver_reset_first_confirms_observer() {
    for f in [wifi(40), eth(40)] {
        let mut f = eth_ok(f);
        f.driver_reset = Some(DriverReset { offset_s: -2.0, cause: None });
        let r = attribute(&f);
        assert_eq!(r.attribution, Attribution::ObserverConfirmed, "{r:#?}");
        let line = r.evidence.iter().find(|e| e.msg.code == "a_driver_reset").expect("the reset line");
        assert!(!line.msg.text.contains("Wi-Fi"), "{:?}: {}", f.role, line.msg.text);
        let page = format!("\"m.a_driver_reset\": \"{}\",", line.msg.text);
        assert!(include_str!("../../../../src/web/ui/src/locale_en.ts").contains(&page), "locale_en.ts: {page}");
        let uk = include_str!("../../../../src/web/ui/src/locale_uk.ts").lines().find(|l| l.contains("\"m.a_driver_reset\":"));
        assert!(uk.is_some_and(|l| !l.contains("Wi-Fi")), "locale_uk.ts: {uk:?}");
    }
}

/// Task 0334, review f1: an "interface gone" alert is stamped by the next tick, after the timer
/// wake: about one tick and a few ms after the start. It is a cause up to 1.5 ticks; two ticks is
/// a consequence. The limit scales with the tick. Without a cause (old file, `other`, index
/// change): 5 s, but never less than 1.5 ticks (task 0335: tick jitter at a 5 s tick).
#[test]
fn a11b_gone_alert_window_is_one_and_a_half_ticks() {
    use HostAlertCause::{Gone, IndexChange, Other};
    let rows = [
        (1.0, 1.003, Some(Gone), true, "tick 1 s, seen by the next tick"),
        (1.0, 2.0, Some(Gone), false, "tick 1 s, two ticks later"),
        (5.0, 5.003, Some(Gone), true, "tick 5 s (Light), seen by the next tick"),
        (5.0, 10.0, Some(Gone), false, "tick 5 s, two ticks later"),
        (0.5, 0.503, Some(Gone), true, "tick 0.5 s, seen by the next tick"),
        (0.5, 1.0, Some(Gone), false, "tick 0.5 s, two ticks later"),
        (1.0, -2.0, Some(Gone), true, "gone before the start"),
        (1.0, 3.0, None, true, "no cause: 5 s window"),
        (5.0, 5.003, None, true, "no cause, tick 5 s, seen by the next tick"),
        (5.0, 7.4, None, true, "no cause, tick 5 s: 1.5 ticks"),
        (5.0, 7.6, None, false, "no cause, tick 5 s: past 1.5 ticks"),
        (1.0, 6.0, None, false, "no cause, tick 1 s: past the 5 s window"),
        (5.0, 5.003, Some(IndexChange), true, "index change, tick 5 s, seen by the next tick"),
        (5.0, 5.003, Some(Other), true, "unknown cause, tick 5 s, seen by the next tick"),
        (1.0, 6.0, Some(IndexChange), false, "index change, tick 1 s: past the 5 s window"),
    ];
    // 12 ticks: within the dose bound of a reset (60 s) at each tick, so only the offset decides.
    for (tick, off, cause, observer, why) in rows {
        let mut f = eth_ok(wifi(12));
        (f.tick_s, f.duration_s) = (tick, 12.0 * tick);
        f.driver_reset = Some(DriverReset { offset_s: off, cause });
        let r = attribute(&f);
        let want = if observer { Attribution::ObserverConfirmed } else { Attribution::Network };
        assert_eq!(r.attribution, want, "{why}: {r:#?}");
    }
}

#[test]
fn a12_power_save_cannot_cause_15s_loss() {
    let mut f = eth_ok(wifi(15));
    f.power_save_on = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::NetworkDespiteHost, "{r:#?}");
    assert_eq!(r.confidence, Confidence::Medium, "{r:#?}");
}

#[test]
fn a13_power_save_explains_2s_drop() {
    let mut f = eth_ok(wifi(2));
    f.power_save_on = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverLikely, "{r:#?}");
}

#[test]
fn a14_short_speed_test_outage_is_observer() {
    let mut f = eth_ok(wifi(8));
    f.own.speedtest = 7;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverConfirmed, "{r:#?}");
}

#[test]
fn a15_both_out_during_speed_test_is_load_incident() {
    let mut f = both_out(wifi(6));
    f.own.speedtest = 6;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::HostAndNetwork, "{r:#?}");
    assert_eq!(r.main_suspect, Some(Suspect::SpeedTest), "{r:#?}");
    // Provoked by the host, failed in the network: both sides get the whole outage.
    assert!(near(r.network_s, 6.0) && near(r.host_s, 6.0), "{r:#?}");
}

#[test]
fn a16_nothing_on_the_host_single_path() {
    let r = attribute(&wifi(30));
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert_eq!(r.confidence, Confidence::Low, "{r:#?}");
}

#[test]
fn a17_scan_with_ap_deauth_is_mixed() {
    let mut f = eth_ok(wifi(12));
    f.own.scan = 3;
    f.ap_disconnect = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::HostAndNetwork, "{r:#?}");
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
    assert!(near(r.host_s, 5.0), "{r:#?}");
}

#[test]
fn a18_low_memory_explains_at_most_15s() {
    let mut f = eth_ok(wifi(20));
    f.low_memory_near = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::HostAndNetwork, "{r:#?}");
    assert!(near(r.host_s, 15.0), "{r:#?}");
    assert!(near(r.network_s, 5.0), "{r:#?}");
}

#[test]
fn a19_throttling_covers_short_outage() {
    let mut f = eth_ok(wifi(4));
    f.throttled_near = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverLikely, "{r:#?}");
}

#[test]
fn a20_weak_hint_does_not_outweigh_two_failing_paths() {
    let mut f = both_out(wifi(6));
    f.throttled_near = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::NetworkDespiteHost, "{r:#?}");
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
}

#[test]
fn a21_router_reboot_is_network() {
    for f in [wifi(90), eth(90)] {
        let mut f = both_out(f);
        f.router_reboot_near = true;
        let r = attribute(&f);
        assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
        assert_eq!(r.confidence, Confidence::High, "{r:#?}");
        assert_eq!(r.network_causes.first(), Some(&NetworkCause::RouterReboot), "{r:#?}");
    }
}

#[test]
fn a22_channel_switch_is_network() {
    let mut f = eth_ok(wifi(6));
    f.channel_switch_near = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
    assert_eq!(r.network_causes.first(), Some(&NetworkCause::ChannelSwitch), "{r:#?}");
    // Review of 0305 f10: a change that only the poll saw (no exact time) is the last cause. A
    // NoIp episode names DHCP first, not the channel.
    let mut f = eth_ok(wifi(6));
    (f.channel_switch_hint, f.no_ip) = (true, true);
    let r = attribute(&f);
    assert_eq!(r.network_causes, [NetworkCause::Dhcp, NetworkCause::ChannelSwitch], "{r:#?}");
}

#[test]
fn a23_roam_is_only_a_hint() {
    let mut f = eth_ok(wifi(3));
    f.roam_near = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert_eq!(r.confidence, Confidence::Medium, "{r:#?}");
    assert!(r.network_causes.contains(&NetworkCause::Roam), "{r:#?}");
}

#[test]
fn a24_roam_does_not_contradict_scan() {
    let mut f = eth_ok(wifi(3));
    f.roam_near = true;
    f.own.scan = 2;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverConfirmed, "{r:#?}");
}

#[test]
fn a25_weak_signal() {
    let mut f = eth_ok(wifi(20));
    f.signal_dbm = Some(-82.0);
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert_eq!(r.confidence, Confidence::Medium, "{r:#?}");
    assert!(r.network_causes.contains(&NetworkCause::WeakSignal), "{r:#?}");
}

#[test]
fn a26_busy_channel() {
    let mut f = eth_ok(wifi(10));
    f.busy_pct = Some(85.0);
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert_eq!(r.confidence, Confidence::Medium, "{r:#?}");
    assert!(r.network_causes.contains(&NetworkCause::BusyChannel), "{r:#?}");
}

#[test]
fn a27_no_ip_is_dhcp() {
    let mut f = eth_ok(wifi(30));
    f.no_ip = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert_eq!(r.confidence, Confidence::Medium, "{r:#?}");
    assert!(r.network_causes.contains(&NetworkCause::Dhcp), "{r:#?}");
}

#[test]
fn a28_short_outage_with_clock_jump_is_observer() {
    for f in [wifi(4), eth(4)] {
        let mut f = both_out(f);
        f.clock_jump_near = true;
        let r = attribute(&f);
        assert_eq!(r.attribution, Attribution::ObserverConfirmed, "{r:#?}");
    }
}

#[test]
fn a29_clock_jump_explains_only_5s_of_60() {
    for f in [wifi(60), eth(60)] {
        let mut f = both_out(f);
        f.clock_jump_near = true;
        let r = attribute(&f);
        assert_eq!(r.attribution, Attribution::NetworkDespiteHost, "{r:#?}");
    }
}

#[test]
fn a30_scan_and_channel_change_is_mixed() {
    let mut f = eth_ok(wifi(8));
    f.own.scan = 3;
    f.channel_switch_near = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::HostAndNetwork, "{r:#?}");
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
    assert!(near(r.host_s, 5.0), "{r:#?}");
    assert!(r.network_causes.contains(&NetworkCause::ChannelSwitch), "{r:#?}");
}

#[test]
fn a31_carrier_loss_on_cable() {
    let mut f = eth_ok(eth(5));
    f.carrier_loss_near = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
    assert_eq!(r.network_causes.first(), Some(&NetworkCause::CarrierLoss), "{r:#?}");
}

#[test]
fn a32_strong_overrun_with_router_log_is_mixed() {
    let mut f = eth_ok(wifi(30));
    late(&mut f, 15);
    f.router_hit = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::HostAndNetwork, "{r:#?}");
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
    assert!(near(r.host_s, 15.0), "{r:#?}");
}

#[test]
fn a33_own_traffic_on_both_paths_is_observer() {
    for f in [wifi(10), eth(10)] {
        let mut f = f;
        let (name, role) = if f.role == IfaceRole::Wifi { ("eth0", IfaceRole::Ethernet) } else { ("wlo1", IfaceRole::Wifi) };
        f.other_failed = vec![failed(name, role, true)];
        f.comparable_paths = 1;
        f.own.self_traffic = 10;
        let r = attribute(&f);
        assert_eq!(r.attribution, Attribution::ObserverConfirmed, "{:?}: {r:#?}", f.role);
    }
}

#[test]
fn a34_power_save_contradicted_by_channel_change() {
    let mut f = eth_ok(wifi(3));
    f.power_save_on = true;
    f.channel_switch_near = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::NetworkDespiteHost, "{r:#?}");
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
    assert!(r.network_causes.contains(&NetworkCause::ChannelSwitch), "{r:#?}");
}

// ---------------------------------------------------------------------------------------------
// host_s rule and observer confidence (section 6).
// ---------------------------------------------------------------------------------------------

#[test]
fn contradicted_suspect_never_leaves_mixed_with_zero_network() {
    // Suspend covers the whole outage, but the router rebooted: contradicted everywhere.
    let mut f = both_out(wifi(20));
    f.suspend_near = true;
    f.router_reboot_near = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::HostAndNetwork, "{r:#?}");
    assert!(r.network_s >= 1.0 - TOL, "{r:#?}");
    assert!(near(r.host_s, 19.0), "{r:#?}");
}

#[test]
fn host_s_ignores_contradicted_suspects() {
    // Scan (5 s) is contradicted by the AP; a strong overrun (15 s) is not.
    let mut f = eth_ok(wifi(30));
    f.own.scan = 3;
    late(&mut f, 15);
    f.ap_disconnect = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::HostAndNetwork, "{r:#?}");
    assert!(near(r.host_s, 15.0) && near(r.network_s, 15.0), "{r:#?}");
}

#[test]
fn observer_confidence_high_strong_covering_comparable_fine() {
    let mut f = eth_ok(wifi(4));
    f.own.scan = 3;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverConfirmed);
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
}

#[test]
fn observer_confidence_medium_strong_without_comparable_path() {
    let mut f = wifi(4);
    f.own.scan = 3;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverConfirmed);
    assert_eq!(r.confidence, Confidence::Medium, "{r:#?}");
    // Strong but not covering the whole outage (overrun 25 of 30): medium too.
    let mut f = eth_ok(wifi(30));
    late(&mut f, 25);
    assert_eq!(attribute(&f).confidence, Confidence::Medium);
}

#[test]
fn observer_confidence_low_for_weak_suspect() {
    let mut f = eth_ok(wifi(4));
    f.throttled_near = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverLikely);
    assert_eq!(r.confidence, Confidence::Low, "{r:#?}");
}

// ---------------------------------------------------------------------------------------------
// End-to-end through the Analyzer.
// ---------------------------------------------------------------------------------------------

fn env(ts: DateTime<Utc>, rec: Record) -> Envelope {
    Envelope { v: 1, run: "r".into(), seq: 0, ts, mono_ns: 0, rec }
}
fn samp(iface: &str, role: IfaceRole, state: PathState, gw_rtt: f64) -> Record {
    Record::Sample(Sample {
        v6: Default::default(),
        iface: iface.into(),
        role,
        link: Some(LinkState::default()),
        gw: Some(if is_bad(state) { ProbeResult::fail("timeout") } else { ProbeResult::ok(gw_rtt) }),
        isp: None,
        net: MultiResult { ok: if is_bad(state) { 0 } else { 3 }, of: 3, rtt_ms: Some(15.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: None,
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    })
}

fn t0() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

/// 300 s of samples; `wifi_bad` and `eth_bad` are second ranges with state `bad`.
fn run(wifi_bad: std::ops::Range<i64>, eth_bad: std::ops::Range<i64>, bad: PathState, extra: Vec<(i64, Record)>) -> Report {
    let mut a = Analyzer::new(Opts::default());
    for i in 0..300 {
        let t = t0() + Duration::seconds(i);
        let w = if wifi_bad.contains(&i) { bad } else { PathState::Ok };
        let e = if eth_bad.contains(&i) { bad } else { PathState::Ok };
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, w, 3.0)));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, e, 1.0)));
    }
    for (sec, rec) in extra {
        a.push(&env(t0() + Duration::seconds(sec), rec));
    }
    a.finish(&[])
}

fn ep<'a>(r: &'a Report, iface: &str) -> &'a Episode {
    let v: Vec<&Episode> = r.episodes.iter().filter(|e| e.iface == iface).collect();
    assert_eq!(v.len(), 1, "{iface}: {:#?}", r.episodes);
    v[0]
}

/// Task 0334 (review 9 S-B): a real AP outage on Wi-Fi from 100 s, Ethernet fine, and a driver
/// reset of `wlo1` at `at` s. An "interface gone" alert has an exact time: it is a cause only up
/// to 1.5 ticks after the start (a dongle pulled at 103 s is a consequence, and the outage stays
/// in the network totals). An index change, an unknown cause and an old alert without a cause
/// keep max(5 s, 1.5 ticks); this test uses a 1 s tick, so that is 5 s.
#[test]
fn a_gone_alert_is_a_cause_only_within_one_and_a_half_ticks_of_the_start() {
    let rows = [
        (103, Some(HostAlertCause::Gone), Attribution::Network, "dongle pulled 3 s into a real outage"),
        (100, Some(HostAlertCause::Gone), Attribution::ObserverConfirmed, "gone at the episode start"),
        (101, Some(HostAlertCause::Gone), Attribution::ObserverConfirmed, "gone one tick after the start"),
        (103, Some(HostAlertCause::IndexChange), Attribution::ObserverConfirmed, "index change: 5 s window"),
        (103, None, Attribution::ObserverConfirmed, "old alert without a cause: as before"),
        (103, Some(HostAlertCause::Other), Attribution::ObserverConfirmed, "unknown cause: 5 s window"),
    ];
    for (at, cause, want, why) in rows {
        let alert =
            EventKind::HostAlert { alert: HostAlertKind::DriverReset, detail: "wlo1: reset".into(), iface: Some("wlo1".into()), cause };
        let r = run(100..140, 0..0, PathState::LanDown, vec![(at, Record::Event(alert))]);
        let f = &ep(&r, "wlo1").finding;
        assert_eq!(f.attribution, want, "{why}: {f:#?}");
        let network = u32::from(want == Attribution::Network);
        assert_eq!((r.network_incidents, r.observer_incidents), (network, 1 - network), "{why}");
    }
}

#[test]
fn a10_e2e_driver_reset_after_start() {
    let r = run(
        100..140,
        0..0,
        PathState::LanDown,
        vec![(120, Record::Event(EventKind::host_alert(HostAlertKind::DriverReset, "wlo1: kernel ifindex changed 3 -> 7", None)))],
    );
    let f = &ep(&r, "wlo1").finding;
    assert_eq!(f.attribution, Attribution::Network, "{f:#?}");
    assert!(f.evidence.iter().any(|e| e.msg.code == "a_driver_reset_after"), "{f:#?}");
}

#[test]
fn a21_e2e_router_reboot() {
    let router = |up| Record::Router(RouterSample { uptime_s: Some(up), ..Default::default() });
    let r = run(100..190, 100..190, PathState::LanDown, vec![(50, router(5000)), (150, router(20))]);
    for iface in ["wlo1", "eth0"] {
        let f = &ep(&r, iface).finding;
        assert_eq!(f.attribution, Attribution::Network, "{iface}: {f:#?}");
        assert_eq!(f.confidence, Confidence::High, "{iface}: {f:#?}");
        assert_eq!(f.network_causes.first(), Some(&NetworkCause::RouterReboot), "{iface}: {f:#?}");
    }
}

#[test]
fn a22_e2e_channel_switch() {
    let r = run(
        100..106,
        0..0,
        PathState::LanDown,
        vec![(
            101,
            Record::Event(EventKind::ChannelChange { iface: "wlo1".into(), from_mhz: Some(5180), to_mhz: Some(5500), not_before: None }),
        )],
    );
    let f = &ep(&r, "wlo1").finding;
    assert_eq!(f.attribution, Attribution::Network, "{f:#?}");
    assert_eq!(f.confidence, Confidence::High, "{f:#?}");
    assert_eq!(f.network_causes.first(), Some(&NetworkCause::ChannelSwitch), "{f:#?}");
}

#[test]
fn a28_e2e_clock_jump() {
    let r = run(
        100..104,
        100..104,
        PathState::LanDown,
        vec![(101, Record::Event(EventKind::ClockJump { wall_delta_s: 30.0, mono_delta_s: 1.0 }))],
    );
    for iface in ["wlo1", "eth0"] {
        let f = &ep(&r, iface).finding;
        assert_eq!(f.attribution, Attribution::ObserverConfirmed, "{iface}: {f:#?}");
    }
}

#[test]
fn a31_e2e_carrier_loss() {
    let up = LinkState { present: true, up: true, carrier: true, ..Default::default() };
    let down = LinkState { present: true, up: true, carrier: false, ..Default::default() };
    let r = run(
        0..0,
        100..105,
        PathState::LanDown,
        vec![(100, Record::Event(EventKind::LinkChange { iface: "eth0".into(), from: up, to: down }))],
    );
    let f = &ep(&r, "eth0").finding;
    assert_eq!(f.attribution, Attribution::Network, "{f:#?}");
    assert_eq!(f.confidence, Confidence::High, "{f:#?}");
    assert_eq!(f.network_causes.first(), Some(&NetworkCause::CarrierLoss), "{f:#?}");
}

fn blinded_elements(r: &Finding) -> Vec<Element> {
    r.blinded.iter().map(|b| b.element).collect()
}

#[test]
fn m01_busy_channel_blinds_router_and_line() {
    let mut f = wifi(20);
    f.busy_pct = Some(90.0);
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Inconclusive, "{r:#?}");
    assert_eq!(r.confidence, Confidence::Low, "{r:#?}");
    assert_eq!(blinded_elements(&r), vec![Element::Router, Element::Line], "{r:#?}");
    assert!(r.blinded.iter().all(|b| b.by == BlindCause::BusyChannel), "{r:#?}");
    assert!(r.flip.is_some(), "{r:#?}");
    assert!(near(r.network_s, 20.0), "{r:#?}");
}

#[test]
fn m01_busy_channel_blinds_a_host_and_network_finding_too() {
    // Throttling explains a part of the 60 s drop (host and network); the busy channel still
    // hides whether the router or the line failed.
    let mut f = wifi(60);
    f.throttled_near = true;
    assert_eq!(attribute(&f).attribution, Attribution::HostAndNetwork);
    f.busy_pct = Some(80.0);
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Inconclusive, "{r:#?}");
    assert_eq!(r.confidence, Confidence::Low, "{r:#?}");
    assert_eq!(blinded_elements(&r), vec![Element::Router, Element::Line], "{r:#?}");
}

#[test]
fn m01_e2e_single_wifi_busy_channel_and_throttling_is_inconclusive() {
    let mut a = Analyzer::new(Opts::default());
    for i in 0..300 {
        let t = t0() + Duration::seconds(i);
        let w = if (100..160).contains(&i) { PathState::LanDown } else { PathState::Ok };
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, w, 3.0)));
        if i % 10 == 0 {
            let load = ChannelLoad {
                iface: "wlo1".into(),
                freq_mhz: 5180,
                noise_dbm: None,
                busy_pct: 80.0,
                rx_pct: Some(10.0),
                tx_pct: Some(1.0),
                interval_ms: 10_000,
            };
            a.push(&env(t, Record::ChannelLoad(load)));
        }
        if (100..112).contains(&i) {
            a.push(&env(t, Record::Host(HostSample { throttled: true, ..Default::default() })));
        }
    }
    let r = a.finish(&[]);
    let f = &ep(&r, "wlo1").finding;
    assert_eq!(f.attribution, Attribution::Inconclusive, "{f:#?}");
    assert_eq!(r.network_incidents, 0, "{:#?}", r.incidents);
    assert_eq!(r.inconclusive_incidents, 1);
}

#[test]
fn m02_healthy_ethernet_unblinds() {
    let mut f = eth_ok(wifi(20));
    f.busy_pct = Some(90.0);
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert!(r.blinded.is_empty(), "{r:#?}");
    assert_eq!(r.network_causes.first(), Some(&NetworkCause::BusyChannel), "{r:#?}");
}

#[test]
fn m03_weak_signal_blinds_router_and_line() {
    // One path (no comparable path), so nothing independent unblinds. Exactly -75 dBm is weak
    // (task 0293, `limits::is_weak_signal`); -74 dBm is in m11.
    for dbm in [-86.0, -75.0] {
        let mut f = wifi(20);
        f.signal_dbm = Some(dbm);
        let r = attribute(&f);
        assert_eq!(r.attribution, Attribution::Inconclusive, "{dbm} dBm: {r:#?}");
        assert_eq!(blinded_elements(&r), vec![Element::Router, Element::Line], "{dbm} dBm: {r:#?}");
        assert!(r.blinded.iter().all(|b| b.by == BlindCause::WeakSignal), "{dbm} dBm: {r:#?}");
    }
}

#[test]
fn m05_unsynced_clock_ignores_router_log() {
    // The router log line is not counter-evidence: the strong overrun is not contradicted.
    let mut f = eth_ok(wifi(30));
    late(&mut f, 25);
    f.router_hit = true;
    f.clock_unsynced = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::ObserverConfirmed, "{r:#?}");
    // A network result: the log line does not raise confidence and is noted as blind.
    let mut f = wifi(20);
    f.router_hit = true;
    f.clock_unsynced = true;
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert_eq!(r.confidence, Confidence::Low, "{r:#?}");
    assert!(!r.network_causes.contains(&NetworkCause::RouterLog), "{r:#?}");
    assert_eq!(r.blinded.len(), 1, "{r:#?}");
    assert_eq!((r.blinded[0].element, r.blinded[0].by), (Element::Line, BlindCause::ClockUnsynced), "{r:#?}");
    // With a synchronized clock the same log line counts.
    f.clock_unsynced = false;
    let r = attribute(&f);
    assert_eq!(r.confidence, Confidence::High, "{r:#?}");
    assert!(r.blinded.is_empty(), "{r:#?}");
}

#[test]
fn m11_small_conditions_never_blind() {
    // 2 of 30 ticks late, a moderately busy channel and a usable signal: nothing is blinded.
    let mut f = wifi(30);
    late(&mut f, 2);
    f.busy_pct = Some(40.0);
    f.signal_dbm = Some(-60.0);
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::NetworkDespiteHost, "{r:#?}");
    assert!(r.blinded.is_empty(), "{r:#?}");
    // Just below each threshold.
    let mut f = wifi(30);
    f.busy_pct = Some(69.9);
    f.signal_dbm = Some(-74.0);
    let r = attribute(&f);
    assert_eq!(r.attribution, Attribution::Network, "{r:#?}");
    assert!(r.blinded.is_empty(), "{r:#?}");
}

#[test]
fn host_and_network_is_written_by_its_new_name_and_read_by_the_old_one() {
    assert_eq!(serde_json::to_string(&Attribution::HostAndNetwork).unwrap(), "\"host_and_network\"");
    for name in ["\"host_and_network\"", "\"mixed\""] {
        assert_eq!(serde_json::from_str::<Attribution>(name).unwrap(), Attribution::HostAndNetwork, "{name}");
    }
    // The layer verdict `Verdict::Mixed` keeps its own name and is another type.
    assert_eq!(serde_json::to_string(&crate::model::Verdict::Mixed).unwrap(), "\"mixed\"");
}
