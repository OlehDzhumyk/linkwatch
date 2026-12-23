//! Task 0525: the limits of a pack with many points leave room in the ticket text for the
//! requested actions, the incidents and the evidence.

use super::*;
use crate::analyze::{Analyzer, Opts};
use lw_model::{Envelope, LinkState, MultiResult, ProbeResult, Record, Sample};

const POINTS: [&str; 5] = ["kitchen", "bedroom", "hall", "office", "balcony"];
const DOWN: std::ops::Range<i64> = 300..360;

/// One tick of `iface` behind a router that drops our probes; `up` is false in an outage. `proof`: the
/// router answers in the outage, so the outage is beyond it (ADR 0027).
fn tick(iface: &str, role: IfaceRole, up: bool, proof: bool) -> Sample {
    let fail = || ProbeResult::fail("timeout");
    Sample {
        v6: Default::default(),
        iface: iface.into(),
        role,
        link: Some(LinkState::default()),
        gw: Some(if proof && !up { ProbeResult::ok(2.0) } else { fail() }),
        isp: Some(if up { ProbeResult::ok(5.0) } else { fail() }),
        net: if up {
            MultiResult { ok: 3, of: 3, rtt_ms: Some(15.0), host_ms: None }
        } else {
            MultiResult { ok: 0, of: 3, rtt_ms: None, host_ms: None }
        },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: if up { PathState::Ok } else { PathState::IspDown },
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
    }
}

/// Ten minutes at the point `idx` with one outage of a minute; each point on its own day.
fn session(idx: usize, proof: bool) -> SessionResult {
    let t0 = start(idx);
    let mut a = Analyzer::new(Opts::default());
    for i in 0..600 {
        for (iface, role) in [("eth0", IfaceRole::Ethernet), ("wlo1", IfaceRole::Wifi)] {
            let rec = Record::Sample(tick(iface, role, !DOWN.contains(&i), proof));
            a.push(&Envelope { v: 1, run: "r".into(), seq: 0, ts: t0 + Duration::seconds(i), mono_ns: 0, rec });
        }
    }
    let mut s = mk_session(&format!("s{idx}"), POINTS[idx], None, 1.0, vec![], vec![]);
    s.report = a.finish(&[]);
    s
}

fn start(idx: usize) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Duration::days(i64::try_from(idx).unwrap())
}

/// One session with two such paths also has one line in the ticket text, without a point.
#[test]
fn one_session_with_two_silent_paths_has_one_line_in_the_ticket_text() {
    let input = SupportInput { sessions: &[session(0, false)], site: None, router_audit: None, cve: None, router_log: &[] };
    let p = build_pack(&input, &SupportOpts::default());
    assert!(p.short_text.contains("! eth0, wlo1: the router did not answer enough probes"), "{}", p.short_text);
    assert_eq!(p.session_limits.iter().filter(|l| l.contains("the router answered 0 of 600")).count(), 2, "{:?}", p.session_limits);
}

/// Task 0770: an outage behind a router that never answered can be the router's own fault. So the
/// pack asks the provider for nothing; with router answers in the outage it does.
#[test]
fn an_outage_without_a_router_answer_asks_the_provider_for_nothing() {
    for (proof, asks_provider) in [(false, false), (true, true)] {
        let input = SupportInput { sessions: &[session(0, proof)], site: None, router_audit: None, cve: None, router_log: &[] };
        let p = build_pack(&input, &SupportOpts::default());
        assert_eq!(!p.asks.is_empty(), asks_provider, "proof {proof}: {:?}", p.asks);
    }
}

#[test]
fn five_points_behind_a_silent_router_keep_the_actions_and_the_evidence_in_the_ticket_text() {
    let sessions: Vec<SessionResult> = (0..POINTS.len()).map(|i| session(i, true)).collect();
    let bundle_at = |i: usize| (start(i) + Duration::seconds(DOWN.start)).to_rfc3339();
    let views = || (0..POINTS.len()).map(|i| evidence_pack::view_at(&format!("outage-{i}"), &bundle_at(i))).collect();
    // (language, the one line of the ticket text, a line of the full list)
    let points = POINTS.map(|p| format!("{p} (eth0, wlo1)")).join(", ");
    let rows = [
        (
            SupportLang::En,
            format!("! {points}: the router did not answer enough probes"),
            "hall: wlo1: the router answered 60 of 600 probes",
        ),
        (
            SupportLang::Uk,
            format!("! {points}: роутер відповів на замалу частину запитів"),
            "hall: wlo1: роутер відповів на 60 із 600 запитів",
        ),
    ];
    for (lang, one_line, full) in rows {
        for audience in AUDIENCES {
            let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
            let evidence = PackEvidence { lines: false, views: views() };
            let p = build_pack(&input, &SupportOpts { audience, lang, evidence, ..Default::default() });
            let (text, at) = (&p.short_text, format!("{lang:?} {audience:?}"));
            assert!(!p.asks.is_empty(), "{at}");
            for a in p.asks.iter().take(3) {
                assert!(text.contains(&a.summary), "{at}: the action {:?} is cut:\n{text}", a.summary);
            }
            let bundles = p.evidence.as_deref().unwrap_or_default();
            assert_eq!(bundles.len(), POINTS.len(), "{at}");
            for b in bundles {
                assert!(text.contains(&format!("- {} (", b.key)), "{at}: the evidence {} is cut:\n{text}", b.key);
            }
            assert_eq!(text.matches(&one_line).count(), 1, "{at}:\n{text}");
            assert!(!text.contains(full), "{at}: the ticket text also has the lines per point:\n{text}");
            assert!(render_markdown(&p).contains(full) && render_html(&p).contains(full), "{at}: the attachments name each point");
        }
    }
}
