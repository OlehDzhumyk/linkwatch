//! Task 0546: the ISP hop walk logs no address at INFO or above (the repository is public and a
//! bug report holds the journal). Addresses are documentation ranges.

use super::*;
use tracing::Level;

#[path = "../../../lw-run/src/log/capture.rs"]
pub(crate) mod capture;
use capture::capture;

/// An IPv6 gateway has no hop walk: the warning is at WARN and no line at INFO or above holds the address.
#[tokio::test]
async fn the_ipv6_gateway_is_logged_at_debug_only() {
    let (lines, _g) = capture();
    let gw: IpAddr = "2001:db8::1".parse().unwrap();
    assert_eq!(discover_isp_hop("lo", gw, Duration::from_millis(10)).await, None);
    let all = lines.lines();
    assert!(all.iter().any(|(l, t)| *l == Level::WARN && t.contains("IPv6")), "{all:?}");
    for t in lines.visible() {
        assert!(!t.contains("2001:db8"), "address in a line at INFO or above: {t:?}");
    }
}

/// Task 0556: `wlx<12 hex digits>` holds the MAC of the adapter. Every line of the hop walk at INFO or
/// above names the path by its alias; any other name stays.
#[tokio::test]
async fn the_hop_walk_lines_have_the_alias_of_a_mac_form_name() {
    for (iface, shown) in [("wlx00005e005301", "wifi-usb"), ("enx00005e005302", "eth-usb"), ("wlo1", "wlo1")] {
        let (lines, _g) = capture();
        discover_isp_hop(iface, "2001:db8::1".parse().unwrap(), Duration::from_millis(10)).await;
        for why in [UnusedHop::PrivateSilent, UnusedHop::SecondNat { hop_rtt: 3.4, gw_rtt: 3.0 }, UnusedHop::PublicSilent] {
            log_unused_hop(iface, 2, why);
        }
        let visible = lines.visible();
        assert_eq!(visible.len(), 4, "{visible:?}");
        for l in visible {
            assert!(l.contains(&format!("iface={shown} ")) && !l.contains("5e0053"), "{iface}: {l}");
        }
    }
}
