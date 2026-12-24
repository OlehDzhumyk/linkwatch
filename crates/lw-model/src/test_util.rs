//! Test helpers for the tests of every crate (task 0184), behind the feature `test-util`. The other
//! crates turn it on in their dev-dependencies; a release build has none.

use crate::{IfaceRole, LinkState, MultiResult, PathState, Sample};

/// The one place where the tests write each field of a [`Sample`]: a new field gets its value here.
///
/// One tick of the Wi-Fi path `wlo1` in which nothing was measured: the link was read and is absent,
/// no byte passed, no probe was sent (0 of 0) and the state is not known. A field that a session can
/// lack is absent. A test names the fields that it is about:
/// `Sample { state: PathState::Ok, ..base_sample() }`.
///
/// Product code never uses it: there a new field must stop the build.
pub fn base_sample() -> Sample {
    Sample {
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        link: Some(LinkState::default()),
        gw: None,
        isp: None,
        net: MultiResult { ok: 0, of: 0, rtt_ms: None, host_ms: None },
        tcp: None,
        dns: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: PathState::Unknown,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: None,
        freq_mhz: None,
        pkt_delta: None,
        v6: Default::default(),
    }
}
