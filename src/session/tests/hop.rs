//! The ISP hop rule (ADR 0009) on whole session folders: a clock step back with a note of a new
//! hop address, and the web line cap (task 0187).

use super::*;
use crate::model::{Envelope, EventKind, IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Record, Sample, Verdict};
use chrono::{DateTime, Utc};

fn at(sec: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap()
}

/// A sample of `iface` at second `sec`, written at monotonic second `mono`. The gateway answers;
/// `isp`: the ISP hop answered; `net`: the internet answered.
fn sample(iface: &str, sec: i64, mono: u64, isp: bool, net: bool, state: PathState) -> Envelope {
    let probe = |ok: bool| if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
    let role = if iface == "eth0" { IfaceRole::Ethernet } else { IfaceRole::Wifi };
    let s = Sample {
        iface: iface.into(),
        role,
        link: LinkState { present: true, up: true, carrier: true, ..Default::default() },
        gw: Some(probe(true)),
        isp: Some(probe(isp)),
        net: MultiResult { ok: if net { 3 } else { 0 }, of: 3, rtt_ms: net.then_some(15.0) },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state,
        speedtest_active: false,
        scan_active: false,
        overrun: false,
        t: Some(at(sec)),
        freq_mhz: None,
        pkt_delta: None,
    };
    Envelope { v: 1, run: "r1".into(), seq: mono, ts: at(sec), mono_ns: mono * 1_000_000_000, rec: Record::Sample(s) }
}

fn note(sec: i64, mono: u64) -> Envelope {
    let text = crate::analyze::hop::change_note(std::net::Ipv4Addr::new(198, 51, 100, 9), None);
    Envelope { v: 1, run: "r1".into(), seq: mono, ts: at(sec), mono_ns: mono * 1_000_000_000, rec: Record::Event(EventKind::Note { text }) }
}

fn write(dir: &Path, name: &str, envs: &[Envelope]) {
    let text: String = envs.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
    std::fs::write(dir.join(name), text).unwrap();
}

fn session(samples: &[Envelope], events: &[Envelope]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("meta.json"), META).unwrap();
    write(d.path(), "samples-20270115.jsonl", samples);
    write(d.path(), "events-20270115.jsonl", events);
    d
}

/// Per episode: interface, dominant state, layer verdict, ticks.
fn episodes(r: &SessionResult) -> Vec<(String, PathState, Option<Verdict>, u32)> {
    r.report.episodes.iter().map(|e| (e.iface.clone(), e.state, e.cause, e.ticks)).collect()
}

#[test]
fn a_note_after_a_clock_step_back_does_not_reach_the_ticks_before_the_step() {
    // The hop answers at 0 and fails from 1 to 60: a line outage, recorded isp_down. Then the
    // wall clock steps back 60 s. Discovery finds a new hop; its note gets the stepped time 2,
    // but it was written after every tick before the step.
    let mut samples = vec![sample("eth0", 0, 0, true, true, PathState::Ok)];
    samples.extend((1..=60).map(|s| sample("eth0", s, s as u64, false, false, PathState::IspDown)));
    samples.extend((1..=10).map(|s| sample("eth0", s, s as u64 + 61, true, true, PathState::Ok)));
    let d = session(&samples, &[note(2, 63)]);
    let r = load(d.path(), &LoadOpts::default()).unwrap();
    let eth: Vec<_> = episodes(&r).into_iter().filter(|e| e.3 >= 60).collect();
    assert_eq!(eth.len(), 1, "{:?}", episodes(&r));
    // One path: the layer verdict is `single_path`; the state tells the line from upstream.
    assert_eq!(eth[0].1, PathState::IspDown, "the hop answered before the outage");
}

#[test]
fn the_web_line_cap_gives_the_same_episodes_as_the_cli() {
    // The hop answers in the first tick only. The cap leaves that tick out; the report of the
    // rest must not change: the ISP hop was still known (task 0187 item 3).
    for (isp_down, want) in [(true, PathState::IspDown), (false, PathState::WanDown)] {
        let recorded = if isp_down { PathState::IspDown } else { PathState::WanDown };
        let mut samples = Vec::new();
        for (i, iface) in ["eth0", "wlo1"].into_iter().enumerate() {
            samples.push(sample(iface, 0, i as u64, true, true, PathState::Ok));
        }
        for s in 1..=30 {
            for (i, iface) in ["eth0", "wlo1"].into_iter().enumerate() {
                samples.push(sample(iface, s, 2 * s as u64 + i as u64, false, false, recorded));
            }
        }
        let d = session(&samples, &[]);
        let full = load(d.path(), &LoadOpts::default()).unwrap();
        let cut = load(d.path(), &LoadOpts { max_lines: Some(60), ..Default::default() }).unwrap();
        assert!(cut.report.findings_msg.iter().any(|m| m.code == "f_lines_cut"), "the cap cut the first tick");
        assert!(episodes(&full).iter().all(|e| e.1 == want), "{:?}", episodes(&full));
        assert_eq!(episodes(&cut), episodes(&full), "recorded {recorded:?}");
    }
}
