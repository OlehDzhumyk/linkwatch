//! The record `sample`: one path in one tick (`Sample` of `crates/lw-model/src/model.rs`; its probes in
//! `model/probe.rs`, its IPv6 part in `model/ipv6_fields.rs`).
//!
//! `line.ts` is the time when the line was written; the time of all values of a line is `sample.t`, the start of the tick.

use super::{Base as B, FirstReader as F, Kind as K, NotRead as N, Unit as U, *};

/// The values that linkwatch makes for each tick.
const TICK: Source = Source {
    scope: Scope::Path,
    period: Period::Config("intervals.probe_ms"),
    reader: "lw-run: tick/echo4.rs, probe_v4",
    platforms: Platforms::All,
    time: TimeOf::ReadEventIn("sample.t"),
};
const STAMP: Source = Source { reader: "lw-run: tick/paths.rs, stamp", ..TICK };
const CLASSIFIED: Source = Source { reader: "lw-core: classify.rs, instant_state", ..TICK };
const STATE6: Source = Source { reader: "lw-run: tick/ipv6.rs, state6", ..TICK };
const LINK: Source = Source { reader: "lw-sense: link/sys.rs, read_with", platforms: Platforms::Linux, ..TICK };
const TRAFFIC: Source = Source { reader: "lw-sense: counters.rs, since", platforms: Platforms::Linux, ..TICK };
const SCANS: Source = Source { reader: "lw-run: scan_watch.rs", platforms: Platforms::Linux, ..TICK };
/// The value of the last read of the Wi-Fi station, not of this tick.
const LAST_WIFI: Source = Source { reader: "lw-run: tick.rs, update_live_path", platforms: Platforms::Linux, time: TimeOf::Read, ..TICK };
const ECHO: Source = Source { reader: "lw-sense: probe/icmp.rs", ..TICK };
const ECHO6: Source = Source { reader: "lw-sense: probe/icmp6.rs", ..TICK };
const TCP: Source = Source { period: Period::Config("intervals.tcp_s"), reader: "lw-sense: probe/tcp.rs", ..TICK };
const TCP6: Source = Source { reader: "lw-sense: probe/tcp6.rs", ..TCP };
const DNS: Source = Source { period: Period::Config("intervals.dns_s"), reader: "lw-sense: probe/dns.rs", ..TICK };
const DNS6: Source = Source { reader: "lw-sense: probe/dns6.rs", ..DNS };

const STATE: Kind = K::Level(Hold::NextRead);
/// It is true for the tick of the line, not for the time after it.
const THIS_TICK: Kind = K::Level(Hold::PeriodBefore);
/// The kernel counts from the time when it made the interface.
const IFACE_TOTAL: Kind = K::Counter(Since::InterfaceStart);
const CHANGE: Kind = K::Counter(Since::ReadBefore);
const BETWEEN: Base = B::NotStored("the time from sample.t of the line before to sample.t of this one");

const NEVER: &[NotRead] = &[N::Never];
/// A value that is there when its group is there.
const IN_PROBE: &[NotRead] = &[N::NoGroup];
const IN_LINK: &[NotRead] = &[N::NoGroup];
/// Linux writes false or 0 for a file that it could not read, and `present` is false when the look itself failed.
const LINK_FALSE: &[NotRead] = &[N::NoGroup, N::ZeroWritten];
/// No address is an answer; a failed read of the address looks the same.
const LINK_ADDRESS: &[NotRead] = &[N::NoGroup, N::NothingThere, N::Absent];
/// As `LINK_ADDRESS`. An address without a netmask gives 32.
const LINK_PREFIX: &[NotRead] = &[N::NoGroup, N::NothingThere, N::Absent, N::Placeholder("32")];
/// As `LINK_ADDRESS`. IPv6 can be off in the config too, and a platform can lack the IPv6 part.
const LINK_IPV6: &[NotRead] = &[N::NoGroup, N::NothingThere, N::Absent, N::SignalSet];
/// No gateway or no usable link, or the probe did not leave the host (`tick/local_error.rs`).
const NO_ECHO: &[NotRead] = &[N::NothingThere, N::Absent];
/// As `NO_ECHO`. The hop can also be not known (`background.rs` looks for it).
const NO_HOP: &[NotRead] = &[N::NothingThere, N::Absent, N::SignalSet];
/// `of` counts the probes that left the host: 0 of 0 is "not measured".
const SENT: &[NotRead] = &[N::ZeroWritten];
/// Only some ticks have the probe. A probe that did not leave the host leaves it out too, and so does a gateway that did
/// not answer its first queries: it may have no DNS (`tick/dns_slot.rs`, `record`).
const NOT_IN_TICK: &[NotRead] = &[N::NotDue, N::NothingThere, N::Absent, N::SignalSet];
/// As `NOT_IN_TICK`: no target in the config, or no link.
const NO_TCP: &[NotRead] = &[N::NotDue, N::NothingThere, N::Absent];
const NOT_MEASURED6: &[NotRead] = &[N::NothingThere, N::Absent];
const NOT_IN_TICK6: &[NotRead] = &[N::NotDue, N::NothingThere, N::Absent];
/// No error: the probe has an answer.
const NO_ERROR: &[NotRead] = &[N::NoGroup, N::NothingThere];
const NO_ANSWER: &[NotRead] = &[N::NoGroup, N::NothingThere];
/// Not measured, and never "0 ms".
const HOST_PART: &[NotRead] = &[N::NoGroup, N::Absent, N::SignalSet];
/// No DNS probe has it.
const NO_DNS_PART: &[NotRead] = &[N::NothingThere];
const NO_DNS_REFUSAL: &[NotRead] = &[N::NothingThere];
/// Nobody refused in the time limit, or not read.
const REFUSED: &[NotRead] = &[N::NoGroup, N::NothingThere, N::ReaderState];
/// Only the query of `dns` stores the server that it asked.
const NO_SERVER: &[NotRead] = &[N::NothingThere];

const INGEST: FirstReader = F::Code("lw-core: analyze/ingest.rs, sample");
const CLASSIFY: FirstReader = F::Code("lw-core: classify.rs, instant_state");
const NONE: FirstReader = F::CollectedOnly;

pub(super) const ROWS: &[Row] = &[
    row("sample", K::Group, U::None, B::None, &[N::NoLine], INGEST, &TICK),
    row("sample.iface", K::Key, U::Name, B::None, NEVER, INGEST, &TICK),
    row("sample.role", K::Key, U::Word, B::None, NEVER, INGEST, &TICK),
    row("sample.t", K::Event, U::Time, B::None, NEVER, F::Code("lw-model: model/record.rs, sample_time"), &TICK),
    row("sample.state", STATE, U::Word, B::None, NEVER, INGEST, &CLASSIFIED),
    // The link of the interface.
    row("sample.link", K::Group, U::None, B::None, &[N::Null, N::SignalSet], CLASSIFY, &LINK),
    row("sample.link.present", STATE, U::YesNo, B::None, LINK_FALSE, CLASSIFY, &LINK),
    row("sample.link.up", STATE, U::YesNo, B::None, LINK_FALSE, CLASSIFY, &LINK),
    row("sample.link.carrier", STATE, U::YesNo, B::None, LINK_FALSE, CLASSIFY, &LINK),
    row("sample.link.ipv4", STATE, U::Address, B::None, LINK_ADDRESS, CLASSIFY, &LINK),
    row("sample.link.prefix_len", STATE, U::PrefixBits, B::None, LINK_PREFIX, F::Code("lw-core: classify/shared_answer.rs"), &LINK),
    row("sample.link.gateway", STATE, U::Address, B::None, LINK_ADDRESS, CLASSIFY, &LINK),
    row("sample.link.rx_bytes", IFACE_TOTAL, U::Bytes, B::None, LINK_FALSE, NONE, &LINK),
    row("sample.link.tx_bytes", IFACE_TOTAL, U::Bytes, B::None, LINK_FALSE, NONE, &LINK),
    row("sample.link.ipv6", STATE, U::Address, B::None, LINK_IPV6, NONE, &LINK),
    row("sample.link.gateway6", STATE, U::Address, B::None, LINK_IPV6, NONE, &LINK),
    row("sample.link.ipv6_dad_failed", STATE, U::YesNo, B::None, &[N::NoGroup, N::AbsentFalse, N::SignalSet], NONE, &LINK),
    // The traffic and our own work in the tick.
    row(
        "sample.rx_delta",
        CHANGE,
        U::Bytes,
        BETWEEN,
        &[N::ZeroWritten, N::Null, N::SignalSet],
        F::Code("lw-core: analyze/ingest/record.rs, tick_bytes"),
        &TRAFFIC,
    ),
    row(
        "sample.tx_delta",
        CHANGE,
        U::Bytes,
        BETWEEN,
        &[N::ZeroWritten, N::Null, N::SignalSet],
        F::Code("lw-core: analyze/ingest/record.rs, tick_bytes"),
        &TRAFFIC,
    ),
    row(
        "sample.pkt_delta",
        CHANGE,
        U::Count,
        BETWEEN,
        &[N::Absent, N::NoComparison],
        F::Code("lw-core: analyze/ingest/record.rs, is_heavy"),
        &TRAFFIC,
    ),
    row(
        "sample.speedtest_active",
        THIS_TICK,
        U::YesNo,
        B::None,
        &[N::OldValue("before task 0354: true on every interface during a test on one")],
        INGEST,
        &STAMP,
    ),
    row("sample.overrun", THIS_TICK, U::YesNo, B::None, &[N::AbsentFalse], F::Code("lw-core: classify/late.rs"), &STAMP),
    row("sample.scan_active", THIS_TICK, U::YesNo, B::None, &[N::AbsentFalse], F::Code("lw-core: classify/scan_tail.rs"), &STAMP),
    row("sample.scan_external", THIS_TICK, U::YesNo, B::None, &[N::Absent, N::NothingThere, N::SignalSet], NONE, &SCANS),
    row("sample.freq_mhz", STATE, U::Mhz, B::None, &[N::Absent, N::NothingThere, N::SignalSet], INGEST, &LAST_WIFI),
    // The gateway.
    row("sample.gw", K::Group, U::None, B::None, NO_ECHO, CLASSIFY, &ECHO),
    row("sample.gw.ok", K::Probe, U::YesNo, B::None, IN_PROBE, CLASSIFY, &ECHO),
    row(
        "sample.gw.rtt_ms",
        K::Probe,
        U::Milliseconds,
        B::None,
        &[N::NoGroup, N::CauseIn("sample.gw.err")],
        F::Code("lw-core: classify/loss_window.rs"),
        &ECHO,
    ),
    row("sample.gw.err", K::Probe, U::Word, B::None, NO_ERROR, NONE, &ECHO),
    row("sample.gw.host_ms", K::Probe, U::Milliseconds, B::Field("sample.gw.rtt_ms"), HOST_PART, NONE, &ECHO),
    row("sample.gw.server", K::Key, U::Address, B::None, NO_SERVER, NONE, &ECHO),
    row("sample.gw.refused", K::Group, U::None, B::None, REFUSED, NONE, &ECHO),
    row("sample.gw.refused.by", K::Probe, U::Word, B::None, &[N::NoGroup], NONE, &ECHO),
    row("sample.gw.refused.icmp_type", K::Probe, U::Number, B::None, &[N::NoGroup], NONE, &ECHO),
    row("sample.gw.refused.code", K::Probe, U::Number, B::None, &[N::NoGroup], NONE, &ECHO),
    // The first hop of the provider.
    row("sample.isp", K::Group, U::None, B::None, NO_HOP, CLASSIFY, &ECHO),
    row("sample.isp.ok", K::Probe, U::YesNo, B::None, IN_PROBE, CLASSIFY, &ECHO),
    row("sample.isp.rtt_ms", K::Probe, U::Milliseconds, B::None, &[N::NoGroup, N::CauseIn("sample.isp.err")], NONE, &ECHO),
    row("sample.isp.err", K::Probe, U::Word, B::None, NO_ERROR, NONE, &ECHO),
    row("sample.isp.host_ms", K::Probe, U::Milliseconds, B::Field("sample.isp.rtt_ms"), HOST_PART, NONE, &ECHO),
    row("sample.isp.server", K::Key, U::Address, B::None, NO_SERVER, NONE, &ECHO),
    row("sample.isp.refused", K::Group, U::None, B::None, REFUSED, NONE, &ECHO),
    row("sample.isp.refused.by", K::Probe, U::Word, B::None, &[N::NoGroup], NONE, &ECHO),
    row("sample.isp.refused.icmp_type", K::Probe, U::Number, B::None, &[N::NoGroup], NONE, &ECHO),
    row("sample.isp.refused.code", K::Probe, U::Number, B::None, &[N::NoGroup], NONE, &ECHO),
    // The internet targets.
    row("sample.net", K::Group, U::None, B::None, NEVER, CLASSIFY, &ECHO),
    row("sample.net.ok", K::Probe, U::Count, B::Field("sample.net.of"), SENT, CLASSIFY, &ECHO),
    row("sample.net.of", K::Probe, U::Count, B::None, SENT, CLASSIFY, &ECHO),
    row("sample.net.rtt_ms", K::Probe, U::Milliseconds, B::None, &[N::NothingThere], F::Code("lw-core: classify/loss_window.rs"), &ECHO),
    row("sample.net.host_ms", K::Probe, U::Milliseconds, B::Field("sample.net.rtt_ms"), &[N::Absent, N::SignalSet], NONE, &ECHO),
    row("sample.tcp", K::Group, U::None, B::None, NO_TCP, CLASSIFY, &TCP),
    row("sample.tcp.ok", K::Probe, U::Count, B::Field("sample.tcp.of"), IN_PROBE, CLASSIFY, &TCP),
    row("sample.tcp.of", K::Probe, U::Count, B::None, IN_PROBE, CLASSIFY, &TCP),
    row("sample.tcp.rtt_ms", K::Probe, U::Milliseconds, B::None, NO_ANSWER, NONE, &TCP),
    row("sample.tcp.host_ms", K::Probe, U::Milliseconds, B::Field("sample.tcp.rtt_ms"), HOST_PART, NONE, &TCP),
    // DNS.
    row("sample.dns", K::Group, U::None, B::None, NOT_IN_TICK, F::Code("lw-core: classify/dns.rs"), &DNS),
    row("sample.dns.ok", K::Probe, U::YesNo, B::None, IN_PROBE, F::Code("lw-core: classify/dns.rs"), &DNS),
    row("sample.dns.rtt_ms", K::Probe, U::Milliseconds, B::None, &[N::NoGroup, N::CauseIn("sample.dns.err")], NONE, &DNS),
    row("sample.dns.err", K::Probe, U::Word, B::None, NO_ERROR, NONE, &DNS),
    row("sample.dns.host_ms", K::Probe, U::Milliseconds, B::Field("sample.dns.rtt_ms"), NO_DNS_PART, NONE, &DNS),
    row("sample.dns.server", K::Key, U::Address, B::None, IN_PROBE, F::Code("lw-core: analyze/ingest/record.rs, record_dns"), &DNS),
    row("sample.dns.refused", K::Group, U::None, B::None, NO_DNS_REFUSAL, NONE, &DNS),
    row("sample.dns.refused.by", K::Probe, U::Word, B::None, &[N::NoGroup], NONE, &DNS),
    row("sample.dns.refused.icmp_type", K::Probe, U::Number, B::None, &[N::NoGroup], NONE, &DNS),
    row("sample.dns.refused.code", K::Probe, U::Number, B::None, &[N::NoGroup], NONE, &DNS),
    row("sample.dns_class", K::Probe, U::Word, B::None, NOT_IN_TICK, F::Code("lw-core: classify/dns.rs"), &DNS),
    row("sample.dns_answer", K::Probe, U::Word, B::None, NOT_IN_TICK, F::Code("lw-core: analyze/stages/dns_tally.rs"), &DNS),
    row("sample.dns_used", K::Probe, U::YesNo, B::None, NOT_IN_TICK, F::Code("lw-core: classify/dns.rs"), &DNS),
    // IPv6: collected only (ADR 0012).
    row("sample.gw6", K::Group, U::None, B::None, NOT_MEASURED6, NONE, &ECHO6),
    row("sample.gw6.ok", K::Probe, U::YesNo, B::None, IN_PROBE, NONE, &ECHO6),
    row("sample.gw6.rtt_ms", K::Probe, U::Milliseconds, B::None, &[N::NoGroup, N::CauseIn("sample.gw6.err")], NONE, &ECHO6),
    row("sample.gw6.err", K::Probe, U::Word, B::None, NO_ERROR, NONE, &ECHO6),
    row("sample.gw6.host_ms", K::Probe, U::Milliseconds, B::Field("sample.gw6.rtt_ms"), HOST_PART, NONE, &ECHO6),
    row("sample.gw6.server", K::Key, U::Address, B::None, NO_SERVER, NONE, &ECHO6),
    row("sample.gw6.refused", K::Group, U::None, B::None, REFUSED, NONE, &ECHO6),
    row("sample.gw6.refused.by", K::Probe, U::Word, B::None, &[N::NoGroup], NONE, &ECHO6),
    row("sample.gw6.refused.icmp_type", K::Probe, U::Number, B::None, &[N::NoGroup], NONE, &ECHO6),
    row("sample.gw6.refused.code", K::Probe, U::Number, B::None, &[N::NoGroup], NONE, &ECHO6),
    row("sample.net6", K::Group, U::None, B::None, NOT_MEASURED6, NONE, &ECHO6),
    row("sample.net6.ok", K::Probe, U::Count, B::Field("sample.net6.of"), IN_PROBE, NONE, &ECHO6),
    row("sample.net6.of", K::Probe, U::Count, B::None, IN_PROBE, NONE, &ECHO6),
    row("sample.net6.rtt_ms", K::Probe, U::Milliseconds, B::None, NO_ANSWER, NONE, &ECHO6),
    row("sample.net6.host_ms", K::Probe, U::Milliseconds, B::Field("sample.net6.rtt_ms"), HOST_PART, NONE, &ECHO6),
    row("sample.tcp6", K::Group, U::None, B::None, NOT_IN_TICK6, NONE, &TCP6),
    row("sample.tcp6.ok", K::Probe, U::Count, B::Field("sample.tcp6.of"), IN_PROBE, NONE, &TCP6),
    row("sample.tcp6.of", K::Probe, U::Count, B::None, IN_PROBE, NONE, &TCP6),
    row("sample.tcp6.rtt_ms", K::Probe, U::Milliseconds, B::None, NO_ANSWER, NONE, &TCP6),
    row("sample.tcp6.host_ms", K::Probe, U::Milliseconds, B::Field("sample.tcp6.rtt_ms"), HOST_PART, NONE, &TCP6),
    row("sample.dns6", K::Group, U::None, B::None, NOT_IN_TICK6, NONE, &DNS6),
    row("sample.dns6.ok", K::Probe, U::YesNo, B::None, IN_PROBE, NONE, &DNS6),
    row("sample.dns6.rtt_ms", K::Probe, U::Milliseconds, B::None, &[N::NoGroup, N::CauseIn("sample.dns6.err")], NONE, &DNS6),
    row("sample.dns6.err", K::Probe, U::Word, B::None, NO_ERROR, NONE, &DNS6),
    row("sample.dns6.host_ms", K::Probe, U::Milliseconds, B::Field("sample.dns6.rtt_ms"), NO_DNS_PART, NONE, &DNS6),
    row("sample.dns6.server", K::Key, U::Address, B::None, NO_SERVER, NONE, &DNS6),
    row("sample.dns6.refused", K::Group, U::None, B::None, NO_DNS_REFUSAL, NONE, &DNS6),
    row("sample.dns6.refused.by", K::Probe, U::Word, B::None, &[N::NoGroup], NONE, &DNS6),
    row("sample.dns6.refused.icmp_type", K::Probe, U::Number, B::None, &[N::NoGroup], NONE, &DNS6),
    row("sample.dns6.refused.code", K::Probe, U::Number, B::None, &[N::NoGroup], NONE, &DNS6),
    row("sample.dns6_class", K::Probe, U::Word, B::None, NOT_IN_TICK6, NONE, &DNS6),
    row("sample.state6", STATE, U::Word, B::None, NOT_MEASURED6, NONE, &STATE6),
];
