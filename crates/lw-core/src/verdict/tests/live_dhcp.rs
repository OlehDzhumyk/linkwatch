//! Tasks 0291, 0336: a DHCP server change long before a live outage does not replace the
//! sentence of the layer that the running monitor sees failing now. A recent change, a change of
//! unknown age and a finished report keep the DHCP headline. The outage start comes from the
//! episodes open at the end of the report, so a change of the verdict kind or a monitor restart
//! in the outage does not make a recent change look old.

use super::super::*;
use crate::analyze::{Analyzer, Opts};
use crate::classify::{GatewayEvidence, VerdictPath, verdict_of};
use crate::model::{Envelope, EventKind, IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Record, Sample};
use chrono::{DateTime, Utc};
use std::net::Ipv4Addr;

const HOUR_S: i64 = 3600;
const PATHS: [(&str, IfaceRole); 2] = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];

fn env(run: &str, sec: i64, rec: Record) -> Envelope {
    Envelope { v: 1, run: run.into(), seq: 0, ts: time(sec), mono_ns: 0, rec }
}

/// One tick of a path with link in `state`: `Ok`, `IspDown` (the gateway answers; the ISP hop
/// and the internet fail) or `LanDown` (the gateway fails too).
fn tick(run: &str, sec: i64, (iface, role): (&str, IfaceRole), state: PathState) -> Envelope {
    let probe = |ok: bool| if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
    let ok = state == PathState::Ok;
    let link = LinkState {
        v6: Default::default(),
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
        v6: Default::default(),
        iface: iface.into(),
        role,
        link: Some(link),
        gw: Some(probe(state != PathState::LanDown)),
        isp: Some(probe(ok)),
        net: MultiResult { ok: if ok { 3 } else { 0 }, of: 3, rtt_ms: ok.then_some(15.0), host_ms: None },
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
    };
    env(run, sec, Record::Sample(s))
}

/// The first tick of the live outage at hour 50.
const OUTAGE_S: i64 = 50 * HOUR_S + 60;

fn time(sec: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap()
}

/// A time without ticks: the seconds `from..to` have none; at `to` the ticks go on. With
/// `start_gap_s` the monitor restarts at `to` (a `start` event with that gap, a new run);
/// without it the host froze (no event, same run).
#[derive(Clone, Copy)]
struct Hole {
    from: i64,
    to: i64,
    start_gap_s: Option<f64>,
}

/// A monitor restart 700 s into the outage: 6 s without ticks, a named gap of 6 s.
const RESTART_700: Hole = Hole { from: OUTAGE_S + 700, to: OUTAGE_S + 706, start_gap_s: Some(6.0) };

/// A session of two paths: healthy ticks at hour 1 and from 10 min before hour 50, both paths `IspDown` from
/// [`OUTAGE_S`] after the ISP hop answered (ADR 0009), and a DHCP server change at `dhcp_at`.
#[derive(Clone)]
struct Plan {
    dhcp_at: i64,
    /// The first second after the data.
    end: i64,
    /// From this second the Wi-Fi path is `LanDown`: the live verdict changes its kind.
    flip_at: Option<i64>,
    /// The Wi-Fi path fails only from this second (the Ethernet path from [`OUTAGE_S`]).
    wifi_from: Option<i64>,
    /// Both paths are healthy in these seconds.
    good: Option<(i64, i64)>,
    /// From this second both paths are healthy again: no outage is open at the end.
    recover_at: Option<i64>,
    holes: Vec<Hole>,
    /// Every tick after the first hole is late (`overrun`): the host explains those episodes.
    late_after_hole: bool,
}

impl Plan {
    fn change_at(dhcp_at: i64) -> Self {
        Plan {
            dhcp_at,
            end: 50 * HOUR_S + 300,
            flip_at: None,
            wifi_from: None,
            good: None,
            recover_at: None,
            holes: vec![],
            late_after_hole: false,
        }
    }

    fn state(&self, sec: i64, role: IfaceRole) -> PathState {
        let after = |t: Option<i64>| t.is_some_and(|t| sec >= t);
        let wifi = role == IfaceRole::Wifi;
        let good = self.good.is_some_and(|(a, b)| (a..b).contains(&sec));
        if sec < OUTAGE_S || after(self.recover_at) || good || (wifi && self.wifi_from.is_some_and(|t| sec < t)) {
            PathState::Ok
        } else if wifi && after(self.flip_at) {
            PathState::LanDown
        } else {
            PathState::IspDown
        }
    }

    fn report(&self) -> crate::analyze::Report {
        let mut a = Analyzer::new(Opts::default());
        let mut run = 1;
        for sec in (HOUR_S..HOUR_S + 120).chain(50 * HOUR_S - 600..self.end) {
            if self.holes.iter().any(|h| (h.from..h.to).contains(&sec)) {
                continue;
            }
            let passed = self.holes.iter().filter(|h| sec >= h.to).count();
            if let Some(gap) = self.holes.iter().find(|h| h.to == sec).and_then(|h| h.start_gap_s) {
                run += 1;
                let ev = EventKind::Start { version: "x".into(), gap_s: Some(gap), boot_id: "b".into(), prev_boot_id: None };
                a.push(&env(&format!("r{run}"), sec, Record::Event(ev)));
            }
            let run = format!("r{run}");
            for p in PATHS {
                let mut t = tick(&run, sec, p, self.state(sec, p.1));
                if let Record::Sample(s) = &mut t.rec {
                    s.overrun = self.late_after_hole && passed > 0;
                }
                a.push(&t);
            }
            if sec == self.dhcp_at {
                let detail = "DHCP server changed from 192.0.2.1 to 192.0.2.9".into();
                let ev =
                    EventKind::Security { detector: "rogue_gateway".into(), severity: "high".into(), iface: Some("eth0".into()), detail };
                a.push(&env(&run, sec, Record::Event(ev)));
            }
        }
        a.finish(&[])
    }

    /// The live verdict at the last tick. After a recovery the monitor already sees a new line
    /// outage that the report has not read yet (a cached report is up to a minute old).
    fn live(&self) -> LiveVerdict {
        let sec = if self.recover_at.is_some() { OUTAGE_S } else { self.end - 1 };
        // The router answers every tick of the line outage.
        let gateway = GatewayEvidence { bad_ticks: 60, answered: 60, ..GatewayEvidence::NONE };
        let paths = PATHS.map(|(_, role)| VerdictPath { gateway, ..VerdictPath::new(role, self.state(sec, role)) });
        LiveVerdict::new(verdict_of(&paths, true), false)
    }
}

#[test]
fn only_a_dhcp_change_long_before_a_live_outage_yields_to_the_layer_sentence() {
    let base = Plan::change_at;
    let long = |dhcp_at| Plan { end: OUTAGE_S + 800, ..base(dhcp_at) };
    let recent = || long(OUTAGE_S - 30);
    let hole = |from: i64, to: i64, start_gap_s| Hole { from: OUTAGE_S + from, to: OUTAGE_S + to, start_gap_s };
    let dhcp = "dhcp_server_changed";
    let rows = [
        ("a recent change may cause the outage (a rogue router as gateway)", base(OUTAGE_S - 30), dhcp),
        ("a change at hour 1 does not explain an outage at hour 50", base(HOUR_S + 60), "line"),
        ("a change after the outage began", base(OUTAGE_S + 30), dhcp),
        (
            "no outage is open at the end of the report: its start is not known",
            Plan { recover_at: Some(OUTAGE_S + 200), ..base(HOUR_S + 60) },
            dhcp,
        ),
        ("the live verdict changes its kind 700 s into the outage", Plan { flip_at: Some(OUTAGE_S + 700), ..recent() }, dhcp),
        ("the Wi-Fi path fails 700 s after the Ethernet path", Plan { wifi_from: Some(OUTAGE_S + 700), ..recent() }, dhcp),
        ("the monitor restarts 700 s into the outage", Plan { holes: vec![RESTART_700], ..recent() }, dhcp),
        ("an old change, a restart in the outage", Plan { holes: vec![RESTART_700], ..long(HOUR_S + 60) }, "line"),
        ("the host explains the outage after a restart", Plan { holes: vec![RESTART_700], late_after_hole: true, ..recent() }, dhcp),
        ("two restarts in one outage", Plan { holes: vec![hole(300, 306, Some(6.0)), RESTART_700], ..recent() }, dhcp),
        (
            "a short restart (gap 4.3 s, no named gap; first tick 6 s later)",
            Plan { holes: vec![hole(700, 705, Some(4.3))], ..recent() },
            dhcp,
        ),
        ("a graceful stop 3.5 s after the last bad tick, gap 6.5 s", Plan { holes: vec![hole(700, 709, Some(6.5))], ..recent() }, dhcp),
        ("a host freeze of 6 s without an event", Plan { holes: vec![hole(700, 705, None)], ..recent() }, dhcp),
        (
            // 300 s before the first outage, 706 s before the second: only the second is open.
            "an earlier outage of the paths ended with good ticks before a restart",
            Plan { good: Some((OUTAGE_S + 300, OUTAGE_S + 400)), holes: vec![hole(400, 406, Some(6.0))], ..long(OUTAGE_S - 300) },
            "line",
        ),
    ];
    let mut wrong = vec![];
    for (row, plan, code) in rows {
        let r = plan.report();
        let live = plan.live();
        assert!(!matches!(live.verdict, Verdict::AllOk | Verdict::SinglePath | Verdict::Unknown), "{row}: a live outage, {live:?}");
        assert!(r.episodes.iter().any(|e| e.cause == Verdict::LineProblem), "{row}: a line outage: {:?}", r.episodes);
        if plan.late_after_hole {
            let after: Vec<_> = r.episodes.iter().filter(|e| e.start > time(OUTAGE_S + 700)).collect();
            assert!(!after.is_empty() && after.iter().all(|e| e.finding.attribution.is_observer()), "{row}: {after:?}");
        }
        if !plan.holes.is_empty() {
            assert!(r.episodes.iter().filter(|e| e.iface == "eth0").count() > 1, "{row}: the hole splits the episode");
        }
        let got = basis(&r).headline(Some(live)).code;
        if got != code {
            wrong.push(format!("{row}: {got}, want {code}"));
        }
        // The change stays visible as a finding and as a security event.
        assert!(r.findings_msg.iter().any(|m| m.code == "f_security"), "{row}: {:?}", r.findings_msg);
        assert_eq!(r.last_dhcp_server_change, Some(time(plan.dhcp_at)), "{row}: {:?}", r.security_events);
        // The same data as a finished report: the DHCP headline overrides the line outage.
        assert_eq!(headline(&r, None).code, dhcp, "{row}: finished report");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn only_a_live_failing_layer_keeps_its_sentence_over_an_old_dhcp_change() {
    let r = Plan::change_at(HOUR_S + 60).report();
    // No outage (`AllOk`, `Unknown`), or one path that names no layer (`SinglePath`): the DHCP
    // change still leads. A failing layer: its own sentence.
    let rows = [
        (Verdict::AllOk, "dhcp_server_changed"),
        (Verdict::WifiProblem, "wifi"),
        (Verdict::WiredProblem, "wired"),
        (Verdict::RouterProblem, "router"),
        (Verdict::LineProblem, "line"),
        (Verdict::InternetProblem, "internet"),
        (Verdict::UpstreamProblem, "upstream"),
        (Verdict::RouterOrBeyond, "router_or_beyond"),
        (Verdict::Dns, "dns"),
        (Verdict::Mixed, "mixed"),
        (Verdict::SinglePath, "dhcp_server_changed"),
        (Verdict::Unknown, "dhcp_server_changed"),
    ];
    assert_eq!(rows.map(|r| r.0), Verdict::ALL, "a row for each verdict");
    for (verdict, code) in rows {
        assert_eq!(basis(&r).headline(Some(LiveVerdict::new(verdict, false))).code, code, "{verdict:?}");
    }
}
