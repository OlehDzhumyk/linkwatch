//! Re-runs the live path classifier over recorded samples.
//!
//! A recorded `Sample` keeps the raw probe results and the `state` that the classifier of the
//! recording version computed. The analyzer reads that recorded `state`, so a classifier fix
//! never reaches old sessions. [`Reclassifier`] replays `classify::PathClassifier` per interface,
//! in envelope order, and replaces `state` with the current classifier's answer.
//! It is a streaming transform: it keeps a small state per interface and per run, and never
//! buffers samples.
//!
//! What the replay mirrors from the live loop (`run/tick.rs`):
//! - one classifier per interface, new for each run (`Envelope::run`), so `gw_seen` restarts;
//! - the classifier settings come from the session `meta.config` (`classify` and
//!   `intervals.probe_ms`), else the defaults;
//! - the sample time is `Envelope::sample_time`;
//! - DNS: the latest `dns` result of the interface is the DNS input. A failed result counts only
//!   after 2 consecutive failures; a lost query during a speed test, Wi-Fi scan or scan tail is ignored; a
//!   lost carrier clears the DNS memory;
//! - the recorded `state` is the instantaneous state (`feed` result), as in the live loop;
//! - the ISP hop is known per run, as `analyze::hop::HopKnown` says: the same rule as the live
//!   loop and the analyzer. On a DOCSIS line the first hop never answers, so an internet outage
//!   is `wan_down`, not `isp_down`. The streams come in the order of `analyze::hop::event_first`.

use super::hop::HopKnown;
use crate::classify::PathClassifier;
use crate::model::Classify;
use crate::model::{Envelope, Record, SessionMeta};
use std::collections::HashMap;

pub struct Reclassifier {
    cfg: Classify,
    run: Option<String>,
    /// The classifier of each interface; it lives as long as one run.
    ifaces: HashMap<String, PathClassifier>,
    hop: HopKnown,
}

/// Classify settings of a session: `meta.config.classify` with ticks resolved for
/// `meta.config.intervals.probe_ms`. Defaults when `meta` or the keys are missing or invalid.
pub fn classify_cfg(meta: Option<&SessionMeta>) -> Classify {
    let probe_ms = meta.and_then(|m| m.config.pointer("/intervals/probe_ms")).and_then(|v| v.as_u64()).filter(|v| *v > 0).unwrap_or(1000);
    let mut cfg =
        meta.and_then(|m| m.config.get("classify")).and_then(|v| serde_json::from_value::<Classify>(v.clone()).ok()).unwrap_or_default();
    cfg.resolve(probe_ms);
    cfg
}

impl Reclassifier {
    pub fn new(cfg: Classify) -> Self {
        Self { cfg, run: None, ifaces: HashMap::new(), hop: HopKnown::default() }
    }

    pub fn for_session(meta: Option<&SessionMeta>) -> Self {
        Self::new(classify_cfg(meta))
    }

    /// Takes one envelope that the reader left out at the line cap, for the ISP hop rule only
    /// (`hop::HopKnown::seed`). A line left out can be a sample or an ISP hop note. A note
    /// counts for the samples after it. So the caller can call this between two calls of
    /// [`Reclassifier::apply`]: before the first sample that follows the note (`hop::event_first`).
    pub fn seed_hop(&mut self, e: &Envelope) {
        self.hop.seed(e);
    }

    /// Replaces `state` of a sample record. Other records stay as they are; the ISP hop note
    /// of an event counts for the samples after it. Call it in the order of each stream.
    pub fn apply(&mut self, env: &mut Envelope) {
        self.hop.push(env);
        let at = env.sample_time();
        let Envelope { run, rec, .. } = env;
        let Record::Sample(s) = rec else { return };
        if self.run.as_deref() != Some(run.as_str()) {
            // A new run starts its classifiers from nothing.
            self.run = Some(run.clone());
            self.ifaces.clear();
        }
        let cfg = &self.cfg;
        // Same rules as `run/tick.rs`: both call `PathClassifier::feed` on every tick.
        let classifier = self.ifaces.entry(s.iface.clone()).or_insert_with(|| PathClassifier::new(cfg.clone(), at));
        let (inst, _) = classifier.feed(s, self.hop.at(run), at);
        s.state = inst;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Sample};
    use std::net::Ipv4Addr;

    fn link_ok() -> LinkState {
        LinkState {
            v6: Default::default(),
            present: true,
            up: true,
            carrier: true,
            ipv4: Some(Ipv4Addr::new(192, 168, 0, 5)),
            prefix_len: Some(24),
            gateway: Some(Ipv4Addr::new(192, 168, 0, 1)),
            rx_bytes: 0,
            tx_bytes: 0,
        }
    }

    /// `gw` and `isp`: None = not probed, Some(ok).
    fn env(n: u64, gw: Option<bool>, isp: Option<bool>, net: u8, recorded: PathState) -> Envelope {
        let probe = |ok: bool| if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
        let s = Sample {
            v6: Default::default(),
            iface: "eth0".into(),
            role: IfaceRole::Ethernet,
            link: Some(link_ok()),
            gw: gw.map(probe),
            isp: isp.map(probe),
            net: MultiResult { ok: net, of: 3, rtt_ms: if net > 0 { Some(15.0) } else { None }, host_ms: None },
            tcp: None,
            dns: None,
            rx_delta: Some(0),
            tx_delta: Some(0),
            state: recorded,
            speedtest_active: false,
            scan_active: false,
            scan_external: None,
            overrun: false,
            t: None,
            freq_mhz: None,
            dns_class: None,
            dns_answer: None,
            dns_used: None,
            pkt_delta: None,
        };
        Envelope {
            v: 1,
            run: "r1".into(),
            seq: n,
            ts: chrono::DateTime::from_timestamp(1_800_000_000 + n as i64, 0).unwrap(),
            mono_ns: n * 1_000_000_000,
            rec: Record::Sample(s),
        }
    }

    fn state(e: &Envelope) -> PathState {
        match &e.rec {
            Record::Sample(s) => s.state,
            _ => panic!("not a sample"),
        }
    }

    fn run(rc: &mut Reclassifier, mut v: Vec<Envelope>) -> Vec<PathState> {
        v.iter_mut().for_each(|e| rc.apply(e));
        v.iter().map(state).collect()
    }

    #[test]
    fn isp_hop_that_never_answered_is_wan_down() {
        // DOCSIS: the first hop never answers. The old recording says isp_down.
        let mut v = Vec::new();
        for i in 0..5 {
            v.push(env(i, Some(true), Some(false), 3, PathState::Ok));
        }
        for i in 5..10 {
            v.push(env(i, Some(true), Some(false), 0, PathState::IspDown));
        }
        let mut rc = Reclassifier::new(Classify { debounce_ticks: 3, window_ticks: 10, ..Classify::default() });
        let out = run(&mut rc, v);
        assert!(out[5..].iter().all(|s| *s == PathState::WanDown), "{out:?}");
        assert!(out[..5].iter().all(|s| *s == PathState::Ok), "{out:?}");
    }

    #[test]
    fn isp_hop_that_answered_before_stays_isp_down() {
        let mut v = vec![env(0, Some(true), Some(true), 3, PathState::Ok)];
        v.push(env(1, Some(true), Some(false), 0, PathState::IspDown));
        let mut rc = Reclassifier::new(Classify::default());
        assert_eq!(run(&mut rc, v), vec![PathState::Ok, PathState::IspDown]);
    }

    #[test]
    fn isp_hop_seen_in_an_earlier_run_is_not_known_in_the_next_run() {
        let mut later = env(2, Some(true), Some(false), 0, PathState::IspDown);
        later.run = "r2".into();
        let v = vec![env(0, Some(true), Some(true), 3, PathState::Ok), env(1, Some(true), Some(false), 0, PathState::IspDown), later];
        let mut rc = Reclassifier::new(Classify::default());
        assert_eq!(run(&mut rc, v), vec![PathState::Ok, PathState::IspDown, PathState::WanDown]);
    }

    #[test]
    fn gateway_that_never_answered_is_not_lan_down() {
        let mut v = Vec::new();
        for i in 0..3 {
            v.push(env(i, Some(false), None, 3, PathState::Ok));
        }
        for i in 3..6 {
            v.push(env(i, Some(false), None, 0, PathState::LanDown));
        }
        let mut rc = Reclassifier::new(Classify::default());
        let out = run(&mut rc, v);
        assert!(out[3..].iter().all(|s| *s == PathState::WanDown), "{out:?}");
    }

    #[test]
    fn gateway_that_answered_before_is_lan_down() {
        let v = vec![env(0, Some(true), None, 3, PathState::Ok), env(1, Some(false), None, 0, PathState::LanDown)];
        let mut rc = Reclassifier::new(Classify::default());
        assert_eq!(run(&mut rc, v), vec![PathState::Ok, PathState::LanDown]);
    }

    #[test]
    fn states_the_classifier_agrees_with_stay_the_same() {
        let mut v = Vec::new();
        let mut want = Vec::new();
        for i in 0..4 {
            v.push(env(i, Some(true), Some(true), 3, PathState::Ok));
            want.push(PathState::Ok);
        }
        v.push(env(4, Some(true), Some(true), 0, PathState::WanDown));
        want.push(PathState::WanDown);
        v.push(env(5, Some(true), Some(false), 0, PathState::IspDown));
        want.push(PathState::IspDown);
        v.push(env(6, Some(false), Some(false), 0, PathState::LanDown));
        want.push(PathState::LanDown);
        let mut rc = Reclassifier::new(Classify::default());
        assert_eq!(run(&mut rc, v), want);
    }

    #[test]
    fn dns_needs_two_counted_failures() {
        // (name, ticks with a DNS query and whether it was lost, own scan ticks, state at the last query)
        type Row = (&'static str, &'static [(u64, bool)], std::ops::Range<u64>, PathState);
        let rows: [Row; 3] = [
            ("one lost query", &[(0, true), (1, false)], 0..0, PathState::Ok),
            ("two lost queries in a row", &[(0, true), (1, false), (2, false)], 0..0, PathState::DnsDown),
            // Task 0204 item 2: the query lost in the scan tail does not count, as in the classifier.
            ("a loss in the scan tail and one later", &[(90, true), (107, false), (117, false)], 100..106, PathState::Ok),
        ];
        for (name, queries, scan, want) in rows {
            let last = queries.last().unwrap().0;
            let v = (0..=last)
                .map(|n| {
                    let mut e = env(n, Some(true), None, 3, PathState::Ok);
                    if let Record::Sample(s) = &mut e.rec {
                        s.scan_active = scan.contains(&n);
                        s.dns = queries
                            .iter()
                            .find(|q| q.0 == n)
                            .map(|q| if q.1 { ProbeResult::ok(20.0) } else { ProbeResult::fail("timeout") });
                    }
                    e
                })
                .collect();
            let mut rc = Reclassifier::new(Classify::default());
            assert_eq!(run(&mut rc, v).last(), Some(&want), "{name}");
        }
    }

    fn hop_note(n: u64) -> Envelope {
        let text = super::super::hop::change_note(Ipv4Addr::new(198, 51, 100, 9), None);
        let mut e = env(n, None, None, 3, PathState::Ok);
        e.rec = Record::Event(crate::model::EventKind::Note { text });
        e
    }

    #[test]
    #[expect(clippy::disallowed_methods, reason = "the test thread bounds the time of a quadratic lookup; product code starts none")]
    fn the_hop_lookup_stays_linear_after_a_clock_step_back() {
        // Task 0187 item 1: after a step back the lookup scanned the answers of the run, so a long
        // run with a lossy hop took quadratic time: about 10^11 compares for this input (minutes).
        // The linear replay needs a few seconds. The test runs it in a thread and waits a fixed
        // time, so a quadratic version fails after that time and does not hang the run.
        const N: u64 = 1_000_000;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut rc = Reclassifier::new(Classify::default());
            let mut first = env(0, Some(true), Some(true), 3, PathState::Ok);
            first.ts += chrono::Duration::seconds(10);
            rc.apply(&mut first);
            for i in 1..N {
                if i == N / 2 {
                    rc.apply(&mut hop_note(i));
                }
                rc.apply(&mut env(i, Some(true), Some(i % 2 == 0), 3, PathState::Ok));
            }
            let _ = tx.send(());
        });
        rx.recv_timeout(std::time::Duration::from_secs(120)).expect("the replay is not linear in the samples");
    }
}
