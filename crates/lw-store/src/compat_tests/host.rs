//! The records of the host, the router, the LAN and a speed test with every field set. No literal here has `..`.

use super::text;
use crate::model::*;

pub(super) fn speed() -> SpeedResult {
    SpeedResult {
        iface: text(),
        url: text(),
        bytes: 1,
        secs: 1.0,
        mbps: Some(1.0),
        mbps_all: Some(1.0),
        warmup_excluded_s: Some(1.0),
        err: Some(text()),
        tcp: Some(SpeedTcp { min_rtt_ms: 1.0, rcv_rtt_ms: Some(1.0), out_of_order: 1, segments_in: 1, rcv_mss: 1, pmtu: 1 }),
    }
}

pub(super) fn host() -> HostSample {
    HostSample {
        cpu_pct: Some(1.0),
        load1: Some(1.0),
        mem_used_pct: Some(1.0),
        mem_avail_mb: Some(1),
        disk_free_bytes: Some(1),
        temp_c: Some(1.0),
        rpi_throttled: Some(1),
        throttled: true,
        clock_synced: Some(true),
        clock_offset_ms: Some(1.0),
        clock_max_error_ms: Some(1.0),
        wifi_power_save: [(text(), true)].into(),
        on_battery: Some(true),
        power_profile: Some(text()),
        tunnel_up: Some(true),
        vpn_default_route: Some(true),
    }
}

pub(super) fn router() -> RouterSample {
    RouterSample {
        source: Some(text()),
        model: Some(text()),
        wan_access: Some(text()),
        phy_status: Some(text()),
        wan_status: Some(text()),
        last_error: Some(text()),
        uptime_s: Some(1),
        link_down_mbps: Some(1.0),
        link_up_mbps: Some(1.0),
        wan_rx_mbps: Some(1.0),
        wan_tx_mbps: Some(1.0),
        wan_rx_pps: Some(1.0),
        wan_tx_pps: Some(1.0),
        no_rate: NoRates {
            rx_mbps: Some(NoRateCause::NoTotal),
            tx_mbps: Some(NoRateCause::NoTotal),
            rx_pps: Some(NoRateCause::NoTotal),
            tx_pps: Some(NoRateCause::NoTotal),
        },
        bytes_saturated: true,
        wan_rx_bytes: Some(1),
        wan_tx_bytes: Some(1),
        wan_rx_pkts: Some(1),
        wan_tx_pkts: Some(1),
        counter_reset: Some(true),
    }
}

pub(super) fn lan() -> LanSample {
    LanSample { iface: text(), prefix_len: Some(24), probed: 1, ping_alive: 1, arp_alive: 1, unique_seen: 1 }
}
