//! The bundle rules of the records: one allow-list per record type (the parent module has the
//! shared rules for names and addresses, and says how to add a field). Every type and every field
//! is named, with no `_` arm and no `..`.

use super::transport::{igmp_level, link_packets, packet_counters, socket_levels, tcp_settings_part};
use super::{Obj, Redactor, Section, codes, holds_private, link};
use crate::model::{
    ChannelLoad, Envelope, HostCounters, HostRole, HostSample, Ipv4Scope, LanSample, LinkCounters, MultiResult, ProbeRefusal, ProbeResult,
    Record, RouterSample, RunCounters, Sample, Sample6, ScanBss, ScanReport, SurveyEntry, TxWatchdog, WifiStation,
};
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

impl Redactor {
    pub(super) fn copy(&mut self, e: &Envelope) -> Option<(Section, Value)> {
        let ts = e.ts;
        Some(match &e.rec {
            Record::Sample(s) => (Section::Samples, sample(ts, s)),
            Record::Event(ev) => self.event(ts, ev),
            Record::Wifi(w) => (Section::Wifi, self.station(ts, w)),
            Record::Survey { iface, entries } => {
                let entries: Vec<Value> = entries.iter().map(survey_entry).collect();
                (Section::Wifi, Obj::new(ts, "survey").put("iface", iface).put("entries", entries).done())
            }
            Record::ChannelLoad(c) => (Section::Wifi, Obj::new(ts, "channel_load").put("value", channel_load(c)).done()),
            Record::Scan(s) => (Section::Scan, self.scan(ts, s)),
            Record::Host(h) => (Section::Host, host(ts, h)),
            Record::Router(r) => (Section::Host, router(ts, r)),
            Record::Lan(l) => (Section::Host, lan(ts, l)),
            Record::Counters(c) => (Section::Counters, counters(ts, c)),
            // No section holds them: a speed test has its URL, a heartbeat has no fact of the network.
            Record::Speed(_) | Record::Heartbeat { uptime_s: _ } => return None,
            // A type of a newer version: nobody knows what is in it.
            Record::Unknown => (Section::Host, Obj::new(ts, "unknown").done()),
        })
    }

    fn station(&self, ts: DateTime<Utc>, w: &WifiStation) -> Value {
        let WifiStation {
            iface,
            connected,
            bssid,
            ssid: _, // the name of a network
            freq_mhz,
            channel,
            width_mhz,
            signal_dbm,
            signal_avg_dbm,
            tx_bitrate_mbps,
            rx_bitrate_mbps,
            tx_retries,
            tx_failed,
            beacon_loss,
            connected_s,
            power_save,
            // Harmless, but no reader of a bundle asked for them yet.
            tx_mcs: _,
            tx_nss: _,
            tx_rate_width_mhz: _,
            expected_tput_mbps: _,
            beacon_rx: _,
            rx_drop_misc: _,
            chain_signal_dbm: _,
            inactive_ms: _,
            fcs_errors: _,
            rx_mcs: _,
            rx_nss: _,
            rx_rate_width_mhz: _,
            rx_guard_ns: _,
            chain_signal_avg_dbm: _,
            wmm: _,
            mfp: _,
            short_slot: _,
            dtim_period: _,
            // Two more views of the signal, beside `signal_avg_dbm` (task 0685).
            ack_signal_avg_dbm,
            beacon_signal_avg_dbm,
            // Raw totals of the traffic of the home, as `TxWatchdog::total`: a guest reads the same bundle.
            tx_packets: _,
            rx_packets: _,
            tx_bytes: _,
            rx_bytes: _,
            tx_class_frames: _,
            tx_class_retries: _,
            tx_class_failed: _,
            tx_airtime_us: _,
            rx_airtime_us: _,
        } = w;
        Obj::new(ts, "wifi")
            .put("iface", iface)
            .put("connected", connected)
            .put("bssid", self.ap_name(bssid.as_ref()))
            .put("freq_mhz", freq_mhz)
            .put("channel", channel)
            .put("width_mhz", width_mhz)
            .put("signal_dbm", signal_dbm)
            .put("signal_avg_dbm", signal_avg_dbm)
            .put("ack_signal_avg_dbm", ack_signal_avg_dbm)
            .put("beacon_signal_avg_dbm", beacon_signal_avg_dbm)
            .put("tx_bitrate_mbps", tx_bitrate_mbps)
            .put("rx_bitrate_mbps", rx_bitrate_mbps)
            .put("tx_retries", tx_retries)
            .put("tx_failed", tx_failed)
            .put("beacon_loss", beacon_loss)
            .put("connected_s", connected_s)
            .put("power_save", power_save)
            .done()
    }

    fn scan(&mut self, ts: DateTime<Utc>, s: &ScanReport) -> Value {
        let ScanReport { iface, bss, fresh, reason } = s;
        let bss: Vec<Value> = bss.iter().map(|b| self.bss(b)).collect();
        Obj::new(ts, "scan").put("iface", iface).put("fresh", fresh).put("reason", reason).put("bss", bss).done()
    }

    fn bss(&mut self, b: &ScanBss) -> Value {
        let ScanBss {
            bssid,
            ssid: _, // the name of a network
            freq_mhz,
            channel,
            width_mhz,
            signal_dbm,
            seen_ms_ago,
            associated,
            security,
            wps,
            pmf,
            bss_load_stations,
            bss_load_util_255,
            password: _, // for home mode in the process only (task 0570)
        } = b;
        Obj::part()
            .put("bssid", self.scan_name(bssid))
            .put("freq_mhz", freq_mhz)
            .put("channel", channel)
            .put("width_mhz", width_mhz)
            .put("signal_dbm", signal_dbm)
            .put("seen_ms_ago", seen_ms_ago)
            .put("associated", associated)
            .put("security", security)
            .put("wps", wps)
            .put("pmf", pmf)
            .put("bss_load_stations", bss_load_stations)
            .put("bss_load_util_255", bss_load_util_255)
            .done()
    }
}

fn survey_entry(e: &SurveyEntry) -> Value {
    let SurveyEntry {
        freq_mhz,
        in_use,
        noise_dbm,
        active_ms,
        busy_ms,
        rx_ms,
        tx_ms,
        // Raw totals (task 0685): the two shares of `channel_load` are in the bundle.
        ext_busy_ms: _,
        bss_rx_ms: _,
        scan_ms: _,
    } = e;
    Obj::part()
        .put("freq_mhz", freq_mhz)
        .put("in_use", in_use)
        .put("noise_dbm", noise_dbm)
        .put("active_ms", active_ms)
        .put("busy_ms", busy_ms)
        .put("rx_ms", rx_ms)
        .put("tx_ms", tx_ms)
        .done()
}

fn channel_load(c: &ChannelLoad) -> Value {
    let ChannelLoad { iface, freq_mhz, noise_dbm, busy_pct, rx_pct, tx_pct, interval_ms, ext_busy_pct, bss_rx_pct } = c;
    Obj::part()
        .put("iface", iface)
        .put("freq_mhz", freq_mhz)
        .put("noise_dbm", noise_dbm)
        .put("busy_pct", busy_pct)
        .put("rx_pct", rx_pct)
        .put("tx_pct", tx_pct)
        .put("interval_ms", interval_ms)
        .put("ext_busy_pct", ext_busy_pct)
        .put("bss_rx_pct", bss_rx_pct)
        .done()
}

fn host(ts: DateTime<Utc>, h: &HostSample) -> Value {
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

fn router(ts: DateTime<Utc>, r: &RouterSample) -> Value {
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

fn lan(ts: DateTime<Utc>, l: &LanSample) -> Value {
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

fn counters(ts: DateTime<Utc>, c: &RunCounters) -> Value {
    let RunCounters { secs, links, host, packets, sockets, tcp_settings, echo_wrong_token, echo_late_unwatched, not_seen } = c;
    let ifaces: Vec<&str> = links.iter().map(|l| l.iface.as_str()).collect();
    let not_seen: Vec<String> = not_seen.iter().map(|text| codes::not_seen(text, &ifaces)).collect();
    let links: Vec<Value> = links.iter().map(link_counters).collect();
    Obj::new(ts, "counters")
        .put("secs", secs)
        .put("links", links)
        .put("host", host_counters(host))
        // Absent: not read. An empty group says that it was read and that no counter changed (task 0683).
        .put("packets", packets.as_deref().map(packet_counters))
        // Absent: not due in this round, or not read.
        .put("sockets", sockets.as_deref().map(socket_levels))
        .put("tcp_settings", tcp_settings.as_deref().map(tcp_settings_part))
        .put("echo_wrong_token", echo_wrong_token)
        .put("echo_late_unwatched", echo_late_unwatched)
        // The sources that this read could not see, as codes. Absent: each source was seen. In a
        // bundle from an older version: not known.
        .put("not_seen", (!not_seen.is_empty()).then_some(not_seen))
        .done()
}

fn link_counters(l: &LinkCounters) -> Value {
    let LinkCounters {
        iface,
        carrier_changes,
        rx_errors,
        tx_errors,
        rx_dropped,
        tx_dropped,
        rx_crc_errors,
        speed_mbps,
        duplex: _, // a text of the kernel, not a code of ours
        tx_watchdog,
        packets,
        igmp,
    } = l;
    Obj::part()
        .put("iface", iface)
        .put("carrier_changes", carrier_changes)
        .put("rx_errors", rx_errors)
        .put("tx_errors", tx_errors)
        .put("rx_dropped", rx_dropped)
        .put("tx_dropped", tx_dropped)
        .put("rx_crc_errors", rx_crc_errors)
        .put("speed_mbps", speed_mbps)
        .put("tx_watchdog", tx_watchdog.as_ref().map(tx_watchdog_part))
        .put("packets", packets.as_ref().map(link_packets))
        .put("igmp", igmp.as_ref().map(igmp_level))
        .done()
}

/// The growth and its limits (task 0650). An unknown meaning or cause is `other`, a code of ours too.
fn tx_watchdog_part(w: &TxWatchdog) -> Value {
    let TxWatchdog {
        queues,
        total: _, // a raw total, as for the router (docs/CONTRACTS.md)
        grew,
        why,
        meaning,
    } = w;
    Obj::part().put("queues", queues).put("grew", grew).put("why", why).put("meaning", meaning).done()
}

fn host_counters(h: &HostCounters) -> Value {
    let HostCounters {
        icmp_in_errors,
        tcp_retrans,
        udp_rcvbuf_errors,
        icmp6_in_errors,
        udp6_in_errors,
        udp6_rcvbuf_errors,
        ip6_in_discards,
        ip6_out_discards,
        ip6_out_no_routes,
        softnet_dropped,
        oom_kills,
        swap_in,
        swap_out,
        cpu_stall_us,
        io_stall_us,
        memory_stall_us,
        softnet_time_squeeze,
        cpu_full_stall_us,
        io_full_stall_us,
        memory_full_stall_us,
        // Lists with texts of the kernel; no reader of a bundle asked for them yet.
        rfkill: _,
        power_supplies: _,
        pcie_errors: _,
        cpu_khz,
        cpu_max_khz,
        core_throttles,
        package_throttles,
        tunnel_up,
        vpn_active,
        trace_dropped,
    } = h;
    Obj::part()
        .put("icmp_in_errors", icmp_in_errors)
        .put("tcp_retrans", tcp_retrans)
        .put("udp_rcvbuf_errors", udp_rcvbuf_errors)
        .put("icmp6_in_errors", icmp6_in_errors)
        .put("udp6_in_errors", udp6_in_errors)
        .put("udp6_rcvbuf_errors", udp6_rcvbuf_errors)
        .put("ip6_in_discards", ip6_in_discards)
        .put("ip6_out_discards", ip6_out_discards)
        .put("ip6_out_no_routes", ip6_out_no_routes)
        .put("softnet_dropped", softnet_dropped)
        .put("oom_kills", oom_kills)
        .put("swap_in", swap_in)
        .put("swap_out", swap_out)
        .put("cpu_stall_us", cpu_stall_us)
        .put("io_stall_us", io_stall_us)
        .put("memory_stall_us", memory_stall_us)
        .put("softnet_time_squeeze", softnet_time_squeeze)
        .put("cpu_full_stall_us", cpu_full_stall_us)
        .put("io_full_stall_us", io_full_stall_us)
        .put("memory_full_stall_us", memory_full_stall_us)
        .put("cpu_khz", cpu_khz)
        .put("cpu_max_khz", cpu_max_khz)
        .put("core_throttles", core_throttles)
        .put("package_throttles", package_throttles)
        .put("tunnel_up", tunnel_up)
        .put("vpn_active", vpn_active)
        .put("trace_dropped", trace_dropped)
        .done()
}

/// The role of a DNS server address: the gateway of the path, else the lease role of its scope
/// (`HostRole::of_scope`, task 0486 r3): `dns_public`, `lan` or `reserved`.
fn dns_role(server: Ipv4Addr, gateway: Option<Ipv4Addr>) -> &'static str {
    if Some(server) == gateway {
        return "dns_router";
    }
    match HostRole::of_scope(Ipv4Scope::of(server)) {
        HostRole::Public => "dns_public",
        HostRole::Lan => "lan",
        _ => "reserved",
    }
}

fn probe(p: Option<&ProbeResult>, gateway: Option<Ipv4Addr>) -> Option<Value> {
    // `host_ms`: task 0702 decides it.
    let ProbeResult { ok, rtt_ms, err, server, host_ms: _, refused } = p?;
    let server = server.map(|s| dns_role(s, gateway));
    let refused = refused.as_ref().map(refusal);
    Some(Obj::part().put("ok", ok).put("rtt_ms", rtt_ms).put("err", err).put("server", server).put("refused", refused).done())
}

/// Task 0668: a role and two numbers of the message. The address of the sender is never stored.
fn refusal(r: &ProbeRefusal) -> Value {
    let ProbeRefusal { by, icmp_type, code } = r;
    Obj::part().put("by", by).put("icmp_type", icmp_type).put("code", code).done()
}

fn multi(m: &MultiResult) -> Value {
    let MultiResult { ok, of, rtt_ms, host_ms } = m;
    Obj::part().put("ok", ok).put("of", of).put("rtt_ms", rtt_ms).put("host_ms", host_ms).done()
}

fn sample(ts: DateTime<Utc>, s: &Sample) -> Value {
    let Sample {
        iface,
        role,
        link: link_state,
        gw,
        isp,
        net,
        tcp,
        dns,
        dns_class,
        dns_answer,
        dns_used,
        rx_delta,
        tx_delta,
        state,
        speedtest_active,
        overrun,
        scan_active,
        scan_external,
        t,
        freq_mhz,
        pkt_delta,
        v6,
    } = s;
    // The IPv6 probe results: no reader of a bundle asked for them yet.
    let Sample6 { gw6: _, net6: _, tcp6: _, dns6: _, dns6_class: _, state6 } = v6;
    // Without a read link the gateway is not known: a DNS server then gets the role of its scope.
    let gateway = link_state.as_ref().and_then(|l| l.gateway);
    Obj::new(ts, "sample")
        .put("t", t)
        .put("iface", iface)
        .put("role", role)
        .put("state", state)
        .put_read("link", link_state.as_ref().map(link))
        .put("gw", probe(gw.as_ref(), gateway))
        .put("isp", probe(isp.as_ref(), gateway))
        .put("net", multi(net))
        .put("tcp", tcp.as_ref().map(multi))
        .put("dns", probe(dns.as_ref(), gateway))
        .put("dns_class", dns_class)
        .put("dns_answer", dns_answer)
        .put("dns_used", dns_used)
        .put_read("rx_delta", *rx_delta)
        .put_read("tx_delta", *tx_delta)
        .put("speedtest_active", speedtest_active)
        .put("overrun", overrun)
        .put("scan_active", scan_active)
        // `true`: another program scanned in this tick; `false`: none did. Absent: not known (no
        // listener, a cable, an older session).
        .put("scan_external", scan_external)
        .put("freq_mhz", freq_mhz)
        .put("pkt_delta", pkt_delta)
        // The IPv6 state of the path, with the words of `state`. Absent: IPv6 was not measured.
        .put("state6", state6)
        .done()
}
