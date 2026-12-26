//! The records `survey` (the times of each channel) and `scan` (the networks around the host).

use super::{Base as B, FirstReader as F, Kind as K, NotRead as N, Unit as U, *};

const SURVEY: Source = Source {
    scope: Scope::Channel,
    period: Period::Rule("all channels: the larger of intervals.scan_s and 300 s; the used channel: each 1 s while it is busy"),
    reader: "lw-sense: wifi/mod.rs, parse_survey",
    platforms: Platforms::Linux,
    time: TimeOf::Read,
};
const SCAN: Source = Source {
    scope: Scope::Path,
    period: Period::Rule("intervals.scan_s, and one more scan when the channel is busy"),
    reader: "lw-sense: wifi/mod.rs, scan_results",
    ..SURVEY
};
const NETWORK: Source = Source { scope: Scope::AccessPoint, reader: "lw-sense: wifi/mod.rs, parse_bss", ..SCAN };

const LEVEL: Kind = K::Level(Hold::NextRead);
/// "Times are cumulative ms": the code does not say since when.
const TOTAL: Kind = K::Counter(Since::NotKnown);
/// `channel_load` in `wifi/mod.rs` divides by the active time.
const ACTIVE: Base = B::Field("survey.entries[].active_ms");
const OPT: &[NotRead] = &[N::Absent];
const WHOLE: &[NotRead] = &[N::NoLine, N::ReaderState];
const NONE: FirstReader = F::CollectedOnly;

pub(super) const ROWS: &[Row] = &[
    row("survey", K::Group, U::None, B::None, WHOLE, NONE, &SURVEY),
    row("survey.iface", K::Key, U::Name, B::None, &[N::Never], NONE, &SURVEY),
    row("survey.entries", K::List, U::None, B::None, &[N::EmptyList], NONE, &SURVEY),
    row("survey.entries[].freq_mhz", K::Key, U::Mhz, B::None, &[N::Never], NONE, &SURVEY),
    // Some drivers never set it; then the frequency of the interface marks the entry. When that read fails too, each entry
    // has false.
    row("survey.entries[].in_use", LEVEL, U::YesNo, B::None, &[N::ZeroWritten], NONE, &SURVEY),
    row("survey.entries[].noise_dbm", LEVEL, U::Dbm, B::None, OPT, NONE, &SURVEY),
    row("survey.entries[].active_ms", TOTAL, U::Milliseconds, B::None, OPT, NONE, &SURVEY),
    row("survey.entries[].busy_ms", TOTAL, U::Milliseconds, ACTIVE, &[N::Absent, N::SignalSet], NONE, &SURVEY),
    row("survey.entries[].rx_ms", TOTAL, U::Milliseconds, ACTIVE, OPT, NONE, &SURVEY),
    row("survey.entries[].tx_ms", TOTAL, U::Milliseconds, ACTIVE, OPT, NONE, &SURVEY),
    row("survey.entries[].ext_busy_ms", TOTAL, U::Milliseconds, ACTIVE, OPT, NONE, &SURVEY),
    row("survey.entries[].bss_rx_ms", TOTAL, U::Milliseconds, ACTIVE, OPT, NONE, &SURVEY),
    // On this channel or on all of them: the driver decides, so no base is named.
    row("survey.entries[].scan_ms", TOTAL, U::Milliseconds, B::NotKnown, OPT, NONE, &SURVEY),
    row("scan", K::Group, U::None, B::None, WHOLE, NONE, &SCAN),
    row("scan.iface", K::Key, U::Name, B::None, &[N::Never], NONE, &SCAN),
    row("scan.fresh", LEVEL, U::YesNo, B::None, &[N::Never], NONE, &SCAN),
    // Absent: a scan of the normal period.
    row("scan.reason", LEVEL, U::Word, B::None, &[N::NothingThere], NONE, &SCAN),
    row("scan.bss", K::List, U::None, B::None, &[N::EmptyList], NONE, &SCAN),
    row("scan.bss[].bssid", K::Key, U::Address, B::None, &[N::Never], NONE, &NETWORK),
    // Absent: a hidden network.
    row("scan.bss[].ssid", LEVEL, U::Name, B::None, &[N::Absent, N::NothingThere], NONE, &NETWORK),
    row("scan.bss[].freq_mhz", LEVEL, U::Mhz, B::None, &[N::Never], NONE, &NETWORK),
    row("scan.bss[].channel", LEVEL, U::Number, B::None, OPT, NONE, &NETWORK),
    row("scan.bss[].width_mhz", LEVEL, U::Mhz, B::None, OPT, NONE, &NETWORK),
    row("scan.bss[].signal_dbm", LEVEL, U::Dbm, B::None, OPT, NONE, &NETWORK),
    row("scan.bss[].seen_ms_ago", LEVEL, U::Milliseconds, B::None, OPT, NONE, &NETWORK),
    row("scan.bss[].associated", LEVEL, U::YesNo, B::None, &[N::AbsentFalse], NONE, &NETWORK),
    row("scan.bss[].security", LEVEL, U::Word, B::None, OPT, NONE, &NETWORK),
    row("scan.bss[].wps", LEVEL, U::YesNo, B::None, &[N::AbsentFalse], NONE, &NETWORK),
    row("scan.bss[].pmf", LEVEL, U::Word, B::None, OPT, NONE, &NETWORK),
    row("scan.bss[].bss_load_stations", LEVEL, U::Count, B::None, &[N::NothingThere], NONE, &NETWORK),
    row("scan.bss[].bss_load_util_255", LEVEL, U::PartOf255, B::None, &[N::NothingThere], NONE, &NETWORK),
];
