//! The records `host`, `lan` and `router` (`crates/lw-model/src/model/observer_samples.rs`, `no_rate.rs`) and the record
//! `speed` (`model/speed.rs`).

use super::{Base as B, FirstReader as F, Kind as K, NotRead as N, Unit as U, *};

const HOST: Source = Source {
    scope: Scope::Host,
    period: Period::Config("intervals.host_s"),
    reader: "lw-sense: host.rs, sample",
    platforms: Platforms::Linux,
    time: TimeOf::Read,
};
/// Each platform writes the line, some with the free space only.
const ALL: Source = Source { platforms: Platforms::All, ..HOST };
/// The free space of the disk with the data directory. Each Unix has it.
const DISK: Source = Source { reader: "lw-store: disk.rs, free_bytes", platforms: Platforms::All, ..HOST };
/// The last read of each Wi-Fi station, by interface.
const POWER_SAVE: Source = Source { scope: Scope::Path, reader: "lw-run: observer.rs", ..HOST };
const SWEEP: Source = Source {
    scope: Scope::Lan,
    period: Period::Config("intervals.lan_s"),
    reader: "lw-sense: lan.rs, count",
    platforms: Platforms::Linux,
    time: TimeOf::Read,
};
/// A pause shorter than 5 s is 5 s. A failed poll gives no line.
const POLL: Source = Source {
    scope: Scope::Router,
    period: Period::Config("router.interval_s"),
    reader: "lw-router: igd_poll.rs, poll_endpoints",
    platforms: Platforms::All,
    time: TimeOf::Read,
};
/// The description of the router: linkwatch reads it when it looks for the router, not in each poll.
const DESCRIPTION: Source = Source {
    period: Period::Rule("at the first poll of a run, and again after 3 failed polls in sequence"),
    reader: "lw-router: lib.rs, poll",
    ..POLL
};
/// What linkwatch makes from two polls.
const RATE: Source = Source { reader: "lw-router: wan_rates.rs", ..POLL };
const RESET: Source = Source { reader: "lw-router: counter_reset.rs, note", ..POLL };
/// The line is written at the end of the test.
const TEST: Source = Source {
    scope: Scope::Path,
    period: Period::Rule("speed.interval_min, in the peak window speed.peak_interval_min; the first after speed.first_after_s"),
    reader: "lw-speed: lib.rs, fetch",
    platforms: Platforms::All,
    time: TimeOf::Read,
};
const TCP_INFO: Source = Source { reader: "lw-sense: probe/tcp_info.rs", platforms: Platforms::Linux, ..TEST };

const LEVEL: Kind = K::Level(Hold::NextRead);
/// A share, a rate or a word about the time since the read before.
const BEFORE: Kind = K::Level(Hold::PeriodBefore);
/// The number of devices or addresses of one sweep.
const SWEPT: Kind = K::Counter(Since::ThisTask);
const THIS_TEST: Kind = K::Counter(Since::ThisTask);

const NEVER: &[NotRead] = &[N::Never];
const ABSENT: &[NotRead] = &[N::Absent];
const SIGNAL: &[NotRead] = &[N::Absent, N::SignalSet];
/// Not read, or the source does not exist on this host (no chrony or no time source; no profile file).
const NO_SOURCE: &[NotRead] = &[N::Absent, N::NothingThere];
/// The router did not give the text, or the text had an address in it and was left out.
const TEXT: &[NotRead] = &[N::Absent];
/// The router did not give the rate, or it gave 0.
const ROUTER_RATE: &[NotRead] = &[N::Absent, N::AbsentZero];
/// The router did not give the total. 0 can also be the answer of a router that could not read it.
const ROUTER_TOTAL: &[NotRead] = &[N::Absent, N::ZeroWritten];
/// The test failed, or no byte of the body came.
const NO_BODY: &[NotRead] = &[N::CauseIn("speed.err")];
/// 0 is written after a failure, and `speed.err` has the cause.
const NO_BYTES: &[NotRead] = &[N::ZeroWritten];
const IN_TCP: &[NotRead] = &[N::NoGroup];

const NONE: FirstReader = F::CollectedOnly;
const INGEST: FirstReader = F::Code("lw-core: analyze/ingest.rs, host_sample");
const LAN_NOTE: FirstReader = F::Code("lw-core: analyze/stages/telemetry.rs, lan_report");
const ROUTER_ACC: FirstReader = F::Code("lw-core: analyze/router_acc.rs, push");
const INGEST_SPEED: FirstReader = F::Code("lw-core: analyze/ingest.rs, push");
const SPEED_LOAD: FirstReader = F::Code("lw-core: analyze/stages/shared_wan.rs, SpeedLoad");

pub(super) const HOST_ROWS: &[Row] = &[
    row("host", K::Group, U::None, B::None, &[N::NoLine], INGEST, &ALL),
    row(
        "host.cpu_pct",
        BEFORE,
        U::Percent,
        B::NotStored("the CPU time of all kinds since the read before"),
        &[N::Absent, N::NoComparison, N::SignalSet],
        INGEST,
        &HOST,
    ),
    row("host.load1", LEVEL, U::LoadAverage, B::None, ABSENT, NONE, &HOST),
    row("host.mem_used_pct", LEVEL, U::Percent, B::NotStored("the whole memory (MemTotal)"), ABSENT, NONE, &HOST),
    row("host.mem_avail_mb", LEVEL, U::Mebibytes, B::None, SIGNAL, NONE, &HOST),
    row("host.disk_free_bytes", LEVEL, U::Bytes, B::None, ABSENT, NONE, &DISK),
    row("host.temp_c", LEVEL, U::Celsius, B::None, SIGNAL, INGEST, &HOST),
    row("host.rpi_throttled", LEVEL, U::Flags, B::None, &[N::Absent, N::NothingThere, N::SignalSet], NONE, &HOST),
    row("host.throttled", LEVEL, U::YesNo, B::None, &[N::AbsentFalse, N::SignalSet], INGEST, &HOST),
    row("host.clock_synced", LEVEL, U::YesNo, B::None, SIGNAL, INGEST, &HOST),
    row("host.clock_offset_ms", LEVEL, U::Milliseconds, B::None, NO_SOURCE, NONE, &HOST),
    row("host.clock_max_error_ms", LEVEL, U::Milliseconds, B::None, NO_SOURCE, NONE, &HOST),
    row("host.wifi_power_save{}", K::Map, U::YesNo, B::None, &[N::EmptyList, N::SignalSet], INGEST, &POWER_SAVE),
    row("host.on_battery", LEVEL, U::YesNo, B::None, ABSENT, NONE, &HOST),
    row("host.power_profile", LEVEL, U::Text, B::None, NO_SOURCE, NONE, &HOST),
    row("host.tunnel_up", LEVEL, U::YesNo, B::None, ABSENT, NONE, &HOST),
    row("host.vpn_default_route", LEVEL, U::YesNo, B::None, ABSENT, NONE, &HOST),
];

pub(super) const LAN: &[Row] = &[
    row("lan", K::Group, U::None, B::None, &[N::NoLine], LAN_NOTE, &SWEEP),
    row("lan.iface", K::Key, U::Name, B::None, NEVER, NONE, &SWEEP),
    row("lan.prefix_len", LEVEL, U::PrefixBits, B::None, NEVER, NONE, &SWEEP),
    // The hosts of the subnet that the sweep asked, also those whose echo could not leave the host.
    row("lan.probed", SWEPT, U::Count, B::None, NEVER, NONE, &SWEEP),
    // An echo that could not leave the host counts as "no answer": 0 of `lan.probed` can also be a sweep that sent nothing.
    row("lan.ping_alive", SWEPT, U::Count, B::Field("lan.probed"), &[N::ZeroWritten], LAN_NOTE, &SWEEP),
    row("lan.arp_alive", SWEPT, U::Count, B::Field("lan.probed"), NEVER, LAN_NOTE, &SWEEP),
    row(
        "lan.unique_seen",
        K::Counter(Since::Other("the first sweep of the subnet in this run")),
        U::Count,
        B::None,
        NEVER,
        LAN_NOTE,
        &SWEEP,
    ),
];

pub(super) const ROUTER: &[Row] = &[
    row("router", K::Group, U::None, B::None, &[N::NoLine, N::ReaderState], ROUTER_ACC, &POLL),
    row("router.source", K::Key, U::Word, B::None, NEVER, NONE, &POLL),
    row("router.model", K::Key, U::Text, B::None, TEXT, ROUTER_ACC, &DESCRIPTION),
    row("router.wan_access", LEVEL, U::Text, B::None, TEXT, NONE, &POLL),
    row("router.phy_status", LEVEL, U::Text, B::None, TEXT, ROUTER_ACC, &POLL),
    row("router.wan_status", LEVEL, U::Text, B::None, TEXT, ROUTER_ACC, &POLL),
    row("router.last_error", LEVEL, U::Text, B::None, &[N::Absent, N::NothingThere], NONE, &POLL),
    row("router.uptime_s", K::Counter(Since::NotKnown), U::Seconds, B::None, ABSENT, ROUTER_ACC, &POLL),
    row("router.link_down_mbps", LEVEL, U::MbitPerSecond, B::None, ROUTER_RATE, ROUTER_ACC, &POLL),
    row("router.link_up_mbps", LEVEL, U::MbitPerSecond, B::None, ROUTER_RATE, NONE, &POLL),
    row("router.wan_rx_mbps", BEFORE, U::MbitPerSecond, B::None, &[N::CauseIn("router.no_rate.rx_mbps")], ROUTER_ACC, &RATE),
    row("router.wan_tx_mbps", BEFORE, U::MbitPerSecond, B::None, &[N::CauseIn("router.no_rate.tx_mbps")], NONE, &RATE),
    row("router.wan_rx_pps", BEFORE, U::PacketsPerSecond, B::None, &[N::CauseIn("router.no_rate.rx_pps")], ROUTER_ACC, &RATE),
    row("router.wan_tx_pps", BEFORE, U::PacketsPerSecond, B::None, &[N::CauseIn("router.no_rate.tx_pps")], ROUTER_ACC, &RATE),
    row("router.no_rate", K::Group, U::None, B::None, &[N::NothingThere], NONE, &RATE),
    row("router.no_rate.rx_mbps", BEFORE, U::Word, B::None, &[N::NothingThere], NONE, &RATE),
    row("router.no_rate.tx_mbps", BEFORE, U::Word, B::None, &[N::NothingThere], NONE, &RATE),
    row("router.no_rate.rx_pps", BEFORE, U::Word, B::None, &[N::NothingThere], NONE, &RATE),
    row("router.no_rate.tx_pps", BEFORE, U::Word, B::None, &[N::NothingThere], NONE, &RATE),
    row("router.wan_rx_bytes", K::Counter(Since::NotKnown), U::Bytes, B::None, ROUTER_TOTAL, NONE, &POLL),
    row("router.wan_tx_bytes", K::Counter(Since::NotKnown), U::Bytes, B::None, ROUTER_TOTAL, NONE, &POLL),
    row("router.wan_rx_pkts", K::Counter(Since::NotKnown), U::Count, B::None, ROUTER_TOTAL, NONE, &POLL),
    row("router.wan_tx_pkts", K::Counter(Since::NotKnown), U::Count, B::None, ROUTER_TOTAL, NONE, &POLL),
    row("router.bytes_saturated", LEVEL, U::YesNo, B::None, &[N::AbsentFalse], ROUTER_ACC, &RATE),
    row("router.counter_reset", BEFORE, U::YesNo, B::None, &[N::NoComparison, N::Absent], NONE, &RESET),
];

pub(super) const SPEED: &[Row] = &[
    row("speed", K::Group, U::None, B::None, &[N::NoLine], INGEST_SPEED, &TEST),
    row("speed.iface", K::Key, U::Name, B::None, NEVER, INGEST_SPEED, &TEST),
    // The address of the config, also after a redirect or a failure.
    row("speed.url", K::Key, U::Text, B::None, NEVER, NONE, &TEST),
    row("speed.bytes", THIS_TEST, U::Bytes, B::Time("speed.secs"), NO_BYTES, SPEED_LOAD, &TEST),
    row("speed.secs", K::Probe, U::Seconds, B::None, NO_BYTES, SPEED_LOAD, &TEST),
    row("speed.mbps", K::Probe, U::MbitPerSecond, B::None, NO_BODY, INGEST_SPEED, &TEST),
    row("speed.mbps_all", K::Probe, U::MbitPerSecond, B::None, NO_BODY, NONE, &TEST),
    row("speed.warmup_excluded_s", K::Probe, U::Seconds, B::None, &[N::CauseIn("speed.err"), N::NothingThere], NONE, &TEST),
    row("speed.err", K::Probe, U::Word, B::None, &[N::NothingThere], INGEST_SPEED, &TEST),
    row("speed.tcp", K::Group, U::None, B::None, &[N::Absent, N::SignalSet], NONE, &TCP_INFO),
    row("speed.tcp.min_rtt_ms", K::Probe, U::Milliseconds, B::None, IN_TCP, NONE, &TCP_INFO),
    row("speed.tcp.rcv_rtt_ms", K::Probe, U::Milliseconds, B::None, &[N::NoGroup, N::NothingThere], NONE, &TCP_INFO),
    row("speed.tcp.out_of_order", THIS_TEST, U::Count, B::Field("speed.tcp.segments_in"), IN_TCP, NONE, &TCP_INFO),
    row("speed.tcp.segments_in", THIS_TEST, U::Count, B::None, IN_TCP, NONE, &TCP_INFO),
    row("speed.tcp.rcv_mss", K::Probe, U::Bytes, B::None, IN_TCP, NONE, &TCP_INFO),
    row("speed.tcp.pmtu", K::Probe, U::Bytes, B::None, IN_TCP, NONE, &TCP_INFO),
];
