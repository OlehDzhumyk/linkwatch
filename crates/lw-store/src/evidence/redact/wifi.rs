//! The bundle rules of the radio: the own station, a scan, a survey and the load of the channel. No
//! name of a network stays; a BSSID gets a name per bundle.

use super::{Obj, Redactor};
use crate::model::{ChannelLoad, ScanBss, ScanReport, SurveyEntry, WifiStation};
use chrono::{DateTime, Utc};
use serde_json::Value;

impl Redactor {
    pub(super) fn station(&self, ts: DateTime<Utc>, w: &WifiStation) -> Value {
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

    pub(super) fn scan(&mut self, ts: DateTime<Utc>, s: &ScanReport) -> Value {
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

pub(super) fn survey_entry(e: &SurveyEntry) -> Value {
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

pub(super) fn channel_load(c: &ChannelLoad) -> Value {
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
