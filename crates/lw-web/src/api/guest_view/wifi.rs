//! The guest rules of the radio: the names and the BSSIDs of networks go, and the totals of the traffic.

use crate::model::{ScanBss, ScanReport, SurveyEntry, WifiStation};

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
pub(super) fn strip_survey(e: &mut SurveyEntry) {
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
