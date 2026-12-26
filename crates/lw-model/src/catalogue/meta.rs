//! What each line has (`Envelope` in `crates/lw-model/src/model.rs`), the heartbeat (`crates/lw-store/src/recover.rs`) and
//! `meta.json` (`crates/lw-model/src/model/session_meta.rs`, `target.rs`, `crates/lw-model/src/adapter_id.rs`).

use super::{Base as B, FirstReader as F, Kind as K, NotRead as N, Unit as U, *};

const LINE: Source =
    Source { scope: Scope::Line, period: Period::EachLine, reader: "lw-store: writer.rs", platforms: Platforms::All, time: TimeOf::Event };
/// A record of a newer version, as this version reads it. This version never writes it.
const NEWER: Source = Source { period: Period::NotKnown, reader: "lw-model: model.rs", time: TimeOf::NotKnown, ..LINE };
const BEAT: Source =
    Source { scope: Scope::Run, period: Period::Config("intervals.heartbeat_s"), reader: "lw-run: background.rs, heartbeat_loop", ..LINE };
/// The store writes the file anew with each heartbeat line.
const BEAT_FILE: Source = Source { reader: "lw-store: writer.rs", time: TimeOf::NoLine, ..BEAT };
const META: Source = Source {
    scope: Scope::Session,
    period: Period::Session,
    reader: "lw-run: session_run.rs",
    platforms: Platforms::All,
    time: TimeOf::NoLine,
};
const FROM_HOST: Source = Source { scope: Scope::Host, platforms: Platforms::Linux, ..META };
/// The config can give the ISP hop, so each platform can have it.
const HOP_AT_START: Source = Source { platforms: Platforms::All, ..FROM_HOST };
/// The network of each path at the start of the session. A later read fills an absent value.
const TARGET: Source = Source { scope: Scope::Path, platforms: Platforms::Linux, reader: "lw-run: target_watch.rs", ..META };
/// No code writes it today.
const SIGNALS: Source = Source { scope: Scope::Host, period: Period::NotKnown, reader: "none: no code writes it today", ..META };
/// An entry holds from its `since` until the next entry of the path.
const ADAPTER: Source = Source {
    scope: Scope::Path,
    period: Period::ChangeLook(10),
    reader: "lw-sense: adapter_id.rs",
    platforms: Platforms::Linux,
    time: TimeOf::NoLine,
};

const NEVER: &[NotRead] = &[N::Never];
/// The host does not say it, or is no Linux.
const UNKNOWN: &[NotRead] = &[N::Placeholder("unknown")];
const ABSENT: &[NotRead] = &[N::Absent];
/// The person gave none.
const NOT_GIVEN: &[NotRead] = &[N::NothingThere];
/// "Not read", never "there is none". A device of the kind that has no such value looks the same.
const ADAPTER_VALUE: &[NotRead] = &[N::Absent];

const NONE: FirstReader = F::CollectedOnly;
const INGEST: FirstReader = F::Code("lw-core: analyze/ingest.rs");
const HOP: FirstReader = F::Code("lw-core: analyze/hop.rs");
const SEQ: FirstReader = F::Code("lw-session: restart_gap.rs");
const ACC: FirstReader = F::Code("lw-session: acc.rs, from_day");
const FINGERPRINT: FirstReader = F::Code("lw-session: lib.rs, merge_fingerprint");
const ROUTER_MAC: FirstReader = F::Code("lw-core: analyze/stages/shared_wan.rs, mac_hidden");
const COMPARE: FirstReader = F::Code("lw-core: compare/rows.rs");
/// The start rule and the watch of the run ask it. No finding reads the value.
const SAME_NETWORK: FirstReader = F::Code("lw-core: target_network.rs, first_difference");

pub(super) const LINE_ROWS: &[Row] = &[
    row("line.v", K::Envelope, U::Number, B::None, NEVER, F::Code("lw-model: stored_line.rs"), &LINE),
    // A new name each time that the store opens a session.
    row("line.run", K::Envelope, U::Name, B::None, NEVER, HOP, &LINE),
    // A gap in it: lost records.
    row("line.seq", K::Envelope, U::Number, B::None, NEVER, SEQ, &LINE),
    // When the store made the line. For the time of the value see `TimeOf`.
    row("line.ts", K::Envelope, U::Time, B::None, NEVER, INGEST, &LINE),
    // CLOCK_MONOTONIC: compare inside one boot only. 0: the line has none.
    row("line.mono_ns", K::Envelope, U::Nanoseconds, B::None, &[N::ZeroWritten], INGEST, &LINE),
    row("line.type", K::Envelope, U::Word, B::None, NEVER, INGEST, &LINE),
    row("unknown", K::Envelope, U::None, B::None, &[N::NothingThere], NONE, &NEWER),
    row("heartbeat", K::Heartbeat, U::None, B::None, &[N::NoLine], NONE, &BEAT),
    // From the start of the session in this process, by the monotonic clock.
    // From the clock of `line.mono_ns`: a failed read of it gives 0 here too.
    row("heartbeat.uptime_s", K::Heartbeat, U::Seconds, B::None, &[N::ZeroWritten], NONE, &BEAT),
    row("heartbeat_file.ts", K::Heartbeat, U::Time, B::None, NEVER, NONE, &BEAT_FILE),
    row("heartbeat_file.boot_id", K::Heartbeat, U::Name, B::None, UNKNOWN, NONE, &BEAT_FILE),
    row("heartbeat_file.mono_ns", K::Heartbeat, U::Nanoseconds, B::None, &[N::ZeroWritten], NONE, &BEAT_FILE),
    // CLOCK_BOOTTIME of Linux: it counts the sleep. Another platform writes the value of `mono_ns`.
    row("heartbeat_file.boot_ns", K::Heartbeat, U::Nanoseconds, B::None, ABSENT, NONE, &BEAT_FILE),
];

pub(super) const META_ROWS: &[Row] = &[
    row("meta.v", K::Meta, U::Number, B::None, NEVER, NONE, &META),
    row("meta.session", K::Meta, U::Name, B::None, NEVER, ACC, &META),
    row("meta.started", K::Meta, U::Time, B::None, NEVER, F::Code("lw-session: window.rs"), &META),
    row("meta.host", K::Meta, U::Name, B::None, UNKNOWN, COMPARE, &FROM_HOST),
    row("meta.version", K::Meta, U::Name, B::None, NEVER, ACC, &META),
    row("meta.point", K::Meta, U::Name, B::None, NOT_GIVEN, COMPARE, &META),
    // The session list shows it. That is a display.
    row("meta.label", K::Meta, U::Text, B::None, NOT_GIVEN, NONE, &META),
    row("meta.note", K::Meta, U::Text, B::None, NOT_GIVEN, NONE, &META),
    row("meta.config", K::Meta, U::Json, B::None, NEVER, F::Code("lw-core: analyze/reclassify.rs, classify_cfg"), &META),
    row("meta.host_id", K::Meta, U::Hash, B::None, ABSENT, NONE, &FROM_HOST),
    // The offset at the start of the session.
    // A time zone that could not be read counts as UTC (the crate `chrono`): 0.
    row("meta.tz_offset_s", K::Meta, U::Seconds, B::None, &[N::ZeroWritten], F::Code("lw-core: analyze/tz.rs"), &META),
    row("meta.clock_synced", K::Meta, U::YesNo, B::None, ABSENT, ACC, &FROM_HOST),
    row("meta.network", K::Meta, U::None, B::None, ABSENT, F::Code("lw-session: acc.rs"), &HOP_AT_START),
    row("meta.network.gateway_ip", K::Meta, U::Address, B::None, ABSENT, FINGERPRINT, &FROM_HOST),
    row("meta.network.gateway_mac", K::Meta, U::Address, B::None, ABSENT, ROUTER_MAC, &FROM_HOST),
    row("meta.network.subnet", K::Meta, U::Address, B::None, ABSENT, FINGERPRINT, &FROM_HOST),
    row("meta.network.bssids", K::Meta, U::Address, B::None, &[N::EmptyList], FINGERPRINT, &FROM_HOST),
    row("meta.network.isp_hop", K::Meta, U::Address, B::None, ABSENT, FINGERPRINT, &HOP_AT_START),
    row("meta.targets", K::Meta, U::None, B::None, &[N::EmptyList], ROUTER_MAC, &TARGET),
    row("meta.targets[].iface", K::Meta, U::Name, B::None, NEVER, SAME_NETWORK, &TARGET),
    row("meta.targets[].role", K::Meta, U::Word, B::None, NEVER, SAME_NETWORK, &TARGET),
    row("meta.targets[].gateway_ip", K::Meta, U::Address, B::None, ABSENT, SAME_NETWORK, &TARGET),
    row("meta.targets[].gateway_mac", K::Meta, U::Address, B::None, ABSENT, ROUTER_MAC, &TARGET),
    row("meta.targets[].subnet", K::Meta, U::Address, B::None, ABSENT, SAME_NETWORK, &TARGET),
    // Absent on a cable: there is none.
    row("meta.targets[].ssid", K::Meta, U::Name, B::None, &[N::Absent, N::NothingThere], SAME_NETWORK, &TARGET),
    // Absent: the full set of Linux.
    row("meta.signals", K::Meta, U::None, B::None, NOT_GIVEN, NONE, &SIGNALS),
    row("meta.signals.platform", K::Meta, U::Word, B::None, &[N::NoGroup], NONE, &SIGNALS),
    row("meta.signals.given", K::Meta, U::Word, B::None, &[N::NoGroup], NONE, &SIGNALS),
    row("meta.signals.missing{}", K::Meta, U::Word, B::None, &[N::NoGroup], NONE, &SIGNALS),
    // Empty: not known.
    row("meta.adapters", K::Meta, U::None, B::None, &[N::EmptyList], NONE, &ADAPTER),
    row("meta.adapters[].iface", K::Meta, U::Name, B::None, NEVER, NONE, &ADAPTER),
    row("meta.adapters[].since", K::Meta, U::Time, B::None, NEVER, NONE, &ADAPTER),
    row("meta.adapters[].kernel", K::Meta, U::Name, B::None, ADAPTER_VALUE, NONE, &ADAPTER),
    row("meta.adapters[].driver", K::Meta, U::Name, B::None, ADAPTER_VALUE, NONE, &ADAPTER),
    row("meta.adapters[].driver_version", K::Meta, U::Name, B::None, ADAPTER_VALUE, NONE, &ADAPTER),
    row("meta.adapters[].bus", K::Meta, U::Name, B::None, ADAPTER_VALUE, NONE, &ADAPTER),
    row("meta.adapters[].vendor", K::Meta, U::Name, B::None, ADAPTER_VALUE, NONE, &ADAPTER),
    row("meta.adapters[].device", K::Meta, U::Name, B::None, ADAPTER_VALUE, NONE, &ADAPTER),
    row("meta.adapters[].antennas", K::Meta, U::Count, B::None, &[N::Absent, N::NothingThere], NONE, &ADAPTER),
];
