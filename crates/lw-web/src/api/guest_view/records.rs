//! The guest rules of the records: what a reader that is not the owner loses of each record type.
//! Every type and every field is named, with no `_` arm and no `..` (see the parent module).

use super::cpu::{keep_cpu_counters, keep_link_interrupts, keep_own_counters, strip_system_levels};
use super::events::strip_event;
use super::transport::{keep_link_packets, keep_packet_counters, keep_socket_levels, keep_tcp_settings};
use super::{hide_addresses, holds_private, scrub_in_place};
use crate::api::guest_names::GuestNames;
use crate::model::{
    ChannelLoad, HostCounters, HostSample, LanSample, LinkCounters, MultiResult, PcieErrors, PowerSupply, ProbeRefusal, ProbeResult,
    Record, RfkillRadio, RouterSample, RunCounters, Sample, Sample6, ScanBss, ScanReport, SpeedResult, SurveyEntry, TxWatchdog,
    WifiStation,
};

/// Takes from `rec` every value that only the owner may see; `names`: the names of places.
pub(super) fn strip(rec: &mut Record, names: &GuestNames) {
    match rec {
        Record::Sample(s) => strip_sample(s),
        Record::Event(ev) => strip_event(ev, names),
        Record::Wifi(w) => drop_network_ids(w),
        Record::Scan(r) => strip_scan(r),
        Record::Router(r) => strip_router(r),
        Record::Speed(r) => strip_speed(r),
        Record::Host(h) => strip_host(h),
        Record::Counters(c) => strip_counters(c),
        Record::Survey { iface: _, entries } => entries.iter_mut().for_each(strip_survey),
        // As stored: numbers of the radio and of the LAN, with no address and no network name.
        Record::ChannelLoad(ChannelLoad {
            iface: _,
            freq_mhz: _,
            noise_dbm: _,
            busy_pct: _,
            rx_pct: _,
            tx_pct: _,
            interval_ms: _,
            ext_busy_pct: _,
            bss_rx_pct: _,
        })
        | Record::Heartbeat { uptime_s: _ }
        | Record::Lan(LanSample { iface: _, prefix_len: _, probed: _, ping_alive: _, arp_alive: _, unique_seen: _ })
        // `Unknown` holds no field.
        | Record::Unknown => {}
    }
}

/// The addresses of the link and the address of the DNS server asked.
pub(super) fn strip_sample(s: &mut Sample) {
    let Sample {
        link,
        gw,
        isp,
        net,
        tcp,
        dns,
        v6,
        // As stored: the path, its state, codes, flags, times and counts of this host.
        iface: _,
        role: _,
        dns_class: _,
        dns_answer: _,
        dns_used: _,
        rx_delta: _,
        tx_delta: _,
        state: _,
        speedtest_active: _,
        overrun: _,
        scan_active: _,
        scan_external: _,
        t: _,
        freq_mhz: _,
        pkt_delta: _,
    } = s;
    let Sample6 { gw6, net6, tcp6, dns6, dns6_class: _, state6: _ } = v6;
    // An unread link stays `null`: it has no address, and "no link" would be a wrong fact.
    link.iter_mut().for_each(hide_addresses);
    [gw, isp, dns, gw6, dns6].into_iter().flatten().for_each(strip_probe);
    // As stored: counts and times of several targets, with no address of one.
    for MultiResult { ok: _, of: _, rtt_ms: _, host_ms: _ } in [Some(net), tcp.as_mut(), net6.as_mut(), tcp6.as_mut()].into_iter().flatten()
    {
    }
}

/// The server names the resolver of the home. The rest is a result, a time, an error code, and the role of the sender of
/// a refusal with two numbers of its message (task 0668).
fn strip_probe(p: &mut ProbeResult) {
    let ProbeResult { ok: _, rtt_ms: _, err: _, server, host_ms: _, refused } = p;
    if let Some(ProbeRefusal { by: _, icmp_type: _, code: _ }) = refused {}
    *server = None;
}

/// The URL and the error can hold the address of the test server (a LAN host, task 0540 f10). The
/// counters of the connection are raw values of the kernel (task 0642): a guest gets none of them.
pub(super) fn strip_speed(r: &mut SpeedResult) {
    let SpeedResult { iface: _, url, bytes: _, secs: _, mbps: _, mbps_all: _, warmup_excluded_s: _, err, tcp } = r;
    *tcp = None;
    scrub_in_place(url);
    err.iter_mut().for_each(scrub_in_place);
}

pub(super) fn drop_network_ids(w: &mut WifiStation) {
    let WifiStation {
        // They name the network and its access point.
        ssid,
        bssid,
        // Raw totals of the traffic of the home (task 0685).
        tx_packets,
        rx_packets,
        tx_bytes,
        rx_bytes,
        tx_class_frames,
        tx_class_retries,
        tx_class_failed,
        tx_airtime_us,
        rx_airtime_us,
        // As stored: the radio values and counters of our own station.
        iface: _,
        connected: _,
        freq_mhz: _,
        channel: _,
        width_mhz: _,
        signal_dbm: _,
        signal_avg_dbm: _,
        tx_bitrate_mbps: _,
        rx_bitrate_mbps: _,
        tx_retries: _,
        tx_failed: _,
        beacon_loss: _,
        connected_s: _,
        power_save: _,
        tx_mcs: _,
        tx_nss: _,
        tx_rate_width_mhz: _,
        expected_tput_mbps: _,
        beacon_rx: _,
        rx_drop_misc: _,
        chain_signal_dbm: _,
        inactive_ms: _,
        fcs_errors: _,
        // As stored: the state of the radio link, with no total (task 0685).
        rx_mcs: _,
        rx_nss: _,
        rx_rate_width_mhz: _,
        rx_guard_ns: _,
        chain_signal_avg_dbm: _,
        wmm: _,
        mfp: _,
        short_slot: _,
        dtim_period: _,
        ack_signal_avg_dbm: _,
        beacon_signal_avg_dbm: _,
    } = w;
    (*ssid, *bssid) = (None, None);
    (*tx_packets, *rx_packets, *tx_bytes, *rx_bytes) = (None, None, None, None);
    (*tx_class_frames, *tx_class_retries, *tx_class_failed) = (None, None, None);
    (*tx_airtime_us, *rx_airtime_us) = (None, None);
}

/// The totals of task 0685 go: the time of the own network follows the traffic of the home. The shares of
/// `channel_load` stay.
fn strip_survey(e: &mut SurveyEntry) {
    let SurveyEntry {
        ext_busy_ms,
        bss_rx_ms,
        scan_ms,
        // As stored: numbers of the radio, with no address and no network name.
        freq_mhz: _,
        in_use: _,
        noise_dbm: _,
        active_ms: _,
        busy_ms: _,
        rx_ms: _,
        tx_ms: _,
    } = e;
    (*ext_busy_ms, *bss_rx_ms, *scan_ms) = (None, None, None);
}

/// Every network of a scan loses its name and BSSID (the BSSID becomes empty: it is not optional).
pub(super) fn strip_scan(r: &mut ScanReport) {
    let ScanReport { iface: _, bss, fresh: _, reason: _ } = r;
    for b in bss {
        let ScanBss {
            bssid,
            ssid,
            // As stored: what each access point sends of its radio and its security, as codes and numbers.
            freq_mhz: _,
            channel: _,
            width_mhz: _,
            signal_dbm: _,
            seen_ms_ago: _,
            associated: _,
            security: _,
            wps: _,
            pmf: _,
            bss_load_stations: _,
            bss_load_util_255: _,
            // Never serialized (task 0570).
            password: _,
        } = b;
        (*ssid, *bssid) = (None, String::new());
    }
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

/// The load and the power state of the host stay. The power save map has free keys: only names of
/// interfaces stay.
fn strip_host(h: &mut HostSample) {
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

/// The changes stay, a raw total goes. `not_seen` is a list of free texts: an entry that holds an address goes.
fn strip_counters(c: &mut RunCounters) {
    let RunCounters {
        secs: _,
        links,
        host,
        packets,
        cpu,
        own,
        sockets,
        tcp_settings,
        system,
        virtual_machine: _,
        echo_wrong_token: _,
        echo_late_unwatched: _,
        not_seen,
    } = c;
    for LinkCounters {
        iface: _,
        carrier_changes: _,
        rx_errors: _,
        tx_errors: _,
        rx_dropped: _,
        tx_dropped: _,
        rx_crc_errors: _,
        speed_mbps: _,
        duplex: _,
        tx_watchdog,
        packets,
        igmp,
        interrupts,
    } in links
    {
        if let Some(TxWatchdog { queues: _, total, grew: _, why: _, meaning: _ }) = tx_watchdog {
            *total = None; // a raw total, as for the router
        }
        keep_link_packets(packets.as_ref(), igmp.as_ref());
        keep_link_interrupts(interrupts.as_ref());
    }
    keep_host_counters(host);
    if let Some(p) = packets {
        keep_packet_counters(p);
    }
    if let Some(c) = cpu {
        keep_cpu_counters(c);
    }
    if let Some(o) = own {
        keep_own_counters(o);
    }
    if let Some(s) = sockets {
        keep_socket_levels(s);
    }
    if let Some(s) = tcp_settings {
        keep_tcp_settings(s);
    }
    if let Some(s) = system {
        strip_system_levels(s);
    }
    not_seen.retain(|source| !holds_private(source));
}

/// As stored: counts and states of this host, and the names that the kernel gives to kinds of
/// radios and power supplies. No serial number and no address is in them.
fn keep_host_counters(h: &HostCounters) {
    let HostCounters {
        rfkill,
        power_supplies,
        pcie_errors,
        icmp_in_errors: _,
        tcp_retrans: _,
        udp_rcvbuf_errors: _,
        icmp6_in_errors: _,
        udp6_in_errors: _,
        udp6_rcvbuf_errors: _,
        ip6_in_discards: _,
        ip6_out_discards: _,
        ip6_out_no_routes: _,
        softnet_dropped: _,
        oom_kills: _,
        swap_in: _,
        swap_out: _,
        cpu_stall_us: _,
        io_stall_us: _,
        memory_stall_us: _,
        softnet_time_squeeze: _,
        cpu_full_stall_us: _,
        io_full_stall_us: _,
        memory_full_stall_us: _,
        cpu_khz: _,
        cpu_max_khz: _,
        core_throttles: _,
        package_throttles: _,
        tunnel_up: _,
        vpn_active: _,
        trace_dropped: _,
    } = h;
    for RfkillRadio { kind: _, soft: _, hard: _ } in rfkill.iter().flatten() {}
    for PowerSupply { kind: _, online: _, status: _ } in power_supplies.iter().flatten() {}
    for PcieErrors { iface: _, correctable: _, nonfatal: _, fatal: _ } in pcie_errors.iter().flatten() {}
}
