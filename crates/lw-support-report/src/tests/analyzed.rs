//! Packs of sessions that the real analyzer judged (tasks 0200, 0525): what a reader of the pack
//! sees of the measured speed.

use super::*;
use crate::analyze::{Analyzer, Opts};
use lw_model::{Envelope, LinkState, MultiResult, ProbeResult, Record, Sample, SpeedResult};

/// Ten minutes of the path `eth0` with a sample per second and the speed tests `speeds` (Mbit/s).
fn session(id: &str, label: &str, speeds: &[f64]) -> SessionResult {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let env = |s: i64, rec| Envelope { v: 1, run: "r".into(), seq: 0, ts: t0 + Duration::seconds(s), mono_ns: 0, rec };
    let mut a = Analyzer::new(Opts::default());
    for i in 0..600 {
        a.push(&env(i, Record::Sample(sample())));
    }
    for (k, mbps) in (0..).zip(speeds) {
        let r = SpeedResult { iface: "eth0".into(), bytes: 1, secs: 8.0, mbps: Some(*mbps), ..Default::default() };
        a.push(&env(100 + 60 * k, Record::Speed(r)));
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
        link: LinkState::default(),
        gw: Some(ProbeResult::ok(1.0)),
        isp: None,
        net: MultiResult { ok: 3, of: 3, rtt_ms: Some(15.0) },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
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
