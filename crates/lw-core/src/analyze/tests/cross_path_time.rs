//! Cross-path facts are per time, the same in the report as in the live loop and in
//! `--reclassify`: the ISP hop is known in a run from its first answer after the last change of
//! the hop address (`analyze::hop`), and another path is a witness only when it was present
//! during the episode.
use super::*;
use crate::analyze::reclassify::Reclassifier;
use std::net::Ipv4Addr;

fn link_ok() -> LinkState {
    LinkState {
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
fn tick(sec: i64, iface: &str, role: IfaceRole, outage: bool) -> Envelope {
    let probe = |ok: bool| if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
    let s = Sample {
        iface: iface.into(),
        role,
        link: link_ok(),
        gw: Some(probe(true)),
        isp: Some(probe(!outage)),
        net: MultiResult { ok: if outage { 0 } else { 3 }, of: 3, rtt_ms: (!outage).then_some(15.0) },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state: if outage { PathState::WanDown } else { PathState::Ok },
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        t: None,
        freq_mhz: None,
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
        a.push(&tick(sec, "wlo1", IfaceRole::Wifi, (100..160).contains(&sec)));
        a.push(&tick(2 * day + sec, "eth0", IfaceRole::Ethernet, false));
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    // No witness: the cause comes from the Wi-Fi episode alone (ADR 0010). The gateway answered
    // in every bad tick, so it names the layer; a witness would make it `WifiProblem`.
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
        if let Record::Sample(s) = &mut eth.rec
            && (100..107).contains(&sec)
        {
            (s.link.carrier, s.link.ipv4, s.link.gateway) = (false, None, None);
            (s.gw, s.isp, s.net, s.state) = (None, None, MultiResult { ok: 0, of: 3, rtt_ms: None }, PathState::LinkDown);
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
