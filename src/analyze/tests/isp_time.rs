//! The ISP hop is known from the time it first answered, the same in the report as in the live
//! loop and in `--reclassify` (one flag for the whole session would know it too early).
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
    let mut rc = Reclassifier::new(crate::config::Classify::default());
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
fn an_outage_before_the_first_isp_answer_is_a_line_problem_recorded_and_reclassified() {
    for reclassify in [false, true] {
        let r = report(reclassify);
        assert!(!r.episodes.is_empty(), "reclassify {reclassify}: {:#?}", r.episodes);
        for e in &r.episodes {
            assert_eq!(e.state, PathState::WanDown, "reclassify {reclassify}: {e:#?}");
            assert_eq!(e.cause, Some(Verdict::LineProblem), "reclassify {reclassify}: {e:#?}");
        }
        assert_eq!(r.incidents.get("line_problem"), Some(&1), "reclassify {reclassify}: {:?}", r.incidents);
    }
}
