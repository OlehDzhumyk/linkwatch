//! The ISP hop rule (ADR 0009) on whole session folders: a clock step back with a note of a new
//! hop address, and the web line cap (task 0187).

use super::*;
use crate::model::{Envelope, EventKind, IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Record, Sample, Verdict};
use chrono::{DateTime, Utc};

pub(super) fn at(sec: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap()
}

/// A sample of `iface` at second `sec`, written at monotonic second `mono`. The gateway answers;
/// `isp`: the ISP hop answered; `net`: the internet answered.
pub(super) fn sample(iface: &str, sec: i64, mono: u64, isp: bool, net: bool, state: PathState) -> Envelope {
    let probe = |ok: bool| if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
    let role = if iface == "eth0" { IfaceRole::Ethernet } else { IfaceRole::Wifi };
    let s = Sample {
        v6: Default::default(),
        iface: iface.into(),
        role,
        link: Some(LinkState {
            present: true,
            up: true,
            carrier: true,
            ipv4: Some("192.168.0.20".parse().unwrap()),
            gateway: Some("192.168.0.1".parse().unwrap()),
            ..Default::default()
        }),
        gw: Some(probe(true)),
        isp: Some(probe(isp)),
        net: MultiResult { ok: if net { 3 } else { 0 }, of: 3, rtt_ms: net.then_some(15.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state,
        speedtest_active: false,
        scan_active: false,
        scan_external: None,
        overrun: false,
        t: Some(at(sec)),
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    };
    Envelope { v: 1, run: "r1".into(), seq: mono, ts: at(sec), mono_ns: mono * 1_000_000_000, rec: Record::Sample(s) }
}

pub(super) fn note(sec: i64, mono: u64) -> Envelope {
    let text = crate::analyze::hop::change_note(std::net::Ipv4Addr::new(198, 51, 100, 9), None);
    Envelope { v: 1, run: "r1".into(), seq: mono, ts: at(sec), mono_ns: mono * 1_000_000_000, rec: Record::Event(EventKind::Note { text }) }
}

fn write(dir: &Path, name: &str, envs: &[Envelope]) {
    let text: String = envs.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
    std::fs::write(dir.join(name), text).unwrap();
}

pub(super) fn session(samples: &[Envelope], events: &[Envelope]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("meta.json"), META).unwrap();
    write(d.path(), "samples-20270115.jsonl", samples);
    write(d.path(), "events-20270115.jsonl", events);
    d
}

/// Per episode: interface, dominant state, layer verdict, ticks.
fn episodes(r: &SessionResult) -> Vec<(String, PathState, Verdict, u32)> {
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

/// Two paths, one tick per second: the hop answers up to `last_answer`, then nothing beyond the
/// router answers. The recorded state is `isp_down`.
fn outage_after(last_answer: i64, end: i64) -> Vec<Envelope> {
    let mut samples = Vec::new();
    for s in 0..=end {
        for (i, iface) in ["eth0", "wlo1"].into_iter().enumerate() {
            let up = s <= last_answer;
            let state = if up { PathState::Ok } else { PathState::IspDown };
            samples.push(sample(iface, s, 10 * s as u64 + i as u64, up, up, state));
        }
    }
    samples
}

/// The episodes of a capped load must be those of the full load, whose state is `want`.
fn assert_cap_keeps_episodes(dir: &Path, max: usize, cut_stream: &str, want: PathState) {
    for reclassify in [false, true] {
        let full = load(dir, &LoadOpts { reclassify, ..Default::default() }).unwrap();
        let cut = load(dir, &LoadOpts { reclassify, max_lines: Some(max), ..Default::default() }).unwrap();
        let streams: Vec<&str> =
            cut.report.findings_msg.iter().filter(|m| m.code == "f_lines_cut").map(|m| m.args["stream"].as_str()).collect();
        assert_eq!(streams, [cut_stream], "the cap cut this stream only");
        assert!(!full.report.episodes.is_empty() && episodes(&full).iter().all(|e| e.1 == want), "{:?}", episodes(&full));
        // The cap shortens the episodes; what they say must not change.
        let said = |r: &SessionResult| episodes(r).into_iter().map(|e| (e.0, e.1, e.2)).collect::<Vec<_>>();
        assert_eq!(said(&cut), said(&full), "reclassify {reclassify}");
    }
}

#[test]
fn a_hop_note_that_only_the_event_cap_leaves_out_still_counts() {
    // A new hop that never answers is noted at 10. Many later events push the note over the
    // limit; the samples fit in it.
    let mut events = vec![note(10, 105)];
    events.extend((0..200).map(|i| {
        let rec = Record::Event(EventKind::Note { text: "filler".into() });
        Envelope { rec, ..note(100, 1000 + i) }
    }));
    let d = session(&outage_after(5, 60), &events);
    assert_cap_keeps_episodes(d.path(), 150, "events", PathState::WanDown);
}

#[test]
fn the_seed_does_not_stop_at_a_left_out_line_that_looks_like_the_first_kept_one() {
    // A left-out line has the `seq` and `run` of the first kept line, before the only answers of
    // the hop.
    let mut samples = outage_after(5, 60);
    let max = 80;
    let first_kept_seq = samples[samples.len() - max].seq;
    samples.insert(0, Envelope { seq: first_kept_seq, ..sample("eth0", 0, 0, false, true, PathState::Ok) });
    let d = session(&samples, &[]);
    assert_cap_keeps_episodes(d.path(), max, "samples", PathState::IspDown);
}

#[test]
fn whole_days_that_the_cap_leaves_out_seed_the_answer_and_the_note_in_order() {
    // Day 1: the hop answers. Day 2: the outage. The cap keeps the end of day 2 only. With a
    // note of a new hop after the answers, the hop is not known; without it, it is.
    for (noted, want) in [(false, PathState::IspDown), (true, PathState::WanDown)] {
        let samples = outage_after(5, 60);
        let (day1, day2) = samples.split_at(20);
        let events = if noted { vec![note(8, 85)] } else { Vec::new() };
        let d = session(day2, &events);
        std::fs::rename(d.path().join("samples-20270115.jsonl"), d.path().join("samples-20270116.jsonl")).unwrap();
        write(d.path(), "samples-20270115.jsonl", day1);
        assert_cap_keeps_episodes(d.path(), 60, "samples", want);
    }
}

#[test]
fn a_day_that_is_left_out_builds_records_only_for_the_lines_that_change_the_hop_state() {
    // 100 answers on each of two paths, with one note in the middle.
    let samples: Vec<Envelope> = outage_after(99, 99);
    // A note that is not about the hop changes nothing and is not handed on.
    let other = |sec, mono| Envelope { rec: Record::Event(EventKind::Note { text: "filler".into() }), ..note(sec, mono) };
    let d = session(&samples, &[other(20, 205), note(50, 505), other(70, 705)]);
    let mut built = Vec::new();
    let day_after = chrono::NaiveDate::from_ymd_opt(2027, 1, 16).unwrap();
    crate::session::seed::HopSeed::new(d.path(), true).whole_days(d.path(), day_after, &mut |e| built.push(e.mono_ns / 1_000_000_000));
    assert_eq!(built, [0, 505, 510], "the first answer, the note, the first answer after it");
}
