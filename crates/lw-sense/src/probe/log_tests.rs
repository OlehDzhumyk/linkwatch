//! Task 0546: the ISP hop walk logs no address at INFO or above (the repository is public and a
//! bug report holds the journal). Addresses are documentation ranges.

use super::*;
use tracing::Level;

#[path = "../../../lw-run/src/log/capture.rs"]
mod capture;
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
