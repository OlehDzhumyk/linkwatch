//! Analyzer tests. Shared builders are here; topics are in the submodules.
use super::accs::DegradedAcc;
use super::detect::*;
use super::engine::*;
use super::stages::observer::{TrustInputs, observer_trust};
use super::*;
use crate::classify::is_bad;

fn env(ts: DateTime<Utc>, rec: Record) -> Envelope {
    Envelope { v: 1, run: "r".into(), seq: 0, ts, mono_ns: 0, rec }
}
pub(super) fn samp(iface: &str, role: IfaceRole, state: PathState, gw_rtt: f64) -> Record {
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

/// `rec` with a router answer, also when the path fails beyond the router: two failing paths name
/// such a layer only with this proof (ADR 0027).
fn router_answers(rec: Record) -> Record {
    let Record::Sample(mut s) = rec else { return rec };
    s.gw = Some(ProbeResult::ok(3.0));
    Record::Sample(s)
}

/// `rec` with an ISP-hop result: it answers when the path is fine and times out when the path
/// fails. A recorded `isp_down` is evidence only after the hop answered (ADR 0009), and the live
/// loop records it when the router answered.
fn with_isp_hop(rec: Record) -> Record {
    let Record::Sample(mut s) = rec else { return rec };
    s.isp = Some(if is_bad(s.state) { ProbeResult::fail("timeout") } else { ProbeResult::ok(9.0) });
    let beyond = s.state == PathState::IspDown;
    let rec = Record::Sample(s);
    if beyond { router_answers(rec) } else { rec }
}

#[test]
fn episodes_merge_and_cause() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..600 {
        let t = t0 + Duration::seconds(i);
        // Wi-Fi: outage 100..110 and a blip at 300; cable always fine.
        let w = if (100..110).contains(&i) || i == 300 || i == 103 { PathState::LanDown } else { PathState::Ok };
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, w, 3.0)));
        // Cable: outage 400..420 together with Wi-Fi below.
        let c = if (400..420).contains(&i) { PathState::IspDown } else { PathState::Ok };
        a.push(&env(t, with_isp_hop(samp("eth0", IfaceRole::Ethernet, c, 1.0))));
        if (400..420).contains(&i) {
            // Overwrite Wi-Fi with line failure as well (second sample same tick is fine for the test).
            a.push(&env(t, with_isp_hop(samp("wlo1", IfaceRole::Wifi, PathState::IspDown, 3.0))));
        }
    }
    let r = a.finish(&[]);
    let w: Vec<&Episode> = r.episodes.iter().filter(|e| e.iface == "wlo1").collect();
    assert_eq!(w.len(), 3, "{w:#?}");
    assert_eq!(w[0].cause, Verdict::WifiProblem);
    assert!((w[0].duration_s - 10.0).abs() < 1.1);
    assert_eq!(w[1].duration_s, 1.0); // micro-drop
    assert_eq!(w[2].cause, Verdict::LineProblem);
    let wi = r.ifaces.iter().find(|i| i.iface == "wlo1").unwrap();
    assert_eq!(wi.micro_drops, 1);
    assert_eq!(wi.episodes, 2);
}

#[test]
fn fs_b10_unplugged_cable_is_not_an_outage_and_not_a_witness() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..120 {
        let t = t0 + Duration::seconds(i);
        let w = if (50..60).contains(&i) { PathState::LanDown } else { PathState::Ok };
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, w, 3.0)));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::LinkDown, 1.0)));
    }
    let r = a.finish(&[]);
    assert!(r.episodes.iter().all(|e| e.iface == "wlo1"));
    assert_eq!(r.episodes[0].cause, Verdict::SinglePath);
    assert!(r.findings.iter().any(|f| f.contains("never had link")));
    // Task 0193: the headline gives the health of the Wi-Fi path and says to connect the cable.
    let h = crate::verdict::headline(&r, None);
    assert_eq!(h.code, "single_health_no_link", "{h:?}");
    assert_eq!(h.args.get("cable").map(String::as_str), Some("eth0"));
    assert_eq!(h.args.get("longest").map(String::as_str), Some("10"));
}

#[test]
fn fs_a02_wifi_disassociation_is_a_wifi_outage() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..120 {
        let t = t0 + Duration::seconds(i);
        let w = if (50..60).contains(&i) { PathState::LinkDown } else { PathState::Ok };
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, w, 3.0)));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 1, "{:?}", r.episodes);
    assert_eq!(r.episodes[0].cause, Verdict::WifiProblem);
    assert_eq!(r.incidents.get("wifi_problem"), Some(&1));
}

#[test]
fn fs_c04_durations_follow_the_probe_interval() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let meta = SessionMeta {
        v: 1,
        session: "s".into(),
        started: t0,
        host: "h".into(),
        version: "0".into(),
        point: None,
        label: None,
        note: None,
        config: serde_json::json!({"intervals": {"probe_ms": 5000}}),
        host_id: None,
        tz_offset_s: None,
        clock_synced: None,
        network: None,
        targets: Vec::new(),
        signals: None,
        adapters: Vec::new(),
    };
    let o = Opts::for_session(Some(&meta));
    assert_eq!(o.tick_s, 5.0);
    let mut a = Analyzer::new(o);
    for i in 0..40 {
        let t = t0 + Duration::seconds(i * 5);
        // Three bad ticks in a row = 15 s, not 11 s and not a micro-drop.
        let w = if (10..13).contains(&i) { PathState::LanDown } else { PathState::Ok };
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, w, 3.0)));
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 1);
    assert!((r.episodes[0].duration_s - 15.0).abs() < 1e-6, "{:?}", r.episodes[0]);
    assert_eq!(r.ifaces[0].micro_drops, 0);
    assert!(r.findings.iter().any(|f| f.contains("Time resolution")));
}

#[test]
fn joint_outage_is_one_incident_and_blips_do_not_flip_cause() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..200 {
        let t = t0 + Duration::seconds(i);
        let both = (50..70).contains(&i);
        let w = if both || (120..140).contains(&i) { PathState::IspDown } else { PathState::Ok };
        // Cable: the same line outage, plus a 1-tick blip inside the Wi-Fi-only outage.
        let c = if both {
            PathState::IspDown
        } else if i == 130 {
            PathState::LanDown
        } else {
            PathState::Ok
        };
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, if (120..140).contains(&i) { PathState::LanDown } else { w }, 3.0)));
        a.push(&env(t, with_isp_hop(samp("eth0", IfaceRole::Ethernet, c, 1.0))));
    }
    let r = a.finish(&[]);
    assert_eq!(r.incidents.get("line_problem"), Some(&1), "{:?}", r.incidents);
    let w2 = r.episodes.iter().find(|e| e.iface == "wlo1" && e.start > t0 + Duration::seconds(100)).unwrap();
    assert_eq!(w2.cause, Verdict::WifiProblem);
}

#[test]
fn fs_a09_stalls_and_latency_under_load() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..100 {
        let t = t0 + Duration::seconds(i);
        let rtt = if i == 40 || i == 41 { 600.0 } else { 3.0 };
        let mut rec = samp("wlo1", IfaceRole::Wifi, PathState::Ok, rtt);
        if let Record::Sample(s) = &mut rec
            && (70..80).contains(&i)
        {
            s.speedtest_active = true;
            s.net.rtt_ms = Some(400.0);
        }
        a.push(&env(t, rec));
    }
    let r = a.finish(&[]);
    assert_eq!(r.ifaces[0].stalls, 1);
    assert_eq!(r.ifaces[0].loaded_net_rtt_med, Some(400.0));
    assert!(r.findings.iter().any(|f| f.contains("bufferbloat")), "{:?}", r.findings);
}

#[test]
fn router_log_parsing_and_match() {
    let text = "1\t01/02/2026 03:04:05\t84000500\tCritical\tSYNC Timing Synchronization failure - Loss of Sync;CM-MAC=02:00:00:00:00:01\nno date here\n";
    let lines = parse_router_log(text, utc());
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].priority, "Critical");
    assert!(lines[0].text.starts_with("SYNC Timing"));
}

#[test]
fn anomalies_detected() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut series: Vec<(DateTime<Utc>, f64)> = (0..120).map(|i| (t0 + Duration::minutes(i), 3.0 + (i % 3) as f64 * 0.2)).collect();
    series[60].1 = 80.0;
    series[61].1 = 90.0;
    let an = robust_anomalies("w", "router RTT ms", &series, 4.0, 1.0, None);
    assert_eq!(an.len(), 1);
    assert_eq!(an[0].peak, 90.0);
}

/// Task 0351: the load-episode limit is inclusive at 45.0 s and exclusive above it. Ticks are
/// whole seconds, so the fractional rows are built directly. (origin, speed test, duration s, load)
#[test]
fn load_provoked_boundary_is_45_s_and_never_an_observer() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let rows = [
        (IncidentOrigin::Network, true, 45.0, true),
        (IncidentOrigin::Network, true, 45.1, false),
        (IncidentOrigin::Observer, true, 45.0, false),
        (IncidentOrigin::Observer, true, 10.0, false),
        (IncidentOrigin::Network, false, 45.0, false),
    ];
    for (origin, speedtest_active, duration_s, load) in rows {
        let ep = Episode {
            iface: "wlo1".into(),
            role: IfaceRole::Wifi,
            start: t0,
            end: t0 + Duration::milliseconds((duration_s * 1000.0) as i64),
            duration_s,
            ticks: duration_s as u32,
            state: PathState::WanDown,
            onset_state: PathState::WanDown,
            cause: Verdict::InternetProblem,
            origin,
            band: None,
            speedtest_active,
            context: vec![],
            context_msg: vec![],
            finding: attribution::Finding::network(),
            one_path: false,
            part_proven: false,
        };
        assert_eq!(is_load_provoked(&ep), load, "{origin:?} speed test {speedtest_active} {duration_s} s");
    }
}

#[test]
fn periodic_pattern_found() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let eps: Vec<Episode> = (0..6)
        .map(|i| Episode {
            iface: "w".into(),
            role: IfaceRole::Wifi,
            start: t0 + Duration::minutes(30 * i),
            end: t0 + Duration::minutes(30 * i) + Duration::seconds(5),
            duration_s: 5.0,
            ticks: 5,
            state: PathState::LanDown,
            onset_state: PathState::LanDown,
            cause: Verdict::Unknown,
            origin: IncidentOrigin::Network,
            band: None,
            speedtest_active: false,
            context: vec![],
            context_msg: vec![],
            finding: attribution::Finding::network(),
            one_path: false,
            part_proven: false,
        })
        .collect();
    let p = patterns(&eps, 2.5, utc());
    assert!(p.iter().any(|x| x.text.contains("every 30 min")), "{p:?}");
}

mod airtime;
mod busy_level;
mod coverage_limits;
mod cross_path_time;
mod determinism;
mod dns_class;
mod gateway_silent;
mod host_and_router;
mod markdown_anomalies;
mod monitor_gap_cut;
mod never_linked_wifi;
mod not_measured;
mod one_path_evidence;
mod one_path_rows;
mod open_outage;
mod speed_tests;
mod time_zone;
mod trust_masking_episodes;
mod two_path_cover;
mod two_path_evidence;
mod two_path_turns;
mod unread_link;
