//! Unit tests of stage `context`.

use super::super::fixtures::{episode, t0, tracked};
use super::*;
use crate::analyze::accs::{IfAcc, parts};

fn at(s: i64) -> DateTime<Utc> {
    t0() + Duration::seconds(s)
}

fn codes(ep: &Episode) -> Vec<&str> {
    ep.context_msg.iter().map(|m| m.code.as_str()).collect()
}

/// Annotate one Wi-Fi episode at t0+1000 (8 s) with the given inputs.
fn annotated(
    events: Vec<(DateTime<Utc>, EventKind)>,
    ifs: BTreeMap<String, IfAcc>,
    speedtests: Vec<(DateTime<Utc>, String)>,
    router_log: Vec<RouterLine>,
) -> Episode {
    let mut eps = vec![tracked(episode("wlo1", IfaceRole::Wifi, 1000, 8, PathState::LanDown))];
    let inp = ContextInput {
        events: &events,
        links: parts(&ifs, |a| &a.link),
        radios: parts(&ifs, |a| &a.radio),
        speedtests: &speedtests,
        router_log: &router_log,
        lan_samples: &[],
        context_s: 60,
        tz: utc(),
    };
    annotate(&mut eps, &inp);
    eps.remove(0).0
}

#[test]
fn events_of_this_interface_and_of_the_host_become_notes() {
    let ev = vec![
        (at(990), EventKind::Roam { iface: "wlo1".into(), from_bssid: Some("aa".into()), to_bssid: None, not_before: None }),
        (at(995), EventKind::Roam { iface: "wlan1".into(), from_bssid: None, to_bssid: None, not_before: None }),
        (at(1001), EventKind::SuspendGap { secs: 12.0 }),
        (at(1002), EventKind::host_alert(HostAlertKind::LowMemory, "mem 97%", None)),
        (at(2000), EventKind::ClockJump { wall_delta_s: 3.0, mono_delta_s: 0.0 }),
    ];
    let ep = annotated(ev, BTreeMap::new(), vec![], vec![]);
    assert_eq!(codes(&ep), ["c_roam", "c_suspend", "c_host"], "other interface and far events are skipped");
    assert!(ep.context[0].ends_with("roamed aa → ?"), "{:?}", ep.context);
    assert_eq!(ep.context.len(), ep.context_msg.len(), "text and message stay in step");
}

#[test]
fn disconnect_note_names_the_initiator() {
    let disc = |by_ap: Option<bool>, timed_out: bool| EventKind::WifiDisconnect {
        iface: "wlo1".into(),
        bssid: None,
        reason_code: Some(3),
        reason: None,
        by_ap,
        timed_out,
    };
    let code = |by_ap, timed_out| {
        let ep = annotated(vec![(at(1000), disc(by_ap, timed_out))], BTreeMap::new(), vec![], vec![]);
        ep.context_msg[0].code.clone()
    };
    assert_eq!(code(Some(true), false), "c_disc_ap");
    assert_eq!(code(Some(false), false), "c_disc_client");
    assert_eq!(code(None, true), "c_disc_timeout");
    assert_eq!(code(None, false), "c_disc_unknown");
}

#[test]
fn speed_test_note_counts_a_test_that_started_shortly_before_the_window() {
    let near = annotated(vec![], BTreeMap::new(), vec![(at(1000 - 60 - SPEEDTEST_LEAD_S), "wlo1".into())], vec![]);
    assert_eq!(codes(&near), ["c_speedtest"]);
    let far = annotated(vec![], BTreeMap::new(), vec![(at(1000 - 60 - SPEEDTEST_LEAD_S - 1), "wlo1".into())], vec![]);
    assert!(codes(&far).is_empty());
}

#[test]
fn signal_drop_and_busy_channel_need_a_clear_departure_from_the_usual() {
    // Usual -60 dBm; -75 dBm near the episode. Usual busy 20 %; 90 % near the episode.
    let a = IfAcc {
        radio: RadioAcc {
            signal: (0..20).map(|i| (at(i * 10), -60)).chain([(at(1004), -75)]).collect(),
            busy: (0..20).map(|i| (at(i * 10), 20.0)).chain([(at(1004), 90.0)]).collect(),
            ..Default::default()
        },
        ..Default::default()
    };
    let ifs = BTreeMap::from([("wlo1".to_string(), a)]);
    let ep = annotated(vec![], ifs, vec![], vec![]);
    assert_eq!(codes(&ep), ["c_signal", "c_busy"]);
    assert!(ep.context[0].contains("-75"));

    let calm = IfAcc {
        radio: RadioAcc {
            signal: (0..20).map(|i| (at(i * 10), -60)).chain([(at(1004), -66)]).collect(),
            busy: (0..20).map(|i| (at(i * 10), 20.0)).chain([(at(1004), 50.0)]).collect(),
            ..Default::default()
        },
        ..Default::default()
    };
    let ep = annotated(vec![], BTreeMap::from([("wlo1".to_string(), calm)]), vec![], vec![]);
    assert!(codes(&ep).is_empty(), "6 dB and 50 % busy are inside the normal wobble: {:?}", ep.context);
}

#[test]
fn other_wifi_that_stayed_up_is_noted_with_its_bands() {
    let mut other = IfAcc { link: LinkAcc { role: Some(IfaceRole::Wifi), ticks: 100, ..Default::default() }, ..Default::default() };
    other.radio.bands.insert("5 GHz".into(), Default::default());
    let eth = IfAcc { link: LinkAcc { role: Some(IfaceRole::Ethernet), ticks: 100, ..Default::default() }, ..Default::default() };
    let ifs = BTreeMap::from([("wlan1".to_string(), other), ("eth0".to_string(), eth)]);
    let ep = annotated(vec![], ifs, vec![], vec![]);
    assert_eq!(codes(&ep), ["c_other_wifi"], "a wired path is not a Wi-Fi witness");
    assert!(ep.context[0].contains("wlan1 (5 GHz)"), "{:?}", ep.context);
}

#[test]
fn other_wifi_that_failed_at_the_same_time_is_no_witness() {
    // wlo1 fails at 1000..1008. The wlan1 episodes come in no order; only one that overlaps
    // wlo1 removes the note, also when it began long before and a short one sits inside it.
    let ifs = BTreeMap::from([(
        "wlan1".to_string(),
        IfAcc { link: LinkAcc { role: Some(IfaceRole::Wifi), ticks: 100, ..Default::default() }, ..Default::default() },
    )]);
    let ep = episode("wlo1", IfaceRole::Wifi, 1000, 8, PathState::LanDown);
    let other = |s, d| tracked(episode("wlan1", IfaceRole::Wifi, s, d, PathState::LanDown));
    let notes = |eps: &[Tracked]| other_wifi_notes(&ep, &bad_spans(eps), &parts(&ifs, |a| &a.link), &parts(&ifs, |a| &a.radio)).len();
    assert_eq!(notes(&[other(5000, 8), other(990, 10)]), 1, "ends when wlo1 starts");
    assert_eq!(notes(&[other(5000, 8), other(950, 10), other(900, 200)]), 0, "a long earlier episode covers it");
}

#[test]
fn router_log_line_near_the_episode_is_a_note_and_a_match() {
    let line = |s: i64| RouterLine { ts: at(s), priority: "Critical".into(), text: "SYNC Timing Synchronization failure".into() };
    let ep = annotated(vec![], BTreeMap::new(), vec![], vec![line(1000 + 60 + ROUTER_LOG_WINDOW_S), line(5000)]);
    assert_eq!(codes(&ep), ["c_router_log"]);

    let eps = [tracked(episode("wlo1", IfaceRole::Wifi, 1000, 8, PathState::LanDown))];
    let m = router_log_matches(&eps, &[line(1010), line(5000)], utc());
    assert!(m[0].contains("matches wlo1 episode at"), "{}", m[0]);
    assert!(m[1].ends_with("no outage seen by linkwatch"), "{}", m[1]);
}

#[test]
fn lan_devices_note_needs_a_baseline_and_a_clear_jump() {
    let ls = |s: i64, arp: u32| (at(s), LanSample { arp_alive: arp, ..Default::default() });
    let mut samples: Vec<_> = (0..6).map(|i| ls(i * 100, 10)).collect();
    samples.push(ls(1004, 40));
    samples.sort_by_key(|(t, _)| *t);
    let base = lan_baseline(&samples);
    assert_eq!(base, Some(10.0));
    let ep = episode("wlo1", IfaceRole::Wifi, 1000, 8, PathState::LanDown);
    assert!(lan_note(&ep, &samples, base).expect("note").text.contains("40"));
    assert!(lan_note(&ep, &samples[..3], lan_baseline(&samples[..3])).is_none(), "three samples are no baseline");
}

#[test]
fn notices_list_gaps_restarts_drops_and_security_events() {
    let start = |g: Option<f64>| EventKind::Start { version: "x".into(), gap_s: g, boot_id: "b".into(), prev_boot_id: None };
    let events = [
        (at(0), start(Some(3.0))),
        (at(10), start(Some(90.0))),
        (at(20), EventKind::SuspendGap { secs: 30.0 }),
        (at(30), EventKind::TaskRestart { task: "wifi".into(), error: "boom".into() }),
        (at(40), EventKind::DroppedRecords { count: 7 }),
        (at(50), EventKind::Security { detector: "arp".into(), severity: "warn".into(), iface: None, detail: "new gateway MAC".into() }),
    ];
    let n = notices(&[], &events, &[], utc());
    assert_eq!(n.monitor_gaps.len(), 4, "a 3 s restart gap is not listed: {:?}", n.monitor_gaps);
    assert!(n.monitor_gaps[0].ends_with("monitor was not running for 90s"));
    assert!(n.monitor_gaps[1].ends_with("host suspended 30s"));
    assert!(n.monitor_gaps[2].ends_with("task wifi restarted: boom"));
    assert!(n.monitor_gaps[3].ends_with("7 records dropped"));
    assert_eq!(n.security_events.len(), 1);
    assert!(n.security_events[0].ends_with("[warn] arp (-): new gateway MAC"));
    assert!(n.router_log_matches.is_empty());
    assert_eq!(n.last_dhcp_server_change, None, "an ARP event is no DHCP change");
}

#[test]
fn notices_keep_the_time_of_the_last_dhcp_server_change() {
    let rogue = |detail: &str| EventKind::Security {
        detector: "rogue_gateway".into(),
        severity: "high".into(),
        iface: Some("eth0".into()),
        detail: detail.into(),
    };
    let dhcp = |s| (at(s), rogue("DHCP server changed from 192.0.2.1 to 192.0.2.9"));
    let gateway = |s| (at(s), rogue("default gateway changed from 192.0.2.1 to 192.0.2.9"));
    // (row, events, second of the last DHCP server change)
    type Row = (&'static str, Vec<(DateTime<Utc>, EventKind)>, Option<i64>);
    let rows: [Row; 3] = [
        ("the later of two changes", vec![dhcp(10), dhcp(40)], Some(40)),
        ("a changed gateway IP is no DHCP change", vec![dhcp(10), gateway(40)], Some(10)),
        ("only a gateway change", vec![gateway(40)], None),
    ];
    for (row, events, want) in rows {
        assert_eq!(notices(&[], &events, &[], utc()).last_dhcp_server_change, want.map(at), "{row}");
    }
}

/// ADR 0011 (task 0332): an episode that starts at the first tick of its path after a named
/// monitor gap is cut at its start: blind `timing` by `monitor_gap`, confidence at most medium.
#[test]
fn an_episode_at_the_first_tick_after_a_monitor_gap_is_cut_at_its_start() {
    let start = |g: f64| EventKind::Start { version: "x".into(), gap_s: Some(g), boot_id: "b".into(), prev_boot_id: None };
    let suspend = |secs: f64| EventKind::SuspendGap { secs };
    let run1 = (at(900), at(989));
    // (row, gap event, coverage spans of the path, observer finding, cut)
    let rows = [
        ("first tick after a restart", (at(1000), start(11.0)), vec![run1, (at(1000), at(1010))], false, true),
        ("first tick after a host suspend", (at(1001), suspend(11.0)), vec![run1, (at(1000), at(1010))], false, true),
        ("a fine tick after the gap saw the outage begin", (at(999), start(11.0)), vec![run1, (at(999), at(1010))], false, false),
        ("a restart of exactly 5 s is no named gap", (at(1000), start(5.0)), vec![run1, (at(1000), at(1010))], false, false),
        (
            "a suspend that starts after the episode start does not cut it",
            (at(1003), suspend(2.0)),
            vec![run1, (at(1000), at(1010))],
            false,
            false,
        ),
        ("a short gap inside one coverage span", (at(1000), start(6.0)), vec![(at(900), at(1010))], false, true),
        (
            "a one-tick span at exactly the gap begin is the last tick before the gap",
            (at(1000), start(11.0)),
            vec![(at(900), at(987)), (at(989), at(989)), (at(1000), at(1010))],
            false,
            true,
        ),
        ("a restart of 3 s is no named gap", (at(1000), start(3.0)), vec![run1, (at(1000), at(1010))], false, false),
        ("the gap ends before the span before", (at(950), start(11.0)), vec![run1, (at(1000), at(1010))], false, false),
        ("the path is first seen long after the gap", (at(900), start(20.0)), vec![(at(1000), at(1010))], false, false),
        ("an observer finding stays", (at(1000), start(11.0)), vec![run1, (at(1000), at(1010))], true, false),
    ];
    for (row, gap, coverage, observer, cut) in rows {
        let mut ep = episode("eth0", IfaceRole::Ethernet, 1000, 2, PathState::WanDown);
        ep.finding.confidence = attribution::Confidence::High;
        if observer {
            ep.finding.attribution = attribution::Attribution::ObserverConfirmed;
        }
        let mut ifs = BTreeMap::new();
        ifs.insert("eth0".to_string(), IfAcc::default());
        ifs.get_mut("eth0").unwrap().link.coverage = coverage;
        let events = [gap];
        let inp = ContextInput {
            events: &events,
            links: parts(&ifs, |a| &a.link),
            radios: parts(&ifs, |a| &a.radio),
            speedtests: &[],
            router_log: &[],
            lan_samples: &[],
            context_s: 60,
            tz: utc(),
        };
        let mut eps = vec![tracked(ep)];
        annotate(&mut eps, &inp);
        let f = &eps[0].0.finding;
        let blinds: Vec<_> = f.blinded.iter().map(|b| (b.element, b.by, b.msg.text.as_str())).collect();
        if cut {
            let secs = match &events[0].1 {
                EventKind::Start { gap_s, .. } => gap_s.unwrap_or_default(),
                EventKind::SuspendGap { secs } => *secs,
                _ => 0.0,
            };
            let text =
                format!("The monitor did not run for {secs:.0} s before this outage: its real start and its first state are not known.");
            let text = text.as_str();
            assert_eq!(blinds, [(attribution::Element::Timing, attribution::BlindCause::MonitorGap, text)], "{row}");
            assert_eq!(f.confidence, attribution::Confidence::Medium, "{row}");
        } else {
            assert!(blinds.is_empty(), "{row}: {blinds:?}");
            assert_eq!(f.confidence, attribution::Confidence::High, "{row}");
        }
    }
}
