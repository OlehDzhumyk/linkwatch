//! Task 0541 item 2 (audit f4, Opus 10): a tick that sent no internet probe is "not measured",
//! not 100 % loss. The sample stores `net.of = 0`, and the live counters and minute buckets
//! (the same counting as the disk minutes) add no `net_fail`.

use super::super::silent_net::SilentNet;
use super::super::*;

fn tick_of(link: Option<LinkState>) -> IfaceTick {
    IfaceTick { iface: "eth0".into(), role: IfaceRole::Ethernet, link, traffic: Traffic::default(), dns: None, dns6: None }
}

fn linked() -> LinkState {
    LinkState {
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(Ipv4Addr::new(192, 0, 2, 5)),
        gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
        ..LinkState::default()
    }
}

#[tokio::test]
async fn a_no_link_tick_adds_nothing_to_net_fail() {
    let cfg = Arc::new(config::Config::default());
    let targets = cfg.targets.internet.len() as u8;
    assert!(targets > 0, "the default config has internet targets");
    let plan = TickPlan { isp: None, do_tcp: false, timeout: Duration::from_millis(900), dns6_round: None };
    // (case, link, expected net.of, expected net_fail)
    let rows: [(&str, Option<LinkState>, u8, u64); 5] = [
        ("cable unplugged", Some(LinkState { carrier: false, ..linked() }), 0, 0),
        ("Wi-Fi not associated, no address", Some(LinkState { ipv4: None, gateway: None, ..linked() }), 0, 0),
        ("interface down", Some(LinkState { up: false, ..linked() }), 0, 0),
        ("control: linked, every probe lost", Some(linked()), targets, 1),
        // Task 0628: an unread link can be fine, so the probes go out.
        ("unread link, every probe lost", None, targets, 1),
    ];
    for (case, link, of, fails) in rows {
        let mut p = probe_v4(&SilentNet, cfg.clone(), plan, tick_of(link.clone())).await;
        assert_eq!(p.s.link, link, "{case}: the stored link is the one that was read");
        assert_eq!(p.s.net.of, of, "{case}: the stored count of internet probes sent");
        let (mut il, mut acc) = (IfaceLive::default(), lw_live::agg::BucketAcc::default());
        let at = chrono::Utc::now();
        let lp = LivePath { inst: PathState::LinkDown, deb: PathState::LinkDown, since: at, at, period: Duration::from_secs(1) };
        update_live_path(&mut il, &mut acc, &mut p.s, lp);
        assert_eq!(il.net_fail, fails, "{case}: the live counter");
        assert_eq!(il.minutes.back().map(|b| b.net_fail), Some(fails as u32), "{case}: the live minute");
    }
}
