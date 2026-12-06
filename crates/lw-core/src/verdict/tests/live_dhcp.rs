//! Task 0291: a DHCP server change of the session does not replace the sentence of a layer that
//! the running monitor sees failing now. A finished report keeps the DHCP headline.

use super::super::*;
use crate::analyze::{Analyzer, Opts};
use crate::model::{Envelope, EventKind, IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Record, Sample};
use chrono::DateTime;
use std::net::Ipv4Addr;

const HOUR_S: i64 = 3600;
const PATHS: [(&str, IfaceRole); 2] = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];

fn env(sec: i64, rec: Record) -> Envelope {
    Envelope { v: 1, run: "r".into(), seq: 0, ts: DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap(), mono_ns: 0, rec }
}

/// One tick of a path with link: the gateway answers; the ISP hop and the internet fail in an
/// outage (`IspDown`) and answer otherwise.
fn tick(sec: i64, (iface, role): (&str, IfaceRole), outage: bool) -> Envelope {
    let probe = |ok: bool| if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
    let link = LinkState {
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(Ipv4Addr::new(192, 0, 2, 5)),
        prefix_len: Some(24),
        gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
        rx_bytes: 0,
        tx_bytes: 0,
    };
    let s = Sample {
        iface: iface.into(),
        role,
        link,
        gw: Some(probe(true)),
        isp: Some(probe(!outage)),
        net: MultiResult { ok: if outage { 0 } else { 3 }, of: 3, rtt_ms: (!outage).then_some(15.0) },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state: if outage { PathState::IspDown } else { PathState::Ok },
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        t: None,
        freq_mhz: None,
        pkt_delta: None,
    };
    env(sec, Record::Sample(s))
}

/// Two paths: healthy ticks and a DHCP server change at hour 1; both paths `IspDown` at hour 50
/// after the ISP hop answered (ADR 0009).
fn session() -> crate::analyze::Report {
    let mut a = Analyzer::new(Opts::default());
    for sec in HOUR_S..HOUR_S + 120 {
        for p in PATHS {
            a.push(&tick(sec, p, false));
        }
        if sec == HOUR_S + 60 {
            let detail = "DHCP server changed from 192.0.2.1 to 192.0.2.9".into();
            let ev = EventKind::Security { detector: "rogue_gateway".into(), severity: "high".into(), iface: Some("eth0".into()), detail };
            a.push(&env(sec, Record::Event(ev)));
        }
    }
    let start = 50 * HOUR_S;
    for sec in start..start + 300 {
        for p in PATHS {
            a.push(&tick(sec, p, sec >= start + 60));
        }
    }
    a.finish(&[])
}

#[test]
fn an_old_dhcp_change_does_not_replace_the_sentence_of_a_live_outage() {
    let r = session();
    assert!(r.episodes.iter().any(|e| e.cause == Verdict::LineProblem), "the session has a line outage: {:?}", r.episodes);
    // The monitor sees both paths `IspDown` now.
    let states = PATHS.map(|(_, role)| (role, PathState::IspDown));
    let live = LiveVerdict { verdict: crate::classify::verdict(&states, true), one_path: false };
    assert_eq!(live.verdict, Verdict::LineProblem);
    assert_eq!(headline(&r, Some(live)).code, "line");
    assert_eq!(basis(&r).headline(Some(live)).code, "line", "the cached basis agrees");
    // The DHCP change stays visible as a finding and as a security event.
    assert!(r.findings_msg.iter().any(|m| m.code == "f_security"), "{:?}", r.findings_msg);
    assert!(r.security_events.iter().any(|e| is_dhcp_server_change(e)), "{:?}", r.security_events);
    // The same data as a finished report: the DHCP headline overrides the line outage.
    assert_eq!(headline(&r, None).code, "dhcp_server_changed");
}

#[test]
fn only_a_live_failing_layer_keeps_its_sentence_over_a_dhcp_change() {
    let r = session();
    for verdict in Verdict::ALL {
        let code = headline(&r, Some(LiveVerdict { verdict, one_path: false })).code;
        // No outage, or one path that names no layer: the DHCP change still leads.
        let keeps_dhcp = matches!(verdict, Verdict::AllOk | Verdict::SinglePath | Verdict::Unknown);
        assert_eq!(code == "dhcp_server_changed", keeps_dhcp, "{verdict:?}: {code}");
    }
}
