//! Task 0354: our speed test is own activity only on the interface it loads. The live loop
//! stamps the samples ([`TickFacts::stamp`]); the session loader reads them (full load and
//! `--reclassify`), so this row goes through both.

use super::*;
use crate::config::Classify;
use crate::model::{Envelope, LinkState, MultiResult, ProbeResult, Record};

/// One tick of a path: the gateway answers; the internet answers when `net` is true.
pub(super) fn sample(iface: &str, role: IfaceRole, net: bool) -> Sample {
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
        isp: None,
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

/// The internet of `eth0` is dead in these ticks (12 s: a load episode would be at most 45 s).
const ETH_DOWN: std::ops::Range<i64> = 40..52;

/// Records 120 ticks of `wlo1` and `eth0` into `dir` as the live loop stamps and classifies them
/// ([`TickFacts::stamp`], [`PathSet::feed`]). Our speed test loads `speedtest` (if any) in ticks
/// 30..60. Returns the `speedtest_active` flag of each recorded `eth0` sample.
fn record(dir: &std::path::Path, speedtest: Option<&str>) -> Vec<bool> {
    let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut cfg = Classify::default();
    cfg.resolve(1000);
    let paths = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];
    let mut set = PathSet::new(&cfg, paths.iter().map(|(name, _)| *name), t0);
    let mut hop = IspHop::new(None);
    let (mut lines, mut eth_flags) = (String::new(), vec![]);
    for i in 0..120i64 {
        let at = t0 + chrono::Duration::seconds(i);
        let speedtest_iface = speedtest.filter(|_| (30..60).contains(&i)).map(str::to_string);
        let facts = TickFacts {
            at,
            period: Duration::from_secs(1),
            overrun: false,
            host_late: false,
            speedtest_iface,
            scanning: HashSet::new(),
            scans: Default::default(),
        };
        set.begin_tick();
        for (name, role) in paths {
            let mut s = sample(name, role, !(name == "eth0" && ETH_DOWN.contains(&i)));
            facts.stamp(&mut s);
            set.feed(&mut hop, &mut s, facts.host_late, at).expect("a path of the run");
            if name == "eth0" {
                eth_flags.push(s.speedtest_active);
            } else if speedtest.is_some() && (30..60).contains(&i) {
                assert!(s.speedtest_active, "tick {i}: the tested interface is own activity");
            }
            let env = Envelope { v: 1, run: "r1".into(), seq: (2 * i + 1) as u64, ts: at, mono_ns: 0, rec: Record::Sample(s) };
            lines += &(serde_json::to_string(&env).unwrap() + "\n");
        }
    }
    std::fs::write(dir.join("samples-20270115.jsonl"), lines).unwrap();
    eth_flags
}

/// The `eth0` episodes of the session in `dir`: start, end, cause, attribution, own flag, and
/// whether the report counts it as load-provoked.
fn eth_episodes(dir: &std::path::Path, reclassify: bool) -> Vec<String> {
    let r = lw_session::load(dir, &lw_session::LoadOpts { reclassify, ..Default::default() }).unwrap().report;
    r.episodes
        .iter()
        .filter(|e| e.iface == "eth0")
        .map(|e| {
            let load = crate::analyze::is_load_provoked(e);
            format!("{} {} {:?} {:?} speedtest {} load {load}", e.start, e.end, e.cause, e.finding.attribution, e.speedtest_active)
        })
        .collect()
}

/// A test on `wlo1` and a real outage beyond the router on `eth0` in the same window: the `eth0`
/// samples are not own activity, and the report gives `eth0` the same episode as without the
/// test (not a load episode). Before task 0354 every path got the flag.
#[test]
fn a_speed_test_on_one_path_leaves_an_outage_on_the_other_path_network_evidence() {
    let (tested, alone) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let flags = record(tested.path(), Some("wlo1"));
    record(alone.path(), None);
    for reclassify in [false, true] {
        let (got, want) = (eth_episodes(tested.path(), reclassify), eth_episodes(alone.path(), reclassify));
        assert_eq!(want.len(), 1, "reclassify {reclassify}: one eth0 episode without the test: {want:?}");
        assert!(want[0].ends_with("speedtest false load false"), "reclassify {reclassify}: {want:?}");
        assert_eq!(got, want, "reclassify {reclassify}");
    }
    assert!(flags.iter().all(|f| !f), "eth0 got the speed-test flag of wlo1");
}
