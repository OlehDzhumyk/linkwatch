//! A14 of docs/FAILURE-SCENARIOS.md: a DHCP lease or IP change during a run. The interface is the
//! loopback of the test host, whose state is read from the kernel. The state of the tick before is
//! set by the test. The config has no targets, so no probe is sent.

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
    let plan = TickPlan { isp: None, do_tcp: false, timeout: Duration::from_millis(100) };
    probe_all(ctx, track, plan, DnsPlan { round: None, routers: &Default::default() }).await
}

#[tokio::test]
async fn fs_a14_a_new_address_gives_a_link_change_and_the_tick_probes_with_it() {
    let now = link::read("lo");
    assert_eq!(now.ipv4, Some(Ipv4Addr::LOCALHOST), "the test host needs its loopback up");
    // (case, the state before, a `link_change` event)
    let rows: [(&str, Before, bool); 4] = [
        ("new address", |l| l.ipv4 = Some(Ipv4Addr::new(192, 0, 2, 5)), true),
        ("new prefix", |l| l.prefix_len = Some(24), true),
        ("new gateway", |l| l.gateway = Some(Ipv4Addr::new(192, 0, 2, 1)), true),
        ("only the byte counters", |l| l.rx_bytes += 1, false),
    ];
    let mut cfg = Config::default();
    cfg.targets.internet = Vec::new();
    cfg.targets.tcp = Vec::new();
    for (case, before, changed) in rows {
        let d = tempfile::tempdir().unwrap();
        let (ctx, _stop) = ctx_on(d.path(), "lo", cfg.clone()).await;
        let mut feed = ctx.live.feed.subscribe();
        let mut old = now.clone();
        before(&mut old);
        let mut track = LinkTrack::default();
        track.links.insert("lo".into(), old.clone());

        let samples = tick(&ctx, &mut track).await;
        assert_eq!(addresses(&samples[0].s.link), addresses(&now), "{case}: the sample and the probes of this tick use the state now");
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
