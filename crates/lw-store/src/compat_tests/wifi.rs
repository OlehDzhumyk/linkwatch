//! The records of the radio with every field set. No literal here has `..`.

use super::text;
use crate::model::*;

pub(super) fn station() -> WifiStation {
    WifiStation {
        iface: text(),
        connected: true,
        bssid: Some(text()),
        ssid: Some(text()),
        freq_mhz: Some(5180),
        channel: Some(36),
        width_mhz: Some(80),
        signal_dbm: Some(-50),
        signal_avg_dbm: Some(-50),
        tx_bitrate_mbps: Some(1.0),
        rx_bitrate_mbps: Some(1.0),
        tx_retries: Some(1),
        tx_failed: Some(1),
        beacon_loss: Some(1),
        connected_s: Some(1),
        power_save: Some(true),
        tx_mcs: Some(1),
        tx_nss: Some(1),
        tx_rate_width_mhz: Some(20),
        expected_tput_mbps: Some(1.0),
        beacon_rx: Some(1),
        rx_drop_misc: Some(1),
        chain_signal_dbm: Some(vec![-50]),
        inactive_ms: Some(1),
        fcs_errors: Some(1),
        tx_packets: Some(1),
        rx_packets: Some(1),
        tx_bytes: Some(1),
        rx_bytes: Some(1),
        rx_mcs: Some(1),
        rx_nss: Some(1),
        rx_rate_width_mhz: Some(20),
        rx_guard_ns: Some(800),
        chain_signal_avg_dbm: Some(vec![-50]),
        wmm: Some(true),
        mfp: Some(true),
        short_slot: Some(true),
        dtim_period: Some(1),
        tx_class_frames: Some(class_counts()),
        tx_class_retries: Some(class_counts()),
        tx_class_failed: Some(class_counts()),
        tx_airtime_us: Some(1),
        rx_airtime_us: Some(1),
        ack_signal_avg_dbm: Some(-50),
        beacon_signal_avg_dbm: Some(-50),
    }
}

fn class_counts() -> TxClassCounts {
    TxClassCounts { be: Some(1), bk: Some(1), vi: Some(1), vo: Some(1), other: Some(1) }
}

pub(super) fn survey() -> SurveyEntry {
    SurveyEntry {
        freq_mhz: 5180,
        in_use: true,
        noise_dbm: Some(-90),
        active_ms: Some(1),
        busy_ms: Some(1),
        rx_ms: Some(1),
        tx_ms: Some(1),
        ext_busy_ms: Some(1),
        bss_rx_ms: Some(1),
        scan_ms: Some(1),
    }
}

pub(super) fn channel_load() -> ChannelLoad {
    ChannelLoad {
        iface: text(),
        freq_mhz: 5180,
        noise_dbm: Some(-90),
        busy_pct: 1.0,
        rx_pct: Some(1.0),
        tx_pct: Some(1.0),
        interval_ms: 1,
        ext_busy_pct: Some(1.0),
        bss_rx_pct: Some(1.0),
    }
}

pub(super) fn scan() -> ScanReport {
    let bss = ScanBss {
        bssid: text(),
        ssid: Some(text()),
        freq_mhz: 5180,
        channel: Some(36),
        width_mhz: Some(80),
        signal_dbm: Some(-50.0),
        seen_ms_ago: Some(1),
        associated: true,
        security: Some(text()),
        wps: true,
        pmf: Some(text()),
        bss_load_stations: Some(1),
        bss_load_util_255: Some(1),
        // Never in a record (task 0570): a line with this field fails the compare of the lines.
        password: crate::model::WifiPassword::Yes,
    };
    ScanReport { iface: text(), bss: vec![bss], fresh: true, reason: Some(text()) }
}
