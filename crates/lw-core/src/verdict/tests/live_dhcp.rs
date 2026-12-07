//! Task 0291: a DHCP server change long before a live outage does not replace the sentence of
//! the layer that the running monitor sees failing now. A recent change, a change of unknown age
//! and a finished report keep the DHCP headline.

use super::super::*;
use crate::analyze::{Analyzer, Opts};
use crate::model::{Envelope, EventKind, IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Record, Sample};
use chrono::{DateTime, Utc};
use std::net::Ipv4Addr;

const HOUR_S: i64 = 3600;
const PATHS: [(&str, IfaceRole); 2] = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];

fn env(sec: i64, rec: Record) -> Envelope {
    Envelope { v: 1, run: "r".into(), seq: 0, ts: time(sec), mono_ns: 0, rec }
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

/// The first tick of the live outage at hour 50.
const OUTAGE_S: i64 = 50 * HOUR_S + 60;

fn time(sec: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap()
}

/// Two paths: healthy ticks at hour 1 and at hour 50, both paths `IspDown` from [`OUTAGE_S`]
/// after the ISP hop answered (ADR 0009), and a DHCP server change at second `dhcp_at`.
fn session(dhcp_at: i64) -> crate::analyze::Report {
    let mut a = Analyzer::new(Opts::default());
    for sec in (HOUR_S..HOUR_S + 120).chain(50 * HOUR_S..50 * HOUR_S + 300) {
        for p in PATHS {
            a.push(&tick(sec, p, sec >= OUTAGE_S));
        }
        if sec == dhcp_at {
            let detail = "DHCP server changed from 192.0.2.1 to 192.0.2.9".into();
            let ev = EventKind::Security { detector: "rogue_gateway".into(), severity: "high".into(), iface: Some("eth0".into()), detail };
            a.push(&env(sec, Record::Event(ev)));
        }
    }
    a.finish(&[])
}

/// The live verdict of both paths `IspDown`.
fn live_line() -> LiveVerdict {
    let states = PATHS.map(|(_, role)| (role, PathState::IspDown));
    LiveVerdict { verdict: crate::classify::verdict(&states, true), one_path: false }
}

#[test]
fn only_a_dhcp_change_long_before_a_live_outage_yields_to_the_layer_sentence() {
    let live = live_line();
    assert_eq!(live.verdict, Verdict::LineProblem);
    let since = Some(time(OUTAGE_S));
    let rows = [
        // A recent change may cause the outage (a rogue router as gateway): the DHCP headline.
        (OUTAGE_S - 30, since, "dhcp_server_changed"),
        // A change at hour 1 does not explain an outage at hour 50: the layer sentence.
        (HOUR_S + 60, since, "line"),
        // A change after the outage began: the DHCP headline.
        (OUTAGE_S + 30, since, "dhcp_server_changed"),
        // The start of the live outage is not known: the DHCP headline.
        (HOUR_S + 60, None, "dhcp_server_changed"),
    ];
    for (dhcp_at, since, code) in rows {
        let r = session(dhcp_at);
        assert!(r.episodes.iter().any(|e| e.cause == Verdict::LineProblem), "a line outage: {:?}", r.episodes);
        assert_eq!(basis(&r).headline_since(Some(live), since).code, code, "change at {dhcp_at}, outage since {since:?}");
        // The change stays visible as a finding and as a security event.
        assert!(r.findings_msg.iter().any(|m| m.code == "f_security"), "{:?}", r.findings_msg);
        assert!(r.security_events.iter().any(|e| is_dhcp_server_change(e)), "{:?}", r.security_events);
        // The same data as a finished report: the DHCP headline overrides the line outage.
        assert_eq!(headline(&r, None).code, "dhcp_server_changed", "finished report, change at {dhcp_at}");
    }
}

#[test]
fn only_a_live_failing_layer_keeps_its_sentence_over_an_old_dhcp_change() {
    let r = session(HOUR_S + 60);
    for verdict in Verdict::ALL {
        let code = basis(&r).headline_since(Some(LiveVerdict { verdict, one_path: false }), Some(time(OUTAGE_S))).code;
        // No outage, or one path that names no layer: the DHCP change still leads.
        let keeps_dhcp = matches!(verdict, Verdict::AllOk | Verdict::SinglePath | Verdict::Unknown);
        assert_eq!(code == "dhcp_server_changed", keeps_dhcp, "{verdict:?}: {code}");
    }
}
