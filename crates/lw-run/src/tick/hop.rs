//! Classification of one sample in the live loop, with the run-wide memory of the ISP hop.
//!
//! "ISP hop known" means "the hop answered echo in this run" (ADR 0009). The memory ([`IspHop`])
//! lives in `Ctx`, so a tick loop that `supervise` restarts in the same run keeps it. It belongs
//! to one hop address: a new address from discovery is not known until it answers. A hop set in
//! the config or found by discovery that never answers says nothing about the line: a failure
//! beyond the router is then `wan_down`, not `isp_down`.
//!
//! Recorded sessions keep no hop address in a sample. `isp_loop` writes the note
//! `analyze::hop::change_note` when discovery changes the address, and `analyze::hop::HopKnown`
//! (used by the analyzer and `--reclassify`) reads it. The tests below feed one input to this
//! loop and to the session loader and compare the answers.

use crate::classify::{PathClassifier, Transition};
use crate::model::Sample;
use std::net::Ipv4Addr;

/// The ISP hop of this run: its address (config or discovery) and whether it answered echo
/// since that address was set (on any interface).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct IspHop {
    addr: Option<Ipv4Addr>,
    seen: bool,
}

impl IspHop {
    /// A hop set in the config (or none): not known until it answers.
    pub(crate) fn new(addr: Option<Ipv4Addr>) -> Self {
        Self { addr, seen: false }
    }

    pub(crate) fn addr(self) -> Option<Ipv4Addr> {
        self.addr
    }

    pub(crate) fn known(self) -> bool {
        self.seen
    }

    /// Discovery found `addr`. A new address starts unknown: the answers of the old hop say
    /// nothing about it.
    pub(crate) fn set(&mut self, addr: Ipv4Addr) {
        if self.addr != Some(addr) {
            *self = Self::new(Some(addr));
        }
    }

    /// Keeps what a tick learned on its copy `tick` (taken at the start of the tick). An answer
    /// counts only when the hop that the tick probed is still the hop: discovery can change it
    /// while the tick runs.
    pub(crate) fn merge(&mut self, tick: IspHop) {
        if tick.seen && tick.addr.is_some() && tick.addr == self.addr {
            self.seen = true;
        }
    }
}

/// Feeds one sample to the classifier of its interface: updates the ISP hop memory first, then
/// returns the instantaneous state and a debounced transition. `hop` is the copy of the tick:
/// the sample probed its address. The classifier keeps the DNS memory and the scan tail
/// (`PathClassifier::feed`), the same as `--reclassify`.
pub(crate) fn classify_sample(
    c: &mut PathClassifier,
    hop: &mut IspHop,
    s: &Sample,
    at: chrono::DateTime<chrono::Utc>,
) -> (crate::model::PathState, Option<Transition>) {
    hop.seen |= s.isp.as_ref().is_some_and(|i| i.ok);
    c.feed(s, hop.known(), at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify;
    use crate::config::Classify;
    use crate::model::{IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Verdict};
    use std::net::Ipv4Addr;

    /// One tick of a path whose gateway answers. `isp`: the configured hop answered or not;
    /// `net`: the internet answered or not.
    fn sample(iface: &str, role: IfaceRole, isp: bool, net: bool) -> Sample {
        let probe = |ok: bool| if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
        Sample {
            v6: Default::default(),
            iface: iface.into(),
            role,
            link: Some(LinkState {
                v6: Default::default(),
                present: true,
                up: true,
                carrier: true,
                ipv4: Some(Ipv4Addr::new(192, 0, 2, 5)),
                prefix_len: Some(24),
                gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
                rx_bytes: 0,
                tx_bytes: 0,
            }),
            gw: Some(probe(true)),
            isp: Some(probe(isp)),
            net: MultiResult { ok: if net { 3 } else { 0 }, of: 3, rtt_ms: net.then_some(15.0), host_ms: None },
            tcp: None,
            dns: None,
            rx_delta: Some(0),
            tx_delta: Some(0),
            state: PathState::Unknown,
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

    /// The path as the live verdict reads it: its state and the router answers that `c` counted.
    fn with_evidence(role: IfaceRole, state: PathState, c: &PathClassifier) -> classify::VerdictPath {
        classify::VerdictPath { gateway: c.gateway_evidence(), ..classify::VerdictPath::new(role, state) }
    }

    /// Both paths run 5 good ticks, then 10 ticks without internet. `isp_ok(i)`: the hop
    /// answered at tick `i`. Returns the last instantaneous state of each path and the verdict.
    fn run(isp_ok: impl Fn(u32) -> bool) -> (PathState, PathState, Verdict) {
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let cfg = Classify { debounce_ticks: 3, window_ticks: 10, ..Classify::default() };
        let paths = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];
        let mut cs: Vec<_> = paths.iter().map(|_| PathClassifier::new(cfg.clone(), t0)).collect();
        let mut hop = IspHop::new(Some(Ipv4Addr::new(198, 51, 100, 1)));
        let mut inst = [PathState::Unknown; 2];
        for i in 0..15 {
            let at = t0 + chrono::Duration::seconds(i64::from(i));
            for (k, ((name, role), c)) in paths.iter().zip(cs.iter_mut()).enumerate() {
                inst[k] = classify_sample(c, &mut hop, &sample(name, *role, isp_ok(i), i < 5), at).0;
            }
        }
        let shown: Vec<_> = paths.iter().zip(&cs).map(|((_, r), c)| with_evidence(*r, c.state(), c)).collect();
        (inst[0], inst[1], classify::verdict_of(&shown, hop.known()))
    }

    /// Task 0204 item 2: the live DNS memory ignores a query lost in the scan tail, as the
    /// classifier and `--reclassify` do. Scan ticks 100..106; queries lost at 107 (the tail) and
    /// 117. Control: without the scan the two losses in a row are `dns_down`.
    #[test]
    fn a_dns_query_lost_in_the_scan_tail_does_not_count() {
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        for (name, scan, want) in [("scan", true, PathState::Ok), ("control: no scan", false, PathState::DnsDown)] {
            let mut c = PathClassifier::new(Classify::default(), t0);
            let mut hop = IspHop::new(Some(Ipv4Addr::new(198, 51, 100, 1)));
            let mut last = PathState::Unknown;
            for i in 0..=117 {
                let mut s = sample("wlo1", IfaceRole::Wifi, true, true);
                s.scan_active = scan && (100..106).contains(&i);
                s.dns = match i {
                    90 => Some(ProbeResult::ok(20.0)),
                    107 | 117 => Some(ProbeResult::fail("timeout")),
                    _ => None,
                };
                last = classify_sample(&mut c, &mut hop, &s, t0 + chrono::Duration::seconds(i)).0;
            }
            assert_eq!(last, want, "{name}");
        }
    }

    /// The interface of the default route of the test host: its link has an address and a
    /// gateway, so its samples reach the ISP rule of `classify::instant_state`.
    fn routed_iface() -> Option<String> {
        let names = std::fs::read_dir("/sys/class/net").ok()?.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned());
        names.into_iter().find(|n| crate::link::read(n).is_some_and(|l| l.carrier && l.ipv4.is_some() && l.gateway.is_some()))
    }

    /// A `Ctx` for `tick_loop` on `iface`. Every target is in TEST-NET-1 (RFC 5737) and never
    /// answers: the gateway is not seen, the internet fails, the ISP hop fails.
    async fn silent_ctx(dir: &std::path::Path, iface: &str, hop: IspHop) -> (crate::Ctx, tokio::sync::watch::Sender<bool>) {
        use std::sync::{Arc, Mutex, RwLock};
        let silent = |n| std::net::IpAddr::from([192, 0, 2, n]);
        let mut cfg = crate::config::Config { data_dir: dir.to_path_buf(), ..Default::default() };
        cfg.targets.gateway = Some(silent(1));
        cfg.targets.internet = vec![silent(10)];
        cfg.targets.tcp = Vec::new();
        cfg.targets.dns_servers = vec![silent(53)];
        cfg.intervals.probe_ms = 200;
        cfg.intervals.probe_timeout_ms = 100;
        let meta = crate::model::SessionMeta {
            v: 1,
            session: "restart".into(),
            started: chrono::Utc::now(),
            host: "test".into(),
            version: "0.0.0".into(),
            point: None,
            label: None,
            note: None,
            config: serde_json::json!({}),
            host_id: None,
            tz_offset_s: None,
            clock_synced: None,
            network: None,
            targets: Vec::new(),
            signals: None,
            adapters: Vec::new(),
        };
        let live = crate::live::Live::new();
        let (store, _) = crate::store::open(dir, meta, &cfg.storage, live.clone(), Arc::new(|| false)).await.unwrap();
        let (stop, shutdown) = tokio::sync::watch::channel(false);
        let ctx = crate::Ctx {
            cfg: Arc::new(cfg),
            store: Arc::new(store),
            live,
            ifaces: crate::hot_add::IfaceList::new(vec![(iface.to_string(), IfaceRole::Ethernet)]),
            hot_add: None,
            isp_hop: Arc::new(RwLock::new(hop)),
            speedtest: Default::default(),
            scanning_ifaces: Default::default(),
            scans: Default::default(),
            last_tick_mono: Default::default(),
            shutdown,
            started_mono: 0,
            security: Arc::new(Mutex::new(crate::security::SecurityMonitor::new())),
            fingerprint: Default::default(),
            notifier: None,
            evidence: Default::default(),
        };
        (ctx, stop)
    }

    /// The state of the first sample of `iface` on the feed taken at or after `since`.
    async fn first_state(
        feed: &mut tokio::sync::broadcast::Receiver<std::sync::Arc<crate::model::Envelope>>,
        iface: &str,
        since: chrono::DateTime<chrono::Utc>,
    ) -> PathState {
        let wait = async {
            loop {
                if let Ok(env) = feed.recv().await
                    && let crate::model::Record::Sample(s) = &env.rec
                    && s.iface == iface
                    && s.t.is_some_and(|t| t >= since)
                {
                    return s.state;
                }
            }
        };
        tokio::time::timeout(std::time::Duration::from_secs(10), wait).await.expect("no sample from the tick loop")
    }

    /// `supervise` restarts a stopped tick loop with the same `Ctx`. The restarted loop must keep
    /// what the run learned about the ISP hop: a failure beyond the router is then the line.
    /// The probes are a fake that answers nothing, so the test runs the same on a host without
    /// ping permission (the CI container; task 0500 r1 f2).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_restarted_tick_loop_keeps_the_hop_memory_of_the_run() {
        use super::super::{silent_net::SilentNet, tick_loop_on};
        static NET: SilentNet = SilentNet;
        // No early pass: a test that returns here cannot fail. CI and Docker have a default route.
        let iface = routed_iface().expect("the test host needs an interface with a default route (run it with a network)");
        let d = tempfile::tempdir().unwrap();
        let (ctx, _stop) = silent_ctx(d.path(), &iface, IspHop::new(Some(Ipv4Addr::new(192, 0, 2, 2)))).await;
        let mut feed = ctx.live.feed.subscribe();
        let summary = std::sync::Arc::new(std::sync::Mutex::new(crate::Summary::default()));
        let first = tokio::spawn(tick_loop_on(&NET, ctx.clone(), summary.clone()));
        let st = first_state(&mut feed, &iface, chrono::Utc::now()).await;
        assert_eq!(st, PathState::WanDown, "the hop has not answered in this run yet");
        // A tick of the first loop in which the hop answered gives its copy back to `Ctx`.
        let mut tick = ctx.isp();
        tick.seen = true;
        ctx.isp_hop.write().unwrap().merge(tick);
        first.abort();
        let _ = first.await;
        let restarted = chrono::Utc::now();
        let second = tokio::spawn(tick_loop_on(&NET, ctx.clone(), summary));
        let st = first_state(&mut feed, &iface, restarted).await;
        second.abort();
        assert_eq!(st, PathState::IspDown, "the restarted loop forgot that the hop answered in this run");
    }

    /// One run of paths wlo1 and eth0. Hop A answers at ticks `a_ok`; discovery sets hop B
    /// 0.5 s before tick `change` (the note); B answers at ticks `b_ok`. The internet fails at
    /// ticks `net_down`. `live`: instantaneous live states of one path in the outage; `want`:
    /// the live answer (dominant state, most frequent live verdict in the outage).
    struct HopCase {
        a_ok: std::ops::Range<i64>,
        change: i64,
        b_ok: std::ops::Range<i64>,
        net_down: std::ops::Range<i64>,
        live: &'static [(PathState, usize)],
        want: (PathState, Verdict),
    }

    /// Runs `c` in the live loop and writes the session as the store does: samples and events
    /// in their own files in `dir`. The live answer must be `c.live` and `c.want`.
    fn record_live(c: &HopCase, dir: &std::path::Path) {
        use crate::model::{Envelope, EventKind, Record};
        let (a, b) = (Ipv4Addr::new(198, 51, 100, 1), Ipv4Addr::new(198, 51, 100, 9));
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let at = |ms: i64| t0 + chrono::Duration::milliseconds(ms);
        let mut seq = 0;
        let mut line = |ts, rec| {
            seq += 1;
            serde_json::to_string(&Envelope { v: 1, run: "r1".into(), seq, ts, mono_ns: 0, rec }).unwrap() + "\n"
        };
        let mut cfg = Classify::default();
        cfg.resolve(1000);
        let paths = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];
        let mut cs: Vec<_> = paths.iter().map(|_| PathClassifier::new(cfg.clone(), t0)).collect();
        let mut hop = IspHop::new(Some(a));
        let (mut samples, mut events) = (String::new(), String::new());
        let (mut states, mut verdicts) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
        for i in 0..c.net_down.end + 50 {
            if i == c.change {
                // `isp_loop` between two ticks.
                events += &line(at(i * 1000 - 500), Record::Event(EventKind::Note { text: crate::analyze::hop::change_note(b, Some(a)) }));
                hop.set(b);
            }
            let mut tick = hop;
            let answers = if tick.addr() == Some(a) { c.a_ok.contains(&i) } else { c.b_ok.contains(&i) };
            let mut inst = Vec::new();
            for ((name, role), cl) in paths.iter().zip(cs.iter_mut()) {
                let mut s = sample(name, *role, answers, !c.net_down.contains(&i));
                s.t = Some(at(i * 1000));
                s.state = classify_sample(cl, &mut tick, &s, at(i * 1000)).0;
                inst.push(with_evidence(*role, s.state, cl));
                samples += &line(at(i * 1000), Record::Sample(s));
            }
            hop.merge(tick);
            if c.net_down.contains(&i) {
                *states.entry(format!("{:?}", inst[0].state)).or_insert(0) += 1;
                *verdicts.entry(format!("{:?}", classify::verdict_of(&inst, tick.known()))).or_insert(0usize) += 1;
            }
        }
        let want: std::collections::BTreeMap<_, _> = c.live.iter().map(|(s, n)| (format!("{s:?}"), *n)).collect();
        assert_eq!(states, want, "live states");
        let most = verdicts.iter().max_by_key(|(_, n)| **n).map(|(v, _)| v.clone());
        assert_eq!(most, Some(format!("{:?}", c.want.1)), "live verdicts: {verdicts:?}");
        std::fs::write(dir.join("samples-20270115.jsonl"), samples).unwrap();
        std::fs::write(dir.join("events-20270115.jsonl"), events).unwrap();
    }

    /// The same input in the live loop and in the session loader (`linkwatch analyze`, with and
    /// without `--reclassify`): discovery changes the hop while or before both paths lose the
    /// internet. The report must give the live answer for both episodes.
    #[test]
    fn the_analyzer_agrees_with_the_live_loop_when_discovery_changes_the_hop() {
        use PathState::{IspDown, WanDown};
        let cases = [
            // The outage starts after the note; B answers only after it.
            HopCase {
                a_ok: 0..100,
                change: 100,
                b_ok: 330..370,
                net_down: 200..320,
                live: &[(WanDown, 120)],
                want: (WanDown, Verdict::UpstreamProblem),
            },
            // The outage starts while A is known; the note comes in the outage (task 0179 item 1).
            HopCase {
                a_ok: 0..80,
                change: 100,
                b_ok: 0..0,
                net_down: 80..400,
                live: &[(IspDown, 20), (WanDown, 300)],
                want: (WanDown, Verdict::UpstreamProblem),
            },
            // The outage starts while B is unknown; B answers once in it (task 0179 item 3).
            HopCase {
                a_ok: 0..50,
                change: 50,
                b_ok: 150..151,
                net_down: 100..400,
                live: &[(IspDown, 249), (WanDown, 51)],
                want: (IspDown, Verdict::LineProblem),
            },
        ];
        for (n, c) in cases.iter().enumerate() {
            let d = tempfile::tempdir().unwrap();
            record_live(c, d.path());
            for reclassify in [false, true] {
                let r = lw_session::load(d.path(), &lw_session::LoadOpts { reclassify, ..Default::default() }).unwrap().report;
                let case = format!("case {n}, reclassify {reclassify}");
                assert_eq!(r.episodes.len(), 2, "{case}: {:#?}", r.episodes);
                for e in &r.episodes {
                    assert_eq!((e.state, e.cause), (c.want.0, c.want.1), "{case}: {e:#?}");
                }
            }
        }
    }

    #[test]
    fn a_new_hop_address_is_not_known_until_it_answers() {
        let (old, new) = (Ipv4Addr::new(198, 51, 100, 1), Ipv4Addr::new(198, 51, 100, 9));
        let mut hop = IspHop::new(Some(old));
        let mut tick = hop;
        tick.seen = true;
        hop.merge(tick);
        assert!(hop.known());
        hop.set(old);
        assert!(hop.known(), "the same address again keeps the memory");
        hop.set(new);
        assert_eq!((hop.addr(), hop.known()), (Some(new), false), "discovery changed the hop");
        // A tick that started before the change saw the old hop answer: that is not the new hop.
        hop.merge(tick);
        assert!(!hop.known());
        let mut tick = hop;
        tick.seen = true;
        hop.merge(tick);
        assert!(hop.known(), "the new hop answered");
    }

    #[test]
    fn a_configured_hop_that_never_answered_gives_wan_down_and_upstream_problem() {
        assert_eq!(run(|_| false), (PathState::WanDown, PathState::WanDown, Verdict::UpstreamProblem));
    }

    #[test]
    fn a_hop_that_answered_in_this_run_and_fails_now_is_the_line() {
        assert_eq!(run(|i| i < 5), (PathState::IspDown, PathState::IspDown, Verdict::LineProblem));
    }

    #[test]
    fn a_hop_that_still_answers_puts_the_failure_beyond_the_line() {
        assert_eq!(run(|_| true), (PathState::WanDown, PathState::WanDown, Verdict::InternetProblem));
    }
}
