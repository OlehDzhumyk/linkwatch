//! The guest rules of the state of the measuring host, of the router and of a speed test.

use super::{holds_private, scrub_in_place};
use crate::model::{HostSample, RouterSample, SpeedResult};

/// The load and the power state of the host stay. The power save map has free keys: only names of
/// interfaces stay.
pub(super) fn strip_host(h: &mut HostSample) {
    let HostSample {
        wifi_power_save,
        cpu_pct: _,
        load1: _,
        mem_used_pct: _,
        mem_avail_mb: _,
        disk_free_bytes: _,
        temp_c: _,
        rpi_throttled: _,
        throttled: _,
        clock_synced: _,
        clock_offset_ms: _,
        clock_max_error_ms: _,
        on_battery: _,
        power_profile: _,
        tunnel_up: _,
        vpn_default_route: _,
    } = h;
    wifi_power_save.retain(|name, _| !holds_private(name));
}

/// The model names the router of the home. The state words are texts of the router: the form rule
/// keeps the UPnP words as they are.
pub(super) fn strip_router(r: &mut RouterSample) {
    let RouterSample {
        model,
        wan_access,
        phy_status,
        wan_status,
        last_error,
        // The volume of the home (tasks 0667, 0824).
        wan_rx_bytes,
        wan_tx_bytes,
        wan_rx_pkts,
        wan_tx_pkts,
        // As stored: the source and the causes of an absent rate are codes of ours; the rates and the uptime are numbers.
        source: _,
        uptime_s: _,
        link_down_mbps: _,
        link_up_mbps: _,
        wan_rx_mbps: _,
        wan_tx_mbps: _,
        wan_rx_pps: _,
        wan_tx_pps: _,
        no_rate: _,
        bytes_saturated: _,
        counter_reset: _,
    } = r;
    *model = None;
    (*wan_rx_bytes, *wan_tx_bytes) = (None, None);
    (*wan_rx_pkts, *wan_tx_pkts) = (None, None);
    [wan_access, phy_status, wan_status, last_error].into_iter().flatten().for_each(scrub_in_place);
}

/// The URL and the error can hold the address of the test server (a LAN host, task 0540 f10). The
/// counters of the connection are raw values of the kernel (task 0642): a guest gets none of them.
pub(super) fn strip_speed(r: &mut SpeedResult) {
    let SpeedResult { iface: _, url, bytes: _, secs: _, mbps: _, mbps_all: _, warmup_excluded_s: _, err, tcp } = r;
    *tcp = None;
    scrub_in_place(url);
    err.iter_mut().for_each(scrub_in_place);
}
