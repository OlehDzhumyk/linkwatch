//! Task 0358 (review 0340 Gemini r1 f6, ANALYSIS-MAP D5): own traffic is no network evidence in
//! the loss window. The classifier keeps a heavy own-traffic tick in its 30-tick loss window, so
//! a 2-tick burst with partial loss keeps the path `degraded` for one window. The recorded states
//! come from the classifier (`Reclassifier`), as the live loop records them; the table loads each
//! session with and without `--reclassify`.

use super::hop::{at, sample, session};
use super::*;
use crate::analyze::reclassify::Reclassifier;
use crate::model::{PathState, Record};

/// Bytes in one tick of a burst: 40 Mbit/s at one tick per second, above the 10 Mbit/s limit.
const BURST_BYTES: u64 = 5_000_000;

/// How one Wi-Fi tick looks: partial loss (one of three internet targets lost), heavy own traffic.
#[derive(Clone, Copy, Default)]
pub(super) struct Tick {
    pub(super) partial_loss: bool,
    pub(super) heavy: bool,
}

/// A 10-minute session: `eth0` stays healthy, `wlo1` ticks are `tick(sec)`. The states are those
/// of the classifier, as recorded live.
pub(super) fn own_traffic_session(tick: impl Fn(i64) -> Tick) -> tempfile::TempDir {
    let mut samples = Vec::new();
    let mut mono = 0u64;
    let mut cls = Reclassifier::for_session(None);
    for sec in 0..600 {
        for iface in ["eth0", "wlo1"] {
            let mut env = sample(iface, sec, mono, true, true, PathState::Unknown);
            if let Record::Sample(s) = &mut env.rec {
                let t = if iface == "wlo1" { tick(sec) } else { Tick::default() };
                if t.partial_loss {
                    s.net.ok = 2;
                }
                if t.heavy {
                    s.rx_delta = BURST_BYTES;
                }
            }
            cls.apply(&mut env);
            samples.push(env);
            mono += 1;
        }
    }
    session(&samples, &[])
}

/// Three 2-tick bursts, 40 s apart (the input of task 0358).
pub(super) fn burst_at(sec: i64) -> bool {
    [100, 101, 140, 141, 180, 181].contains(&sec)
}

fn degraded_finding(r: &SessionResult) -> bool {
    r.report.findings_msg.iter().any(|m| m.code == "f_degraded")
}

fn wifi(r: &SessionResult) -> &crate::analyze::IfaceReport {
    r.report.ifaces.iter().find(|i| i.iface == "wlo1").unwrap()
}

#[test]
fn own_traffic_bursts_give_no_degraded_finding_but_idle_loss_does() {
    // Name, the Wi-Fi tick, a Degraded finding, the least longest Degraded run (s).
    type Row = (&'static str, fn(i64) -> Tick, bool, f64);
    let rows: [Row; 4] = [
        ("three heavy bursts with partial loss", |s| Tick { partial_loss: burst_at(s), heavy: burst_at(s) }, false, 0.0),
        ("control: the same loss on idle ticks", |s| Tick { partial_loss: burst_at(s), heavy: false }, true, 20.0),
        // A real run (every 5th tick lost from 100 s to 400 s) with a burst at its end: the
        // burst must not hide the run before it.
        (
            "real loss run, heavy burst at its end",
            |s| Tick { partial_loss: (100..400).contains(&s) && s % 5 == 0 || (398..400).contains(&s), heavy: (398..400).contains(&s) },
            true,
            250.0,
        ),
        ("real loss run, no burst", |s| Tick { partial_loss: (100..400).contains(&s) && s % 5 == 0, heavy: false }, true, 250.0),
    ];
    for (name, tick, want, least_run) in rows {
        let d = own_traffic_session(tick);
        for reclassify in [false, true] {
            let r = load(d.path(), &LoadOpts { reclassify, ..Default::default() }).unwrap();
            let w = wifi(&r);
            let what = format!("{name} (reclassify {reclassify}): {:?}, {} ticks", r.report.findings_msg, w.degraded_ticks);
            assert_eq!(degraded_finding(&r), want, "{what}");
            if want {
                assert!(w.degraded_longest_s >= least_run, "{what}: longest run {}", w.degraded_longest_s);
            } else {
                assert_eq!(w.degraded_ticks, 0, "{what}");
            }
            // Degraded is never an outage and own traffic never makes an incident here.
            assert!(r.report.episodes.is_empty(), "{what}: {:?}", r.report.episodes);
        }
    }
    // The recorded states hold the defect the analyzer must not count: the classifier still
    // marks the idle ticks after a burst `degraded`.
    let d = own_traffic_session(|s| Tick { partial_loss: burst_at(s), heavy: burst_at(s) });
    let text = std::fs::read_to_string(d.path().join("samples-20270115.jsonl")).unwrap();
    let after = format!("\"ts\":{}", serde_json::to_string(&at(110)).unwrap());
    let line = text.lines().find(|l| l.contains(&after) && l.contains("wlo1")).unwrap();
    assert!(line.contains("\"degraded\""), "{line}");
}
