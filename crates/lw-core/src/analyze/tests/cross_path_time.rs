//! Cross-path facts are per time, the same in the report as in the live loop and in
//! `--reclassify`: the ISP hop is known in a run from its first answer after the last change of
//! the hop address (`analyze::hop`), and another path is a witness only when it was present
//! during the episode.
use super::*;
use crate::analyze::reclassify::Reclassifier;
use std::net::Ipv4Addr;
use std::ops::Range;

fn link_ok() -> LinkState {
    LinkState {
        v6: Default::default(),
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(Ipv4Addr::new(192, 0, 2, 5)),
        prefix_len: Some(24),
        gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
        rx_bytes: 0,
        tx_bytes: 0,
    }
}

/// One tick of `iface`: the gateway answers; the internet does not during the outage; the ISP
/// hop fails during the outage and answers after it.
pub(super) fn tick(sec: i64, iface: &str, role: IfaceRole, outage: bool) -> Envelope {
    let probe = |ok: bool| if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
    let s = Sample {
        v6: Default::default(),
        iface: iface.into(),
        role,
        link: Some(link_ok()),
        gw: Some(probe(true)),
        isp: Some(probe(!outage)),
        net: MultiResult { ok: if outage { 0 } else { 3 }, of: 3, rtt_ms: (!outage).then_some(15.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: if outage { PathState::WanDown } else { PathState::Ok },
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
    };
    env(DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap(), Record::Sample(s))
}

/// Both paths `WanDown` for the first 10 minutes; the ISP hop answers first after that.
fn report(reclassify: bool) -> Report {
    let mut rc = Reclassifier::new(crate::model::Classify::default());
    let mut a = Analyzer::new(Opts::default());
    for sec in 0..900 {
        for (iface, role) in [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)] {
            let mut e = tick(sec, iface, role, sec < 600);
            if reclassify {
                rc.apply(&mut e);
            }
            a.push(&e);
        }
    }
    a.finish(&[])
}

#[test]
fn an_outage_before_the_first_isp_answer_is_an_upstream_problem_recorded_and_reclassified() {
    for reclassify in [false, true] {
        let r = report(reclassify);
        assert!(!r.episodes.is_empty(), "reclassify {reclassify}: {:#?}", r.episodes);
        for e in &r.episodes {
            assert_eq!(e.state, PathState::WanDown, "reclassify {reclassify}: {e:#?}");
            assert_eq!(e.cause, Verdict::UpstreamProblem, "reclassify {reclassify}: {e:#?}");
        }
        assert_eq!(r.incidents.get("upstream_problem"), Some(&1), "reclassify {reclassify}: {:?}", r.incidents);
    }
}

/// Run `r1`: 5 minutes, both paths fine, the ISP hop answers. Run `r2` (a restart): the hop never
/// answers; both paths lose the internet for 2 minutes, recorded as `down`.
fn two_runs(down: PathState, reclassify: bool) -> Report {
    let mut rc = Reclassifier::new(crate::model::Classify::default());
    let mut a = Analyzer::new(Opts::default());
    for sec in 0..600 {
        for (iface, role) in [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)] {
            let outage = (400..520).contains(&sec);
            let mut e = tick(sec, iface, role, outage);
            if sec >= 300 {
                e.run = "r2".into();
                if let Record::Sample(s) = &mut e.rec {
                    s.isp = Some(ProbeResult::fail("timeout"));
                    s.state = if outage { down } else { PathState::Ok };
                }
            }
            if reclassify {
                rc.apply(&mut e);
            }
            a.push(&e);
        }
    }
    a.finish(&[])
}

/// The hop seen in an earlier run is not known in the next one: the default analysis and
/// `--reclassify` agree with the live loop, also for an `isp_down` recorded by an older version.
#[test]
fn an_isp_hop_seen_only_in_an_earlier_run_is_not_known_in_the_next_run() {
    for down in [PathState::WanDown, PathState::IspDown] {
        for reclassify in [false, true] {
            let r = two_runs(down, reclassify);
            assert_eq!(r.episodes.len(), 2, "{down:?}, reclassify {reclassify}: {:#?}", r.episodes);
            for e in &r.episodes {
                assert_eq!(e.state, PathState::WanDown, "{down:?}, reclassify {reclassify}: {e:#?}");
                assert_eq!(e.cause, Verdict::UpstreamProblem, "{down:?}, reclassify {reclassify}: {e:#?}");
            }
        }
    }
}

/// Path presence is per time: a cable that appears on day 3 is no witness for a Wi-Fi outage on
/// day 1 (both Wi-Fi ticks and cable ticks exist in the session, but not at the same time).
#[test]
fn a_path_that_appears_later_is_no_witness_for_an_earlier_outage() {
    let mut a = Analyzer::new(Opts::default());
    let day = 86_400;
    for sec in 0..600 {
        let mut wifi = tick(sec, "wlo1", IfaceRole::Wifi, (100..160).contains(&sec));
        if let Record::Sample(s) = &mut wifi.rec {
            s.isp = Some(ProbeResult::ok(5.0));
        }
        a.push(&wifi);
        a.push(&tick(2 * day + sec, "eth0", IfaceRole::Ethernet, false));
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    // No witness: the cause comes from the Wi-Fi episode alone (ADR 0010). The gateway and the
    // ISP hop answered in every bad tick, so it names the layer; a witness would make it `WifiProblem`.
    let e = &r.episodes[0];
    assert!(e.one_path, "{e:#?}");
    assert_eq!(e.cause, Verdict::InternetProblem, "{e:#?}");
}

/// One run. Hop A answers for 100 s; then discovery sets hop B (the live loop writes the note
/// `isp hop B (was Some(A))`), and B answers first at 400 s. Both paths lose the internet at
/// 200..320 s; the live loop records `wan_down` there, because B is not known yet. The note
/// comes in time order, as the session loader gives it (`session::by_time`).
fn new_hop_in_the_run(reclassify: bool) -> Report {
    let mut rc = Reclassifier::new(crate::model::Classify::default());
    let mut a = Analyzer::new(Opts::default());
    let note = env(
        DateTime::from_timestamp(1_800_000_100, 500_000_000).unwrap(),
        Record::Event(EventKind::Note {
            text: crate::analyze::hop::change_note(Ipv4Addr::new(198, 51, 100, 9), Some(Ipv4Addr::new(198, 51, 100, 1))),
        }),
    );
    let mut feed = |e: &mut Envelope| {
        if reclassify {
            rc.apply(e);
        }
        a.push(e);
    };
    for sec in 0..600 {
        if sec == 101 {
            feed(&mut note.clone());
        }
        for (iface, role) in [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)] {
            let outage = (200..320).contains(&sec);
            let mut e = tick(sec, iface, role, outage);
            if let Record::Sample(s) = &mut e.rec {
                s.isp = Some(if !(100..400).contains(&sec) { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") });
            }
            feed(&mut e);
        }
    }
    a.finish(&[])
}

/// A new hop address from discovery is not known until it answers, as in the live loop
/// (`run/tick/hop.rs`): the answers of the old hop say nothing about it.
#[test]
fn a_new_hop_address_in_the_run_is_not_known_until_it_answers() {
    for reclassify in [false, true] {
        let r = new_hop_in_the_run(reclassify);
        assert_eq!(r.episodes.len(), 2, "reclassify {reclassify}: {:#?}", r.episodes);
        for e in &r.episodes {
            assert_eq!(e.state, PathState::WanDown, "reclassify {reclassify}: {e:#?}");
            assert_eq!(e.cause, Verdict::UpstreamProblem, "reclassify {reclassify}: {e:#?}");
        }
    }
}

/// After a backward clock step, run `r2` covers the same time as run `r1`. The hop answered in
/// `r1` only; both paths lose the internet in `r2`. The answer of `r1` does not count for `r2`
/// (task 0156 item 2: the hop is looked up by run, not by time).
#[test]
fn a_run_that_overlaps_an_earlier_run_in_time_keeps_its_own_hop_answer() {
    let mut a = Analyzer::new(Opts::default());
    let paths = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];
    for sec in 0..600 {
        for (iface, role) in paths {
            a.push(&tick(sec, iface, role, false));
        }
    }
    for sec in 200..500 {
        for (iface, role) in paths {
            let mut e = tick(sec, iface, role, (300..420).contains(&sec));
            e.run = "r2".into();
            if let Record::Sample(s) = &mut e.rec {
                s.isp = Some(ProbeResult::fail("timeout"));
            }
            a.push(&e);
        }
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 2, "{:#?}", r.episodes);
    for e in &r.episodes {
        assert_eq!((e.state, e.cause), (PathState::WanDown, Verdict::UpstreamProblem), "{e:#?}");
    }
}

/// Task 0324. Run `r1`: both paths fine for 100 s. At 100..105 the router fails: `wlo1` loses the
/// internet while its gateway answers, `eth0` loses carrier. Restart at 105; in run `r2` `eth0`
/// has no carrier at 106 and gets it back at 107. The cable lost link with the outage, so it
/// witnesses against the router, as in the live loop of `r1`: no layer beyond the router.
fn restart_after_link_loss(reclassify: bool) -> Report {
    let mut rc = Reclassifier::new(crate::model::Classify::default());
    let mut a = Analyzer::new(Opts::default());
    for sec in (0..105).chain(106..200) {
        let outage = (100..105).contains(&sec);
        let mut wifi = tick(sec, "wlo1", IfaceRole::Wifi, outage);
        let mut eth = tick(sec, "eth0", IfaceRole::Ethernet, false);
        if (100..107).contains(&sec) {
            unplugged(&mut eth);
        }
        for e in [&mut wifi, &mut eth] {
            if sec >= 105 {
                e.run = "r2".into();
            }
            if reclassify {
                rc.apply(e);
            }
            a.push(e);
        }
    }
    a.finish(&[])
}

#[test]
fn a_cable_that_lost_link_with_the_outage_stays_a_witness_after_a_restart() {
    for reclassify in [false, true] {
        let r = restart_after_link_loss(reclassify);
        let wifi: Vec<_> = r.episodes.iter().filter(|e| e.iface == "wlo1").collect();
        assert_eq!(wifi.len(), 1, "reclassify {reclassify}: {:#?}", r.episodes);
        assert_eq!(wifi[0].cause, Verdict::SinglePath, "reclassify {reclassify}: {:#?}", wifi[0]);
    }
}

/// `eth0` without carrier from 100 s to the end; `wlo1` loses the internet (gateway answering)
/// in `outages` (from, to). A restart at `restart_s` (no tick then) starts run `r2`.
fn unplug_across_restart(reclassify: bool, restart_s: i64, outages: &[(i64, i64)]) -> Report {
    let mut rc = Reclassifier::new(crate::model::Classify::default());
    let mut a = Analyzer::new(Opts::default());
    for sec in (0..restart_s).chain(restart_s + 1..300) {
        let mut wifi = tick(sec, "wlo1", IfaceRole::Wifi, outages.iter().any(|(from, to)| (*from..*to).contains(&sec)));
        let mut eth = tick(sec, "eth0", IfaceRole::Ethernet, false);
        if sec >= 100 {
            unplugged(&mut eth);
        }
        for e in [&mut wifi, &mut eth] {
            if sec > restart_s {
                e.run = "r2".into();
            }
            if reclassify {
                rc.apply(e);
            }
            a.push(e);
        }
    }
    a.finish(&[])
}

/// The causes of the `wlo1` episodes in time order.
fn wifi_causes(r: &Report) -> Vec<Verdict> {
    r.episodes.iter().filter(|e| e.iface == "wlo1").map(|e| e.cause).collect()
}

/// Review of task 0324: as the live loop decides, per run. A cable unplugged with the outage
/// witnesses against the router (no layer); 50 s later it does not. In the new run the cable
/// never had carrier, so it takes no part, also 9 s after its carrier loss in the old run: the
/// Wi-Fi alone names the layer beyond the router that its gateway answers prove.
#[test]
fn a_long_unplug_across_a_restart_is_a_witness_only_in_its_own_run_and_window() {
    for reclassify in [false, true] {
        let r = unplug_across_restart(reclassify, 200, &[(100, 106), (150, 156), (230, 236)]);
        let causes = wifi_causes(&r);
        assert_eq!(causes.len(), 3, "reclassify {reclassify}: {:#?}", r.episodes);
        assert_eq!(causes[0], Verdict::SinglePath, "reclassify {reclassify}: the cable lost link with the outage");
        assert!(causes[1].is_beyond_router() && causes[2].is_beyond_router(), "reclassify {reclassify}: {causes:?}");
        let r = unplug_across_restart(reclassify, 105, &[(108, 114)]);
        let causes = wifi_causes(&r);
        assert!(causes.len() == 1 && causes[0].is_beyond_router(), "reclassify {reclassify}: new run, {causes:?}");
    }
}

/// No link and no address in a tick of `e`.
fn unplugged(e: &mut Envelope) {
    if let Record::Sample(s) = &mut e.rec {
        let link = s.link.as_mut().expect("a read link");
        (link.carrier, link.ipv4, link.gateway) = (false, None, None);
        (s.gw, s.isp, s.net, s.state) = (None, None, MultiResult { ok: 0, of: 3, rtt_ms: None, host_ms: None }, PathState::LinkDown);
    }
}

/// Run `r1` at 150..210 s: `eth0` has link until 200, then none; `wlo1` loses its link at
/// `r1_down`. Restart with a clock step back: run `r2` at `r2` s, `eth0` never has carrier,
/// `wlo1` loses its link at `r2_down`.
fn step_back(reclassify: bool, r1_down: Range<i64>, r2: Range<i64>, r2_down: Range<i64>) -> Report {
    let mut rc = Reclassifier::new(crate::model::Classify::default());
    let mut a = Analyzer::new(Opts::default());
    let r1 = (150..210).map(|sec| (sec, "r1", r1_down.contains(&sec), sec >= 200));
    let r2 = r2.map(|sec| (sec, "r2", r2_down.contains(&sec), true));
    for (sec, run, wifi_down, eth_down) in r1.chain(r2) {
        let mut wifi = tick(sec, "wlo1", IfaceRole::Wifi, false);
        let mut eth = tick(sec, "eth0", IfaceRole::Ethernet, false);
        if wifi_down {
            unplugged(&mut wifi);
        }
        if eth_down {
            unplugged(&mut eth);
        }
        for e in [&mut wifi, &mut eth] {
            e.run = run.into();
            if reclassify {
                rc.apply(e);
            }
            a.push(e);
        }
    }
    a.finish(&[])
}

/// Review of task 0324 (must). `r2` at 50..90 s, before the span of `r1`: the spans without
/// link of `eth0` must stay in time order. A lookup in unsorted spans found the carrier of `r1`
/// (at 199) for the episode of `r2` and blamed the router. In `r2` the cable never had carrier,
/// so the Wi-Fi is alone, as in the live loop.
///
/// Architecture review 3 (should 2): `r2` at 203..230 s, inside the span of `r1`. Two runs at
/// the same time cannot both keep their carrier; the span takes the carrier of `r2` (none), so
/// the Wi-Fi outage of `r2` at 205..208 is not blamed on the router with the carrier of `r1`.
///
/// Second-family review of task 0325: `r2` before the span changes nothing in it. Both paths
/// lose link at 200..205 in `r1`, so the cable keeps its carrier of 199 and witnesses that the
/// router failed, as in the live loop of `r1`.
#[test]
fn a_clock_step_back_across_a_restart_keeps_the_spans_without_link_in_order() {
    for reclassify in [false, true] {
        let rows = [
            (0..0, 50..90, 60..70, Verdict::SinglePath),
            (0..0, 203..230, 205..208, Verdict::SinglePath),
            (200..205, 50..90, 0..0, Verdict::RouterProblem),
        ];
        for (r1_down, r2, r2_down, want) in rows {
            let r = step_back(reclassify, r1_down, r2.clone(), r2_down);
            assert_eq!(wifi_causes(&r), [want], "reclassify {reclassify}, r2 {r2:?}: {:#?}", r.episodes);
        }
    }
}

/// Review round 2 of task 0324. `eth0` loses carrier at 100 and has no sample at 101 and 102
/// (the run ends); run `r2` starts at 103 without carrier, and `eth0` is back at 104, within the
/// merge gap, so its coverage bridges 100..104. The span of `r2` starts where the old one
/// ended: a hole between them would show the cable as fine in 101..103, and the Wi-Fi outage
/// there would become a Wi-Fi fault.
#[test]
fn a_restart_within_the_gap_leaves_no_linked_hole_between_spans_without_link() {
    let mut a = Analyzer::new(Opts::default());
    for sec in 0..200 {
        let run = if sec >= 103 { "r2" } else { "r1" };
        let mut wifi = tick(sec, "wlo1", IfaceRole::Wifi, false);
        if let Record::Sample(s) = &mut wifi.rec
            && (101..103).contains(&sec)
        {
            (s.gw, s.isp, s.net, s.state) =
                (Some(ProbeResult::fail("timeout")), None, MultiResult { ok: 0, of: 3, rtt_ms: None, host_ms: None }, PathState::LanDown);
        }
        let mut eth = tick(sec, "eth0", IfaceRole::Ethernet, false);
        if sec == 100 || sec == 103 {
            unplugged(&mut eth);
        }
        let eth = (!(101..103).contains(&sec)).then_some(eth);
        for e in std::iter::once(wifi).chain(eth) {
            let mut e = e;
            e.run = run.into();
            a.push(&e);
        }
    }
    let r = a.finish(&[]);
    assert_eq!(wifi_causes(&r), [Verdict::SinglePath], "{:#?}", r.episodes);
}

/// Task 0496 f3: another path fails "too" only when its outage covers a share of this episode.
/// `wlo1` and `eth0` fail at the router (`lan_down`) over `wifi` and `cable` seconds; the gateway
/// does not answer. A 4 s router blip on the cable inside a 600 s Wi-Fi outage does not make the
/// Wi-Fi outage a router fault; 3 of 4 ticks do.
#[test]
fn the_other_path_fails_too_only_when_it_covers_a_share_of_the_episode() {
    let lan_down = |sec: i64, iface: &str, role: IfaceRole, down: bool| {
        let mut e = tick(sec, iface, role, false);
        if let Record::Sample(s) = &mut e.rec
            && down
        {
            (s.gw, s.isp, s.net, s.state) =
                (Some(ProbeResult::fail("timeout")), None, MultiResult { ok: 0, of: 3, rtt_ms: None, host_ms: None }, PathState::LanDown);
        }
        e
    };
    // (case, Wi-Fi down, cable down, cause of the Wi-Fi episode, headline code)
    type Row = (&'static str, Range<i64>, Range<i64>, Verdict, &'static str);
    let rows: [Row; 2] = [
        ("4 s blip in a 600 s outage", 100..700, 400..404, Verdict::WifiProblem, "wifi"),
        ("3 of 4 ticks", 100..104, 101..104, Verdict::RouterProblem, "router"),
    ];
    for (case, wifi, cable, want, code) in rows {
        let mut a = Analyzer::new(Opts::default());
        for sec in 0..900 {
            a.push(&lan_down(sec, "wlo1", IfaceRole::Wifi, wifi.contains(&sec)));
            a.push(&lan_down(sec, "eth0", IfaceRole::Ethernet, cable.contains(&sec)));
        }
        let r = a.finish(&[]);
        assert_eq!(wifi_causes(&r), [want], "{case}: {:#?}", r.episodes);
        assert_eq!(crate::verdict::headline(&r, None).code, code, "{case}: {:?}", r.incidents);
    }
}
