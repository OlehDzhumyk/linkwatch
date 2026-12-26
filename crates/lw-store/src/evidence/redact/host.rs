//! The bundle rules of the state of the measuring host, of the router and of the LAN.

use super::{Obj, holds_private};
use crate::model::{HostSample, LanSample, RouterSample};
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) fn host(ts: DateTime<Utc>, h: &HostSample) -> Value {
    let HostSample {
        cpu_pct,
        load1,
        mem_used_pct,
        mem_avail_mb,
        disk_free_bytes,
        temp_c,
        rpi_throttled,
        throttled,
        clock_synced,
        clock_offset_ms,
        clock_max_error_ms,
        wifi_power_save,
        on_battery,
        power_profile: _, // a text of the firmware, not a code of ours
        tunnel_up,
        vpn_default_route,
    } = h;
    // The keys are free text: only names of interfaces stay.
    let power_save: BTreeMap<_, _> = wifi_power_save.iter().filter(|(name, _)| !holds_private(name)).collect();
    Obj::new(ts, "host")
        .put("cpu_pct", cpu_pct)
        .put("load1", load1)
        .put("mem_used_pct", mem_used_pct)
        .put("mem_avail_mb", mem_avail_mb)
        .put("disk_free_bytes", disk_free_bytes)
        .put("temp_c", temp_c)
        .put("rpi_throttled", rpi_throttled)
        .put_true("throttled", *throttled)
        .put("clock_synced", clock_synced)
        .put("clock_offset_ms", clock_offset_ms)
        .put("clock_max_error_ms", clock_max_error_ms)
        .put("wifi_power_save", power_save)
        .put("on_battery", on_battery)
        .put("tunnel_up", tunnel_up)
        .put("vpn_default_route", vpn_default_route)
        .done()
}

pub(super) fn router(ts: DateTime<Utc>, r: &RouterSample) -> Value {
    let RouterSample {
        // Texts of the router: the model names it, and the others are not codes of ours.
        source: _,
        model: _,
        wan_access: _,
        phy_status: _,
        wan_status: _,
        last_error: _,
        uptime_s,
        link_down_mbps,
        link_up_mbps,
        wan_rx_mbps,
        wan_tx_mbps,
        wan_rx_pps,
        wan_tx_pps,
        no_rate,
        bytes_saturated,
        // The volume of the home, which no reader of a bundle needs (tasks 0667, 0824).
        wan_rx_bytes: _,
        wan_tx_bytes: _,
        wan_rx_pkts: _,
        wan_tx_pkts: _,
        counter_reset,
    } = r;
    Obj::new(ts, "router")
        .put("uptime_s", uptime_s)
        .put("link_down_mbps", link_down_mbps)
        .put("link_up_mbps", link_up_mbps)
        .put("wan_rx_mbps", wan_rx_mbps)
        .put("wan_tx_mbps", wan_tx_mbps)
        .put("wan_rx_pps", wan_rx_pps)
        .put("wan_tx_pps", wan_tx_pps)
        // Codes of ours. Absent: all four rates are here. In a bundle from an older version: not known.
        .put("no_rate", (!no_rate.is_empty()).then_some(no_rate))
        .put_true("bytes_saturated", *bytes_saturated)
        .put("counter_reset", counter_reset)
        .done()
}

pub(super) fn lan(ts: DateTime<Utc>, l: &LanSample) -> Value {
    let LanSample { iface, prefix_len, probed, ping_alive, arp_alive, unique_seen } = l;
    Obj::new(ts, "lan")
        .put("iface", iface)
        .put("prefix_len", prefix_len)
        .put("probed", probed)
        .put("ping_alive", ping_alive)
        .put("arp_alive", arp_alive)
        .put("unique_seen", unique_seen)
        .done()
}
