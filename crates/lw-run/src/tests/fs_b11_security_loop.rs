//! B11 of docs/FAILURE-SCENARIOS.md, the run side: both interfaces reach one gateway address, and
//! it answers with two MACs (ARP flux, or two routers). The test runs one pass of `security_loop`.
//! It gives the loop the link state and the gateway MAC of two interfaces that the host does not
//! have.

use super::*;
use crate::config::Config;
use crate::fs_network_facts::{ctx_on, events_so_far};
use std::cell::RefCell;

thread_local! {
    /// The faked paths of this test thread: interface and the MAC of its gateway.
    static PATHS: RefCell<Vec<(&'static str, &'static str)>> = const { RefCell::new(Vec::new()) };
}

fn mac_of(name: &str) -> Option<&'static str> {
    PATHS.with_borrow(|paths| paths.iter().find(|(n, _)| *n == name).map(|(_, mac)| *mac))
}

/// The link state that the loop sees: a faked path is up, with a gateway in its subnet.
pub(super) fn link_of(name: &str, real: LinkState) -> LinkState {
    if mac_of(name).is_none() {
        return real;
    }
    LinkState {
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(Ipv4Addr::new(192, 0, 2, 10)),
        prefix_len: Some(24),
        gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
        ..LinkState::default()
    }
}

/// The gateway read that the loop sees: a faked path has its MAC in the ARP table.
pub(super) fn gateway_of(name: &str, mut read: GatewayRead) -> GatewayRead {
    if let Some(mac) = mac_of(name) {
        read.mac = Some(mac.into());
    }
    read
}

#[tokio::test]
async fn fs_b11_the_run_reports_one_gateway_with_two_macs_as_a_security_event() {
    let (a, b) = ("02:00:00:00:00:01", "02:00:00:00:00:02");
    let warning = ("gateway_mac_change".to_string(), Some("lwb11b".to_string()), true);
    for (case, mac_of_second, want) in [("two MACs", b, vec![warning]), ("one MAC", a, Vec::new())] {
        PATHS.set(vec![("lwb11a", a), ("lwb11b", mac_of_second)]);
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
                EventKind::Security { detector, iface, detail, .. } => {
                    Some((detector, iface, detail.contains("different MACs across interfaces")))
                }
                _ => None,
            })
            .collect();
        assert_eq!(got, want, "{case}");
    }
}
