//! Packs of sessions that the real analyzer judged (tasks 0200, 0525): what a reader of the pack
//! sees of the measured speed, of a router that did not answer, and of the measuring host.

use super::*;
use crate::analyze::{Analyzer, Opts};
use lw_model::{Envelope, HostSample, LinkState, MultiResult, ProbeResult, Record, Sample, SpeedResult};

/// Ten minutes of the path `eth0` with a sample per second and the speed tests `speeds` (Mbit/s).
fn session(id: &str, label: &str, speeds: &[f64]) -> SessionResult {
    let test =
        |mbps: &f64| Record::Speed(SpeedResult { iface: "eth0".into(), bytes: 1, secs: 8.0, mbps: Some(*mbps), ..Default::default() });
    judged(id, label, &sample(), speeds.iter().map(test).collect())
}

/// Ten minutes of the tick `tick`, with the records `more` one minute apart.
fn judged(id: &str, label: &str, tick: &Sample, more: Vec<Record>) -> SessionResult {
    judged_by(id, label, |_| tick.clone(), more)
}

/// Ten minutes in which second `i` has the tick `tick(i)`, with the records `more` one minute apart.
fn judged_by(id: &str, label: &str, tick: impl Fn(i64) -> Sample, more: Vec<Record>) -> SessionResult {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let env = |s: i64, rec| Envelope { v: 1, run: "r".into(), seq: 0, ts: t0 + Duration::seconds(s), mono_ns: 0, rec };
    let mut a = Analyzer::new(Opts::default());
    for i in 0..600 {
        a.push(&env(i, Record::Sample(tick(i))));
    }
    for (k, rec) in (0..).zip(more) {
        a.push(&env(100 + 60 * k, rec));
    }
    let mut s = mk_session(id, label, None, 1.0, vec![], vec![]);
    s.report = a.finish(&[]);
    s
}

/// One tick in which every probe answered.
fn sample() -> Sample {
    Sample {
        v6: Default::default(),
        iface: "eth0".into(),
        role: IfaceRole::Ethernet,
        link: Some(LinkState::default()),
        gw: Some(ProbeResult::ok(1.0)),
        isp: None,
        net: MultiResult { ok: 3, of: 3, rtt_ms: Some(15.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: PathState::Ok,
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

fn pack(sessions: &[SessionResult], audience: Audience, lang: SupportLang) -> SupportPack {
    let input = SupportInput { sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts { audience, lang, ..Default::default() })
}

#[test]
fn the_pack_has_the_median_speed_and_the_test_count() {
    use SupportLang::{En, Uk};
    let three = || session("a", "kitchen", &[100.0, 120.0, 110.0]);
    let one = || session("b", "bedroom", &[50.0]);
    // (case, sessions, language, the speed lines of the pack)
    let rows = [
        ("3 tests", vec![three()], En, vec!["eth0: download speed 110.0 Mbit/s (median of 3 speed tests)"]),
        ("3 tests", vec![three()], Uk, vec!["eth0: швидкість завантаження 110.0 Мбіт/с (медіана, тестів швидкості: 3)"]),
        ("1 test", vec![one()], En, vec!["eth0: download speed 50.0 Mbit/s (one speed test)"]),
        ("1 test", vec![one()], Uk, vec!["eth0: швидкість завантаження 50.0 Мбіт/с (один тест швидкості)"]),
        ("no test", vec![session("c", "hall", &[])], En, vec![]),
        (
            "2 sessions: each line names its point",
            vec![three(), one()],
            En,
            vec![
                "kitchen: eth0: download speed 110.0 Mbit/s (median of 3 speed tests)",
                "bedroom: eth0: download speed 50.0 Mbit/s (one speed test)",
            ],
        ),
    ];
    for (case, sessions, lang, want) in rows {
        for audience in AUDIENCES {
            let p = pack(&sessions, audience, lang);
            let got: Vec<&String> =
                p.findings.iter().filter(|f| f.contains("download speed") || f.contains("швидкість завантаження")).collect();
            assert_eq!(got, want, "{case} {lang:?} {audience:?}");
            for line in &want {
                assert!(render_markdown(&p).contains(line) && render_html(&p).contains(line), "{case} {lang:?} {audience:?}: {line}");
            }
        }
    }
}

/// Task 0525: some routers drop ICMP. Each pack says that the router layer has no data, and its
/// headline does not say "cleanly".
#[test]
fn every_pack_says_when_the_router_did_not_answer() {
    let silent = Sample { gw: Some(ProbeResult::fail("timeout")), ..sample() };
    let one = judged("a", "kitchen", &silent, vec![]);
    // (language, the limit, the headline)
    let rows = [
        (SupportLang::En, "eth0: the router answered 0 of 600 probes", "the router layer is not measured on eth0"),
        (SupportLang::Uk, "eth0: роутер відповів на 0 із 600 запитів", "рівень роутера не виміряно (eth0)"),
    ];
    for (lang, limit, headline) in rows {
        for audience in AUDIENCES {
            let p = pack(std::slice::from_ref(&one), audience, lang);
            assert!(p.verdict_headline.contains(headline), "{lang:?} {audience:?}: {}", p.verdict_headline);
            assert_eq!(
                p.session_limits.iter().filter(|l| l.starts_with(limit)).count(),
                1,
                "{lang:?} {audience:?}: {:?}",
                p.session_limits
            );
            for out in [&p.short_text, &render_markdown(&p), &render_html(&p)] {
                assert!(out.contains(limit), "{lang:?} {audience:?}:\n{out}");
            }
        }
        // With two sessions the limit names its point, and only the silent one has it.
        let two = [one.clone(), session("b", "bedroom", &[])];
        let p = pack(&two, Audience::Isp, lang);
        let named: Vec<&String> = p.session_limits.iter().filter(|l| l.contains(limit)).collect();
        assert!(named.len() == 1 && named[0].starts_with("kitchen: "), "{lang:?}: {:?}", p.session_limits);
    }
}

/// A router that answered a part of the probes: the limit says which probes it counts, and the
/// headline does not say that the router never answered.
#[test]
fn a_pack_says_that_the_router_answered_only_a_part_of_the_probes() {
    let silent = Sample { gw: Some(ProbeResult::fail("timeout")), ..sample() };
    let s = judged_by("a", "kitchen", |i| if i < 299 { sample() } else { silent.clone() }, vec![]);
    let rows = [
        (
            SupportLang::En,
            "eth0: the router answered 299 of 600 probes (probes that neither the router nor the internet answered are not counted), so",
            "No network outage was recorded, but the router layer is not measured on eth0: the router did not answer enough probes.",
        ),
        (
            SupportLang::Uk,
            "eth0: роутер відповів на 299 із 600 запитів (без урахування запитів, коли не відповіли ні роутер, ні інтернет), тому",
            "Обривів мережі не зафіксовано, але рівень роутера не виміряно (eth0): роутер відповів на замалу частину запитів.",
        ),
    ];
    for (lang, limit, headline) in rows {
        let p = pack(std::slice::from_ref(&s), Audience::Isp, lang);
        assert_eq!(p.verdict_headline, headline, "{lang:?}");
        assert!(p.session_limits.iter().any(|l| l.starts_with(limit)), "{lang:?}: {:?}", p.session_limits);
    }
}

/// Task 0525: the provider and the landlord get no notes on the measuring host that change no
/// result; a note that limits a result stays.
#[test]
fn only_the_admin_pack_lists_the_host_temperature_and_the_data_retention() {
    let hot = Record::Host(HostSample { temp_c: Some(87.0), cpu_pct: Some(97.0), ..Default::default() });
    let mut s = judged("a", "kitchen", &sample(), vec![hot]);
    // The session loader adds this one, not the analyzer (`lw-session/src/kept.rs`).
    s.report.findings_msg.push(lw_model::msg!(
        "f_retention_age_waits",
        "Age deletion waits: the clock is not in sync since {since} ({n} old days kept).",
        since = "2026-12-08 14:02 UTC",
        n = 4
    ));
    // (language, temperature, retention, CPU)
    let rows = [
        (SupportLang::En, "temperature peaked at 87.0", "Age deletion waits", "CPU peaked at 97%"),
        (SupportLang::Uk, "87.0", "Видалення за віком чекає", "97%"),
    ];
    for (lang, temp, retention, cpu) in rows {
        for (audience, admin) in [(Audience::Isp, false), (Audience::Landlord, false), (Audience::Admin, true)] {
            let p = pack(std::slice::from_ref(&s), audience, lang);
            let has = |needle: &str| p.findings.iter().any(|f| f.contains(needle));
            assert_eq!((has(temp), has(retention), has(cpu)), (admin, admin, true), "{lang:?} {audience:?}: {:#?}", p.findings);
        }
    }
}
