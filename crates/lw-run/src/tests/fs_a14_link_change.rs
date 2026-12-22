//! What one tick reads of the link, for docs/FAILURE-SCENARIOS.md A14 (a DHCP lease or IP change
//! during a run) and the byte counts of C5. The interface is the loopback of the test host, whose
//! state and counters are read from the kernel. The config has no targets, so no probe is sent.

use super::super::{DnsPlan, TickPlan, probe_all};
use super::*;
use crate::config::Config;
use crate::fs_network_facts::{ctx_on, events_so_far};
use std::net::Ipv4Addr;

/// The state of the loopback in the tick before, as a change of the state now.
type Before = fn(&mut LinkState);

/// The address facts of a link, read here and not with `link_key`, the rule under test.
fn addresses(l: &LinkState) -> (Option<Ipv4Addr>, Option<u8>, Option<Ipv4Addr>) {
    (l.ipv4, l.prefix_len, l.gateway)
}

/// One tick of the probe loop, with no probe to send.
async fn tick(ctx: &Ctx, track: &mut LinkTrack) -> Vec<super::super::Probed> {
    let plan = TickPlan { isp: None, do_tcp: false, timeout: Duration::from_millis(100), dns6_round: None };
    probe_all(ctx, &lw_sense::probe::v6::Kernel, &ctx.ifaces.get(), track, plan, DnsPlan { round: None, routers: &Default::default() })
        .await
}

fn no_targets() -> Config {
    let mut cfg = Config::default();
    cfg.targets.internet = Vec::new();
    cfg.targets.tcp = Vec::new();
    cfg
}

#[tokio::test]
async fn fs_a14_a_new_address_gives_a_link_change_and_the_tick_probes_with_it() {
    let now = link::read("lo").expect("a read link");
    assert_eq!(now.ipv4, Some(Ipv4Addr::LOCALHOST), "the test host needs its loopback up");
    // (case, the state before, a `link_change` event)
    let rows: [(&str, Before, bool); 4] = [
        ("new address", |l| l.ipv4 = Some(Ipv4Addr::new(192, 0, 2, 5)), true),
        ("new prefix", |l| l.prefix_len = Some(24), true),
        ("new gateway", |l| l.gateway = Some(Ipv4Addr::new(192, 0, 2, 1)), true),
        ("only the byte counters", |l| l.rx_bytes += 1, false),
    ];
    for (case, before, changed) in rows {
        let d = tempfile::tempdir().unwrap();
        let (ctx, _stop) = ctx_on(d.path(), &["lo"], no_targets()).await;
        let mut feed = ctx.live.feed.subscribe();
        let mut old = now.clone();
        before(&mut old);
        let mut track = LinkTrack::default();
        track.links.insert("lo".into(), old.clone());

        let samples = tick(&ctx, &mut track).await;
        assert_eq!(
            samples[0].s.link.as_ref().map(addresses),
            Some(addresses(&now)),
            "{case}: the sample and the probes of this tick use the state now"
        );
        let events = events_so_far(&ctx, &mut feed).await;
        let got: Vec<_> = events
            .iter()
            .map(|ev| match ev {
                EventKind::LinkChange { iface, from, to } => (iface.as_str(), addresses(from), addresses(to)),
                other => panic!("{case}: {other:?}"),
            })
            .collect();
        let want = if changed { vec![("lo", addresses(&old), addresses(&now))] } else { Vec::new() };
        assert_eq!(got, want, "{case}");

        tick(&ctx, &mut track).await;
        assert_eq!(events_so_far(&ctx, &mut feed).await.len(), 0, "{case}: one event for one change");
    }
}

/// C5, the byte counts only. The probe rate of each profile has no test (task 0152).
#[tokio::test]
async fn fs_c05_a_sample_counts_the_bytes_that_passed_since_the_tick_before() {
    const DATAGRAMS: u64 = 100;
    const SIZE: usize = 1000;
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), &["lo"], no_targets()).await;
    let mut track = LinkTrack::default();
    let first = tick(&ctx, &mut track).await;
    assert_eq!((first[0].s.rx_delta, first[0].s.tx_delta), (Some(0), Some(0)), "the first tick has nothing to compare with");

    let to = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let from = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    for _ in 0..DATAGRAMS {
        from.send_to(&[0; SIZE], to.local_addr().unwrap()).unwrap();
    }

    let second = tick(&ctx, &mut track).await;
    let (rx, tx, payload) = (second[0].s.rx_delta, second[0].s.tx_delta, DATAGRAMS * SIZE as u64);
    // Other loopback traffic of the host adds to the counts, so they are lower bounds.
    assert!(rx >= Some(payload) && tx >= Some(payload), "{payload} bytes of payload passed, counted rx={rx:?} tx={tx:?}");
}
