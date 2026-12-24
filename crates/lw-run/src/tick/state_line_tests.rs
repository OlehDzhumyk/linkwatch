//! Task 0552 (from 0546): the tick loop gives the journal line of a path state change. The
//! samples go through `Paths::record`, the step of the live tick loop: without its
//! `StateChange` emit there is no line. Addresses are documentation ranges.

use super::probed_tests::empty_sample;
use super::*;
use crate::log::capture::capture;

/// A linked Wi-Fi sample: the gateway answers; the internet targets answer when `up`.
fn tick_sample(up: bool) -> Probed {
    let ip = |n| Some(Ipv4Addr::new(192, 0, 2, n));
    let link =
        LinkState { present: true, up: true, carrier: true, ipv4: ip(5), prefix_len: Some(24), gateway: ip(1), ..LinkState::default() };
    let net = |ok| if ok { ProbeResult::ok(12.0) } else { ProbeResult::fail("timeout") };
    let a = Answers { gw: Some(ProbeResult::ok(2.0)), isp: None, net: vec![net(up), net(up), net(up)], tcp: None, dns: None };
    probed(Sample { link: Some(link), ..empty_sample() }, a)
}

/// Hard cases: the first state of the path (from `unknown`), a fall to `wan_down` (WARN) and the
/// return (INFO); one line for each change, never one per tick; no address in a line.
#[tokio::test]
async fn a_path_that_falls_and_returns_gives_one_line_each_way() {
    let d = tempfile::tempdir().unwrap();
    let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default();
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(d.path(), &["wlo1"], config::Config::default()).await;
    let mut paths = Paths::new(&ctx, t0.into());
    let (mut hop, mut sum) = (IspHop::new(None), Summary::default());
    let (lines, _g) = capture();
    let plan = [(true, 10), (false, 20), (true, 20)];
    let mut i = 0;
    for (up, ticks) in plan {
        for _ in 0..ticks {
            let at = t0 + chrono::Duration::seconds(i);
            let f = TickFacts {
                now: at.into(),
                period: Duration::from_secs(1),
                overrun: false,
                host_late: false,
                speedtest_iface: None,
                scanning: HashSet::new(),
                scans: Default::default(),
            };
            paths.record(&ctx, &mut hop, &mut sum, vec![tick_sample(up)], &f);
            i += 1;
        }
    }
    let shown = lines.visible();
    let of = |word: &str| shown.iter().filter(|l| l.contains(word) && l.contains("wlo1")).count();
    assert_eq!(of("path down"), 1, "{shown:?}");
    assert!(shown.iter().any(|l| l.contains("path state changed") && l.contains("from=\"wan_down\"")), "{shown:?}");
    assert!(of("path state changed") <= 2, "one line per change: {shown:?}");
    for l in &shown {
        assert!(!l.contains("192.0.2"), "an address in a journal line: {l}");
    }
}
