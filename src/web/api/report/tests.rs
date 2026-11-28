//! The running session is read incrementally; its report must be the one a full read gives.

use super::*;
use crate::model::{EventKind, HostAlertKind, LinkState, MultiResult, ProbeResult, Record, Sample};
use crate::store::synth::{self, SynthSession};
use chrono::{Duration, TimeZone};

fn base() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap()
}

fn sample(state: PathState) -> Record {
    let bad = state == PathState::LanDown;
    Record::Sample(Sample {
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        link: LinkState::default(),
        gw: Some(if bad { ProbeResult::fail("timeout") } else { ProbeResult::ok(4.0) }),
        isp: None,
        net: MultiResult { ok: if bad { 0 } else { 3 }, of: 3, rtt_ms: Some(12.0) },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        t: None,
        freq_mhz: Some(5180),
        pkt_delta: None,
    })
}

/// Writes ticks `from..to` (one per second; seconds 100..110 of every 300 are an outage).
fn write(s: &mut SynthSession, from: i64, to: i64) {
    for i in from..to {
        let bad = (100..110).contains(&(i % 300));
        let mut recs = vec![sample(if bad { PathState::LanDown } else { PathState::Ok })];
        if i % 300 == 150 {
            recs.push(Record::Event(EventKind::HostAlert { alert: HostAlertKind::HighCpu, detail: "cpu".into(), iface: None }));
        }
        s.write(base() + Duration::seconds(i), recs);
    }
}

fn as_json(r: &Report) -> serde_json::Value {
    serde_json::to_value(r).unwrap()
}

#[test]
fn running_report_equals_a_full_read_after_every_refresh() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    let dir = s.dir().to_path_buf();
    let mut running = RunningSession::default();
    let mut next = 0;
    for end in [250, 280, 700, 1200] {
        write(&mut s, next, end);
        next = end;
        let live = running.report(&dir).unwrap();
        let full = analyze_session_raw(&dir).unwrap();
        assert_eq!(as_json(&live), as_json(&full), "after tick {end}");
    }
    assert!(!analyze_session_raw(&dir).unwrap().episodes.is_empty());
    s.finish().unwrap();
}

#[test]
fn running_session_is_forgotten_when_another_session_is_current() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    write(&mut s, 0, 20);
    let dir = s.dir().to_path_buf();
    let mut running = RunningSession::default();
    running.report(&dir).unwrap();
    running.keep_only(Some(&dir));
    assert!(running.0.is_some(), "the running session stays");
    running.keep_only(Some(&d.path().join("other")));
    assert!(running.0.is_none(), "a session that is not running is dropped");
    running.report(&dir).unwrap();
    running.keep_only(None);
    assert!(running.0.is_none());
    assert!(running.report(&d.path().join("missing")).is_err());
    s.finish().unwrap();
}
