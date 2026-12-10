//! B11 of docs/FAILURE-SCENARIOS.md, the run side: both interfaces reach one gateway address, and
//! it answers with two MACs (ARP flux, a repeater, or two routers). The tests run passes of
//! `security_loop`. They give the loop the link state, the gateway MAC and the DHCP server of
//! interfaces that the host does not have.

use super::*;
use crate::config::Config;
use crate::fs_network_facts::{ctx_on, events_so_far};
use crate::model::{NetworkFingerprint, PathTarget};
use crate::target_watch::WatchTap;
use crate::target_watch::task::watch_parts;
use std::cell::RefCell;

/// One faked path: the router it is on.
#[derive(Clone, Copy)]
struct Fake {
    name: &'static str,
    gw: Ipv4Addr,
    mac: &'static str,
    dhcp: Option<Ipv4Addr>,
}

thread_local! {
    /// The faked paths of this test thread.
    static PATHS: RefCell<Vec<Fake>> = const { RefCell::new(Vec::new()) };
}

fn fake(name: &str) -> Option<Fake> {
    PATHS.with_borrow(|paths| paths.iter().find(|f| f.name == name).copied())
}

/// The link state that the loop sees: a faked path is up, with its gateway in a /24 subnet.
pub(super) fn link_of(name: &str, real: LinkState) -> LinkState {
    let Some(f) = fake(name) else { return real };
    let [a, b, c, _] = f.gw.octets();
    LinkState {
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(Ipv4Addr::new(a, b, c, 10)),
        prefix_len: Some(24),
        gateway: Some(f.gw),
        ..LinkState::default()
    }
}

/// The gateway read that the loop sees: a faked path has its MAC in the ARP table.
pub(super) fn gateway_of(name: &str, mut read: GatewayRead) -> GatewayRead {
    if let Some(f) = fake(name) {
        read.mac = Some(f.mac.into());
    }
    read
}

/// The DHCP server of the lease that the loop sees.
pub(super) fn dhcp_of(name: &str, real: Option<Ipv4Addr>) -> Option<Ipv4Addr> {
    fake(name).map_or(real, |f| f.dhcp)
}

fn on(name: &'static str, mac: &'static str) -> Fake {
    Fake { name, gw: Ipv4Addr::new(192, 0, 2, 1), mac, dhcp: None }
}

#[tokio::test]
async fn fs_b11_the_run_reports_one_gateway_with_two_macs_as_a_security_event() {
    let (a, b) = ("02:00:00:00:00:01", "02:00:00:00:00:02");
    // Two paths, two MACs: medium, with the words that a repeater can cause it (task 0498, f4).
    let warning = ("gateway_mac_change".to_string(), "medium".to_string(), Some("lwb11b".to_string()), true, true);
    for (case, mac_of_second, want) in [("two MACs", b, vec![warning]), ("one MAC", a, Vec::new())] {
        PATHS.set(vec![on("lwb11a", a), on("lwb11b", mac_of_second)]);
        let d = tempfile::tempdir().unwrap();
        let (ctx, stop) = ctx_on(d.path(), &["lwb11a", "lwb11b"], Config::default()).await;
        let mut feed = ctx.live.feed.subscribe();
        // Stop is set before the call: the loop makes one pass and returns, with no wait.
        stop.send(true).unwrap();
        security_loop(ctx.clone()).await.unwrap();
        let got: Vec<_> = events_so_far(&ctx, &mut feed)
            .await
            .into_iter()
            .filter_map(|ev| match ev {
                EventKind::Security { detector, severity, iface, detail } => {
                    Some((detector, severity, iface, detail.contains("different MACs across interfaces"), detail.contains("repeater")))
                }
                _ => None,
            })
            .collect();
        assert_eq!(got, want, "{case}");
    }
}

const IFACE: &str = "lwb11n";
const ROUTER_A: Fake =
    Fake { name: IFACE, gw: Ipv4Addr::new(192, 0, 2, 1), mac: "02:00:00:00:00:0a", dhcp: Some(Ipv4Addr::new(192, 0, 2, 1)) };
/// Router A, and a second DHCP server on its LAN.
const A_NEW_DHCP: Fake = Fake { dhcp: Some(Ipv4Addr::new(192, 0, 2, 99)), ..ROUTER_A };
/// A rogue DHCP server on the LAN of router A that gives its own address as the gateway: another
/// gateway IP and MAC, the same subnet (review 0498 r1 f1).
const ROGUE: Fake =
    Fake { name: IFACE, gw: Ipv4Addr::new(192, 0, 2, 99), mac: "02:00:00:00:00:0c", dhcp: Some(Ipv4Addr::new(192, 0, 2, 99)) };
const ROUTER_B: Fake =
    Fake { name: IFACE, gw: Ipv4Addr::new(198, 51, 100, 1), mac: "02:00:00:00:00:0b", dhcp: Some(Ipv4Addr::new(198, 51, 100, 1)) };

/// The events (security and network change) after one pass of `security_loop` per read, with the
/// session target on router A, and whether the session split.
async fn run_reads(reads: &[Fake]) -> (Vec<String>, bool) {
    let d = tempfile::tempdir().unwrap();
    let (mut ctx, stop) = ctx_on(d.path(), &[IFACE], Config::default()).await;
    let start = PathTarget {
        iface: IFACE.into(),
        role: IfaceRole::Ethernet,
        gateway_ip: Some(ROUTER_A.gw.into()),
        gateway_mac: Some(ROUTER_A.mac.into()),
        subnet: Some("192.0.2.0/24".into()),
        ssid: None,
    };
    let parts = watch_parts(vec![start], NetworkFingerprint::default(), &WatchTap::default());
    ctx.fingerprint = parts.view.clone();
    let mut feed = ctx.live.feed.subscribe();
    stop.send(true).unwrap();
    for read in reads {
        PATHS.set(vec![*read]);
        security_loop(ctx.clone()).await.unwrap();
        parts.task.lock().await.take_queued(&ctx);
    }
    let events = events_so_far(&ctx, &mut feed)
        .await
        .into_iter()
        .filter_map(|ev| match ev {
            EventKind::Security { detector, severity, detail, .. } => Some(format!("{detector} {severity}: {detail}")),
            EventKind::NetworkChange(_) => Some("network_change".into()),
            _ => None,
        })
        .collect();
    let mut split = parts.split;
    (events, split.try_recv().is_ok())
}

/// Task 0498 (f2): the gateway/DHCP detector reports only a change on the network of the session.
/// A path on another network is a network change: it splits the session and makes no security event.
#[tokio::test]
async fn fs_b11_a_network_change_is_no_rogue_gateway_and_a_new_dhcp_server_is() {
    let dhcp = "rogue_gateway high: DHCP server changed from 192.0.2.1 to 192.0.2.99".to_string();
    let gw = "rogue_gateway high: default gateway changed from 192.0.2.1 to 192.0.2.99".to_string();
    let cases: [(&str, Vec<Fake>, Vec<String>, bool); 4] = [
        ("same network, new DHCP server", vec![ROUTER_A, A_NEW_DHCP], vec![dhcp.clone()], false),
        // The same subnet is the same L2 segment: a new DHCP server there is high, and the split
        // still happens (coordinator decision, review 0498 r1 f1).
        ("same subnet, rogue DHCP that is also the gateway", vec![ROUTER_A, ROGUE, ROGUE], vec![gw, dhcp, "network_change".into()], true),
        ("new network: first read and confirm read", vec![ROUTER_A, ROUTER_B, ROUTER_B], vec!["network_change".into()], true),
        ("another network for one read only", vec![ROUTER_A, ROUTER_B, ROUTER_A], Vec::new(), false),
    ];
    for (case, reads, want, split) in cases {
        assert_eq!(run_reads(&reads).await, (want, split), "{case}");
    }
}
