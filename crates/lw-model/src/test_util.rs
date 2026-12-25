//! Test helpers for the tests of every crate (task 0184), behind the feature `test-util`. The other
//! crates turn it on in their dev-dependencies; a release build has none.

use crate::{HostSample, IfaceRole, LinkState, MultiResult, PathState, RouterSample, Sample};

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

/// As [`base_sample`], for a [`HostSample`]: one round of the host monitor in which nothing was read.
pub fn base_host_sample() -> HostSample {
    HostSample {
        cpu_pct: None,
        load1: None,
        mem_used_pct: None,
        mem_avail_mb: None,
        disk_free_bytes: None,
        temp_c: None,
        rpi_throttled: None,
        throttled: false,
        clock_synced: None,
        clock_offset_ms: None,
        clock_max_error_ms: None,
        wifi_power_save: Default::default(),
        on_battery: None,
        power_profile: None,
        tunnel_up: None,
        vpn_default_route: None,
    }
}

/// As [`base_sample`], for a [`RouterSample`]: one poll in which the router gave no value.
pub fn base_router_sample() -> RouterSample {
    RouterSample {
        source: None,
        model: None,
        wan_access: None,
        phy_status: None,
        wan_status: None,
        last_error: None,
        uptime_s: None,
        link_down_mbps: None,
        link_up_mbps: None,
        wan_rx_mbps: None,
        wan_tx_mbps: None,
        wan_rx_pps: None,
        wan_tx_pps: None,
        no_rate: crate::NoRates::default(),
        bytes_saturated: false,
        wan_rx_bytes: None,
        wan_tx_bytes: None,
        wan_rx_pkts: None,
        wan_tx_pkts: None,
        counter_reset: None,
    }
}
