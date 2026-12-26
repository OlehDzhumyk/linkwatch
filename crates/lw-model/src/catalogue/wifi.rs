//! The record `wifi`: the station statistics of one Wi-Fi path (`crates/lw-model/src/model/wifi.rs`, `WifiStation`).

use super::{Base as B, FirstReader as F, Kind as K, NotRead as N, Unit as U, *};

const STATION: Source = Source {
    scope: Scope::Path,
    period: Period::Config("intervals.wifi_s"),
    reader: "lw-sense: wifi/mod.rs, parse_station",
    platforms: Platforms::Linux,
    time: TimeOf::Read,
};
/// The fields that come from the interface, not from the station.
const IFACE: Source = Source { reader: "lw-sense: wifi/mod.rs, station", ..STATION };
/// The fields of task 0223.
const DETAILS: Source = Source { reader: "lw-sense: wifi/rate_info.rs, apply_details", ..STATION };
/// The fields of task 0685.
const FACTS: Source = Source { reader: "lw-sense: wifi/radio_facts.rs, apply", ..STATION };

const LEVEL: Kind = K::Level(Hold::NextRead);
const ASSOCIATION: Kind = K::Counter(Since::Association);
/// "Cumulative as reported by the driver": the code does not say since when.
const TOTAL: Kind = K::Counter(Since::NotKnown);
/// A station that is not connected has `connected = false` and no other field.
const OPT: &[NotRead] = &[N::Absent, N::NothingThere];
/// `OPT`, and the platform can lack the value.
const SIGNAL: &[NotRead] = &[N::Absent, N::NothingThere, N::SignalSet];
/// A class in a group that can be absent.
const CLASS: &[NotRead] = &[N::Absent, N::NoGroup];
const INGEST: FirstReader = F::Code("lw-core: analyze/ingest.rs, wifi");
const NONE: FirstReader = F::CollectedOnly;
const FRAMES: Base = B::Field("wifi.tx_packets");

pub(super) const ROWS: &[Row] = &[
    row("wifi", K::Group, U::None, B::None, &[N::NoLine, N::ReaderState], INGEST, &STATION),
    row("wifi.iface", K::Key, U::Name, B::None, &[N::Never], INGEST, &STATION),
    row("wifi.connected", LEVEL, U::YesNo, B::None, &[N::Never], INGEST, &STATION),
    row("wifi.bssid", LEVEL, U::Address, B::None, SIGNAL, F::Code("lw-session: acc.rs"), &STATION),
    row("wifi.ssid", LEVEL, U::Name, B::None, SIGNAL, NONE, &IFACE),
    row("wifi.freq_mhz", LEVEL, U::Mhz, B::None, SIGNAL, INGEST, &IFACE),
    row("wifi.channel", LEVEL, U::Number, B::None, SIGNAL, INGEST, &IFACE),
    row("wifi.width_mhz", LEVEL, U::Mhz, B::None, OPT, NONE, &IFACE),
    row("wifi.power_save", LEVEL, U::YesNo, B::None, SIGNAL, INGEST, &IFACE),
    row("wifi.connected_s", ASSOCIATION, U::Seconds, B::None, OPT, NONE, &STATION),
    row("wifi.inactive_ms", LEVEL, U::Milliseconds, B::None, OPT, NONE, &DETAILS),
    // Signal.
    row("wifi.signal_dbm", LEVEL, U::Dbm, B::None, SIGNAL, INGEST, &STATION),
    row("wifi.signal_avg_dbm", LEVEL, U::Dbm, B::None, OPT, NONE, &STATION),
    row("wifi.chain_signal_dbm", LEVEL, U::Dbm, B::None, OPT, NONE, &DETAILS),
    row("wifi.chain_signal_avg_dbm", LEVEL, U::Dbm, B::None, OPT, NONE, &FACTS),
    row("wifi.ack_signal_avg_dbm", LEVEL, U::Dbm, B::None, OPT, NONE, &FACTS),
    row("wifi.beacon_signal_avg_dbm", LEVEL, U::Dbm, B::None, OPT, NONE, &FACTS),
    // Rate.
    row("wifi.tx_bitrate_mbps", LEVEL, U::MbitPerSecond, B::None, OPT, NONE, &STATION),
    row("wifi.rx_bitrate_mbps", LEVEL, U::MbitPerSecond, B::None, OPT, NONE, &STATION),
    row("wifi.expected_tput_mbps", LEVEL, U::MbitPerSecond, B::None, OPT, NONE, &DETAILS),
    row("wifi.tx_mcs", LEVEL, U::Number, B::None, OPT, NONE, &DETAILS),
    row("wifi.tx_nss", LEVEL, U::Count, B::None, OPT, NONE, &DETAILS),
    row("wifi.tx_rate_width_mhz", LEVEL, U::Mhz, B::None, OPT, NONE, &DETAILS),
    row("wifi.rx_mcs", LEVEL, U::Number, B::None, OPT, NONE, &FACTS),
    row("wifi.rx_nss", LEVEL, U::Count, B::None, OPT, NONE, &FACTS),
    row("wifi.rx_rate_width_mhz", LEVEL, U::Mhz, B::None, OPT, NONE, &FACTS),
    row("wifi.rx_guard_ns", LEVEL, U::Nanoseconds, B::None, OPT, NONE, &FACTS),
    // Settings of the association.
    row("wifi.wmm", LEVEL, U::YesNo, B::None, OPT, NONE, &FACTS),
    row("wifi.mfp", LEVEL, U::YesNo, B::None, OPT, NONE, &FACTS),
    row("wifi.short_slot", LEVEL, U::YesNo, B::None, OPT, NONE, &FACTS),
    row("wifi.dtim_period", LEVEL, U::Count, B::None, OPT, NONE, &FACTS),
    // Totals.
    row("wifi.tx_retries", TOTAL, U::Count, FRAMES, SIGNAL, INGEST, &STATION),
    row("wifi.tx_failed", TOTAL, U::Count, FRAMES, OPT, INGEST, &STATION),
    row("wifi.beacon_loss", TOTAL, U::Count, B::NotKnown, SIGNAL, INGEST, &STATION),
    row("wifi.beacon_rx", ASSOCIATION, U::Count, B::NotKnown, OPT, NONE, &DETAILS),
    row("wifi.rx_drop_misc", TOTAL, U::Count, B::NotKnown, OPT, NONE, &DETAILS),
    row("wifi.fcs_errors", TOTAL, U::Count, B::NotKnown, OPT, NONE, &DETAILS),
    row("wifi.tx_packets", ASSOCIATION, U::Count, B::None, OPT, NONE, &FACTS),
    row("wifi.rx_packets", ASSOCIATION, U::Count, B::None, OPT, NONE, &FACTS),
    row("wifi.tx_bytes", ASSOCIATION, U::Bytes, B::None, OPT, NONE, &FACTS),
    row("wifi.rx_bytes", ASSOCIATION, U::Bytes, B::None, OPT, NONE, &FACTS),
    row("wifi.tx_airtime_us", ASSOCIATION, U::Microseconds, B::NotKnown, OPT, NONE, &FACTS),
    row("wifi.rx_airtime_us", ASSOCIATION, U::Microseconds, B::NotKnown, OPT, NONE, &FACTS),
    // Totals per priority class.
    row("wifi.tx_class_frames", K::Group, U::None, B::None, OPT, NONE, &FACTS),
    row("wifi.tx_class_frames.be", ASSOCIATION, U::Count, B::None, CLASS, NONE, &FACTS),
    row("wifi.tx_class_frames.bk", ASSOCIATION, U::Count, B::None, CLASS, NONE, &FACTS),
    row("wifi.tx_class_frames.vi", ASSOCIATION, U::Count, B::None, CLASS, NONE, &FACTS),
    row("wifi.tx_class_frames.vo", ASSOCIATION, U::Count, B::None, CLASS, NONE, &FACTS),
    row("wifi.tx_class_frames.other", ASSOCIATION, U::Count, B::None, CLASS, NONE, &FACTS),
    row("wifi.tx_class_retries", K::Group, U::None, B::None, OPT, NONE, &FACTS),
    row("wifi.tx_class_retries.be", ASSOCIATION, U::Count, B::Field("wifi.tx_class_frames.be"), CLASS, NONE, &FACTS),
    row("wifi.tx_class_retries.bk", ASSOCIATION, U::Count, B::Field("wifi.tx_class_frames.bk"), CLASS, NONE, &FACTS),
    row("wifi.tx_class_retries.vi", ASSOCIATION, U::Count, B::Field("wifi.tx_class_frames.vi"), CLASS, NONE, &FACTS),
    row("wifi.tx_class_retries.vo", ASSOCIATION, U::Count, B::Field("wifi.tx_class_frames.vo"), CLASS, NONE, &FACTS),
    row("wifi.tx_class_retries.other", ASSOCIATION, U::Count, B::Field("wifi.tx_class_frames.other"), CLASS, NONE, &FACTS),
    row("wifi.tx_class_failed", K::Group, U::None, B::None, OPT, NONE, &FACTS),
    row("wifi.tx_class_failed.be", ASSOCIATION, U::Count, B::Field("wifi.tx_class_frames.be"), CLASS, NONE, &FACTS),
    row("wifi.tx_class_failed.bk", ASSOCIATION, U::Count, B::Field("wifi.tx_class_frames.bk"), CLASS, NONE, &FACTS),
    row("wifi.tx_class_failed.vi", ASSOCIATION, U::Count, B::Field("wifi.tx_class_frames.vi"), CLASS, NONE, &FACTS),
    row("wifi.tx_class_failed.vo", ASSOCIATION, U::Count, B::Field("wifi.tx_class_frames.vo"), CLASS, NONE, &FACTS),
    row("wifi.tx_class_failed.other", ASSOCIATION, U::Count, B::Field("wifi.tx_class_frames.other"), CLASS, NONE, &FACTS),
];
