//! The record `channel_load`: the shares of the used channel between two surveys (`channel_load` in
//! `crates/lw-sense/src/wifi/mod.rs`).

use super::{Base as B, FirstReader as F, Kind as K, NotRead as N, Unit as U, *};

/// A record needs two surveys of one frequency in sequence. The survey reads while a channel is busy give no record.
const LOAD: Source = Source {
    scope: Scope::Channel,
    period: Period::Config("intervals.survey_s"),
    reader: "lw-sense: wifi/mod.rs, channel_load",
    platforms: Platforms::Linux,
    time: TimeOf::Read,
};
/// A share of the time since the survey before.
const SHARE: Kind = K::Level(Hold::PeriodBefore);
const OVER: Base = B::Field("channel_load.interval_ms");
const BUSY: FirstReader = F::Code("lw-core: analyze/busy.rs, record_load");
const INGEST: FirstReader = F::Code("lw-core: analyze/ingest.rs");

pub(super) const ROWS: &[Row] = &[
    // No record: a first survey, another frequency, no busy or active time, or a lower counter.
    row("channel_load", K::Group, U::None, B::None, &[N::NoLine, N::ReaderState], BUSY, &LOAD),
    row("channel_load.iface", K::Key, U::Name, B::None, &[N::Never], INGEST, &LOAD),
    row("channel_load.freq_mhz", K::Level(Hold::NextRead), U::Mhz, B::None, &[N::Never], BUSY, &LOAD),
    row("channel_load.noise_dbm", K::Level(Hold::NextRead), U::Dbm, B::None, &[N::Absent], F::CollectedOnly, &LOAD),
    row("channel_load.interval_ms", K::Counter(Since::ReadBefore), U::Milliseconds, B::None, &[N::Never], BUSY, &LOAD),
    row("channel_load.busy_pct", SHARE, U::Percent, OVER, &[N::Never], BUSY, &LOAD),
    row("channel_load.rx_pct", SHARE, U::Percent, OVER, &[N::Absent, N::OldValue("0, up to 1.1.1")], INGEST, &LOAD),
    row("channel_load.tx_pct", SHARE, U::Percent, OVER, &[N::Absent, N::OldValue("0, up to 1.1.1")], F::CollectedOnly, &LOAD),
    row("channel_load.ext_busy_pct", SHARE, U::Percent, OVER, &[N::Absent, N::NoComparison], F::CollectedOnly, &LOAD),
    row("channel_load.bss_rx_pct", SHARE, U::Percent, OVER, &[N::Absent, N::NoComparison], F::CollectedOnly, &LOAD),
];
