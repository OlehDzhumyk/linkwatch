//! The events about the way to the internet: the network of a path, the router, the public address, a trace, a late
//! answer (`crates/lw-model/src/model/router_facts.rs`, `trace.rs`, `probe_detail.rs`, `target.rs`,
//! `crates/lw-model/src/public_addr.rs`), and the event `security`.

use super::{Base as B, FirstReader as F, Kind as K, NotRead as N, Unit as U, *};

/// The gateway, the SSID and the address of a path, each 5 s; the event comes after the rule is sure.
const NETWORK: Source = Source {
    scope: Scope::Path,
    period: Period::ChangeLook(5),
    reader: "lw-run: target_watch/task.rs",
    platforms: Platforms::Linux,
    time: TimeOf::Read,
};
/// The parts that one session learned. One event has all parts, also those that did not change.
const LEARNED: Source = Source {
    scope: Scope::Session,
    period: Period::Rule("when a part is new or changed"),
    reader: "lw-run: background.rs; wifi_tasks.rs",
    ..NETWORK
};
/// Only the DNS check has a reader on each platform.
const SECURITY: Source = Source {
    period: Period::Rule("each 5 s for the gateway and the DHCP server, with each DNS probe and with each own scan"),
    reader: "lw-security: lib.rs",
    platforms: Platforms::All,
    ..NETWORK
};
/// UPnP: linkwatch asks the router itself.
const ROUTER: Source = Source {
    scope: Scope::Router,
    period: Period::ChangeLook(3600),
    reader: "lw-run: observer.rs",
    platforms: Platforms::All,
    time: TimeOf::Read,
};
/// The router gives this number only in the answer to a search.
const SEARCH: Source = Source {
    period: Period::Rule("at the first poll of a run, and again after 3 failed polls in sequence"),
    reader: "lw-router: lib.rs, poll",
    ..ROUTER
};
/// Two sources; `source` names the one of the event. Each writes only a new or a changed address.
const PUBLIC: Source = Source {
    scope: Scope::Path,
    period: Period::Rule(
        "stun: each 300 s for each path, a change is asked for a second time at once; upnp: after each poll of the router \
         (router.interval_s), a change needs two equal answers in sequence",
    ),
    reader: "lw-run: public_addr_task.rs; observer.rs",
    ..ROUTER
};
/// The level `deep` only. The line is written at the end of the trace.
const TRACE: Source = Source {
    scope: Scope::Path,
    period: Period::Rule("level deep: after 3 bad ticks and each 3600 s, at most one in 300 s and 96 in a day for each path"),
    reader: "lw-run: trace_task.rs",
    platforms: Platforms::Linux,
    time: TimeOf::Read,
};
const PMTU: Source =
    Source { period: Period::Rule("level deep: 60 s after its start and at a link change, at most one in 300 s for each path"), ..TRACE };
/// The echo of a tick. The bound can hold the event back, so `tick` has the time.
const LATE: Source = Source {
    period: Period::OnEvent,
    reader: "lw-run: tick/late/keeper.rs",
    platforms: Platforms::All,
    time: TimeOf::ReadEventIn("event.late_reply.tick"),
    ..TRACE
};
const TTL: Source = Source {
    period: Period::Rule("at the first answer of a target, and after three equal values that differ"),
    platforms: Platforms::Linux,
    time: TimeOf::ReadEventIn("event.reply_ttl.tick"),
    ..LATE
};

/// A state that holds until the next event of the kind.
const HOLDS: Kind = K::Level(Hold::NextChange);
/// The first value that the session learned. A later change does not write it again.
const FIRST: Kind = K::Level(Hold::Run);
const THIS_TASK: Kind = K::Counter(Since::ThisTask);
const LEFT_OUT: Kind = K::Counter(Since::Other("the event late_reply or reply_ttl of the path before"));

const NEVER: &[NotRead] = &[N::Never];
const ABSENT: &[NotRead] = &[N::Absent];
const FALSE: &[NotRead] = &[N::AbsentFalse];
const ZERO: &[NotRead] = &[N::AbsentZero];
const NOT_HERE: &[NotRead] = &[N::NothingThere];
const NO_EVENT: &[NotRead] = &[N::NothingThere, N::NoLine];
/// The state of the reader says whether anybody listened or asked.
const NO_ASK: &[NotRead] = &[N::NothingThere, N::NoLine, N::ReaderState];
/// The value is in the event, or an older version wrote the line.
const NO_CAUSE: &[NotRead] = &[N::NothingThere, N::NoGroup];
/// A cancel before the first send leaves an empty list too.
const NO_SIZES: &[NotRead] = &[N::CauseIn("event.pmtu.error"), N::EmptyList];

const NONE: FirstReader = F::CollectedOnly;
const FINGERPRINT: FirstReader = F::Code("lw-session: lib.rs, merge_fingerprint");
const NOTICES: FirstReader = F::Code("lw-core: analyze/stages/context.rs, notices");
const WAN_KEYS: FirstReader = F::Code("lw-core: analyze/stages/shared_wan.rs, add_event_key");
const ENDING: FirstReader = F::Code("lw-session: acc.rs, take");

pub(super) const NETWORK_ROWS: &[Row] = &[
    row("event.network_change", K::Event, U::None, B::None, NO_EVENT, ENDING, &NETWORK),
    row("event.network_change.iface", K::Key, U::Name, B::None, NEVER, ENDING, &NETWORK),
    row("event.network_change.step", K::Event, U::Word, B::None, NEVER, NONE, &NETWORK),
    row("event.network_info", K::Event, U::None, B::None, NO_EVENT, FINGERPRINT, &LEARNED),
    row("event.network_info.fingerprint", K::Group, U::None, B::None, NEVER, FINGERPRINT, &LEARNED),
    row("event.network_info.fingerprint.gateway_ip", FIRST, U::Address, B::None, ABSENT, FINGERPRINT, &LEARNED),
    row("event.network_info.fingerprint.gateway_mac", FIRST, U::Address, B::None, ABSENT, FINGERPRINT, &LEARNED),
    row("event.network_info.fingerprint.subnet", FIRST, U::Address, B::None, ABSENT, FINGERPRINT, &LEARNED),
    row("event.network_info.fingerprint.bssids", K::List, U::Address, B::None, &[N::EmptyList], FINGERPRINT, &LEARNED),
    row("event.network_info.fingerprint.isp_hop", HOLDS, U::Address, B::None, ABSENT, FINGERPRINT, &LEARNED),
    row("event.security", K::Event, U::None, B::None, NO_EVENT, NOTICES, &SECURITY),
    row("event.security.detector", K::Event, U::Word, B::None, NEVER, NOTICES, &SECURITY),
    row("event.security.severity", K::Event, U::Word, B::None, NEVER, NOTICES, &SECURITY),
    row("event.security.iface", K::Key, U::Name, B::None, NEVER, NOTICES, &SECURITY),
    row("event.security.detail", K::Event, U::Text, B::None, NEVER, NOTICES, &SECURITY),
    row("event.public_addr", K::Event, U::None, B::None, NO_ASK, WAN_KEYS, &PUBLIC),
    // Empty with the source `upnp`: no path of the run has the router as its gateway now.
    row("event.public_addr.iface", K::Key, U::Name, B::None, &[N::Placeholder("")], WAN_KEYS, &PUBLIC),
    row("event.public_addr.source", K::Key, U::Word, B::None, NEVER, NONE, &PUBLIC),
    // The salt is one for the session: compare inside one session only.
    row("event.public_addr.hash", HOLDS, U::Hash, B::None, NEVER, WAN_KEYS, &PUBLIC),
    row("event.public_addr.class", HOLDS, U::Word, B::None, &[N::Placeholder("unknown")], WAN_KEYS, &PUBLIC),
];

pub(super) const ROUTER_ROWS: &[Row] = &[
    row("event.router_facts", K::Event, U::None, B::None, &[N::NoLine, N::ReaderState], NONE, &ROUTER),
    // Absent: no path of the run has the router as its gateway now, or the config has a host name.
    row("event.router_facts.iface", K::Key, U::Name, B::None, NOT_HERE, NONE, &ROUTER),
    row("event.router_facts.nat", HOLDS, U::YesNo, B::None, &[N::CauseIn("event.router_facts.no_value.nat")], NONE, &ROUTER),
    row("event.router_facts.connection", HOLDS, U::Word, B::None, &[N::CauseIn("event.router_facts.no_value.connection")], NONE, &ROUTER),
    // 0: the router never ends the connection.
    row(
        "event.router_facts.idle_disconnect_s",
        HOLDS,
        U::Seconds,
        B::None,
        &[N::CauseIn("event.router_facts.no_value.idle_disconnect_s")],
        NONE,
        &ROUTER,
    ),
    row("event.router_facts.port_rules", HOLDS, U::Count, B::None, &[N::CauseIn("event.router_facts.no_value.port_rules")], NONE, &ROUTER),
    row("event.router_facts.port_rules_at_least", HOLDS, U::YesNo, B::None, FALSE, NONE, &ROUTER),
    row(
        "event.router_facts.ipv6_firewall",
        HOLDS,
        U::YesNo,
        B::None,
        &[N::CauseIn("event.router_facts.no_value.ipv6_firewall")],
        NONE,
        &ROUTER,
    ),
    row(
        "event.router_facts.ipv6_pinholes",
        HOLDS,
        U::YesNo,
        B::None,
        &[N::CauseIn("event.router_facts.no_value.ipv6_pinholes")],
        NONE,
        &ROUTER,
    ),
    // A number that the router should raise at each restart. It is no count of restarts.
    row(
        "event.router_facts.restart_number",
        HOLDS,
        U::Number,
        B::None,
        &[N::CauseIn("event.router_facts.no_value.restart_number")],
        NONE,
        &SEARCH,
    ),
    // Not written: each value is in the event.
    row("event.router_facts.no_value", K::Group, U::None, B::None, NOT_HERE, NONE, &ROUTER),
    // Absent: the router gave the address (`event.public_addr` with the source `upnp`).
    row("event.router_facts.no_value.outside_addr", HOLDS, U::Word, B::None, NO_CAUSE, NONE, &ROUTER),
    row("event.router_facts.no_value.nat", HOLDS, U::Word, B::None, NO_CAUSE, NONE, &ROUTER),
    row("event.router_facts.no_value.connection", HOLDS, U::Word, B::None, NO_CAUSE, NONE, &ROUTER),
    row("event.router_facts.no_value.idle_disconnect_s", HOLDS, U::Word, B::None, NO_CAUSE, NONE, &ROUTER),
    row("event.router_facts.no_value.port_rules", HOLDS, U::Word, B::None, NO_CAUSE, NONE, &ROUTER),
    row("event.router_facts.no_value.ipv6_firewall", HOLDS, U::Word, B::None, NO_CAUSE, NONE, &ROUTER),
    row("event.router_facts.no_value.ipv6_pinholes", HOLDS, U::Word, B::None, NO_CAUSE, NONE, &ROUTER),
    row("event.router_facts.no_value.restart_number", HOLDS, U::Word, B::None, NO_CAUSE, NONE, &ROUTER),
];

pub(super) const PROBE_ROWS: &[Row] = &[
    // No line for a trace that had no place in the queue: `counters.host.trace_dropped`.
    row("event.path_trace", K::Event, U::None, B::None, NO_EVENT, NONE, &TRACE),
    row("event.path_trace.iface", K::Key, U::Name, B::None, NEVER, NONE, &TRACE),
    row("event.path_trace.trigger", K::Event, U::Word, B::None, NEVER, NONE, &TRACE),
    // Absent: the trigger is no `incident`.
    row("event.path_trace.onset", K::Event, U::Time, B::None, NOT_HERE, NONE, &TRACE),
    row("event.path_trace.state", K::Event, U::Word, B::None, NOT_HERE, NONE, &TRACE),
    row("event.path_trace.target", K::Key, U::Address, B::None, NEVER, NONE, &TRACE),
    row("event.path_trace.stop", K::Probe, U::Word, B::None, NEVER, NONE, &TRACE),
    row("event.path_trace.duration_ms", K::Probe, U::Milliseconds, B::None, NEVER, NONE, &TRACE),
    // Absent: no socket error.
    row("event.path_trace.error", K::Probe, U::Word, B::None, NOT_HERE, NONE, &TRACE),
    // Empty: a cancel before the first packet. An error at the first packet gives a hop with `sent` 1.
    row("event.path_trace.hops", K::List, U::None, B::None, &[N::EmptyList], NONE, &TRACE),
    row("event.path_trace.hops[].ttl", K::Key, U::Number, B::None, NEVER, NONE, &TRACE),
    row("event.path_trace.hops[].class", K::Probe, U::Word, B::None, NEVER, NONE, &TRACE),
    // Stored for the classes `isp_hop` and `public` only.
    row("event.path_trace.hops[].addr", K::Probe, U::Address, B::None, NOT_HERE, NONE, &TRACE),
    // It counts also the echo whose send failed: `event.path_trace.error` has the cause.
    row("event.path_trace.hops[].sent", THIS_TASK, U::Count, B::None, NEVER, NONE, &TRACE),
    row("event.path_trace.hops[].answered", THIS_TASK, U::Count, B::Field("event.path_trace.hops[].sent"), NEVER, NONE, &TRACE),
    // Absent: no answer.
    row("event.path_trace.hops[].kind", K::Probe, U::Word, B::None, NOT_HERE, NONE, &TRACE),
    row("event.path_trace.hops[].rtt_ms", K::Probe, U::Milliseconds, B::None, NOT_HERE, NONE, &TRACE),
    row("event.path_trace.hops[].other", K::Probe, U::YesNo, B::None, FALSE, NONE, &TRACE),
    row("event.pmtu", K::Event, U::None, B::None, NO_EVENT, NONE, &PMTU),
    row("event.pmtu.iface", K::Key, U::Name, B::None, NEVER, NONE, &PMTU),
    row("event.pmtu.trigger", K::Event, U::Word, B::None, NEVER, NONE, &PMTU),
    row("event.pmtu.target_role", K::Key, U::Word, B::None, NEVER, NONE, &PMTU),
    // Absent: no socket error.
    row("event.pmtu.error", K::Probe, U::Word, B::None, NOT_HERE, NONE, &PMTU),
    row("event.pmtu.sizes", K::List, U::None, B::None, NO_SIZES, NONE, &PMTU),
    row("event.pmtu.sizes[].size", K::Key, U::Bytes, B::None, NEVER, NONE, &PMTU),
    row("event.pmtu.sizes[].sent", THIS_TASK, U::Count, B::None, NEVER, NONE, &PMTU),
    row("event.pmtu.sizes[].answered", THIS_TASK, U::Count, B::Field("event.pmtu.sizes[].sent"), NEVER, NONE, &PMTU),
    row("event.pmtu.sizes[].local_emsgsize", K::Probe, U::YesNo, B::None, FALSE, NONE, &PMTU),
    // Absent: no router sent "fragmentation needed".
    row("event.pmtu.sizes[].frag_needed_mtu", K::Probe, U::Bytes, B::None, NOT_HERE, NONE, &PMTU),
    // No event: no answer in the 3 s after the limit, or nobody waited (`counters.echo_late_unwatched`).
    row("event.late_reply", K::Event, U::None, B::None, NO_EVENT, NONE, &LATE),
    row("event.late_reply.iface", K::Key, U::Name, B::None, NEVER, NONE, &LATE),
    row("event.late_reply.probe", K::Key, U::Word, B::None, NEVER, NONE, &LATE),
    row("event.late_reply.index", K::Key, U::Number, B::None, NEVER, NONE, &LATE),
    row("event.late_reply.tick", K::Event, U::Time, B::None, NEVER, NONE, &LATE),
    row("event.late_reply.rtt_ms", K::Probe, U::Milliseconds, B::None, NEVER, NONE, &LATE),
    row("event.late_reply.left_out", LEFT_OUT, U::Count, B::None, ZERO, NONE, &LATE),
    row("event.reply_ttl", K::Event, U::None, B::None, NO_ASK, NONE, &TTL),
    row("event.reply_ttl.iface", K::Key, U::Name, B::None, NEVER, NONE, &TTL),
    row("event.reply_ttl.probe", K::Key, U::Word, B::None, NEVER, NONE, &TTL),
    row("event.reply_ttl.index", K::Key, U::Number, B::None, NEVER, NONE, &TTL),
    row("event.reply_ttl.tick", K::Event, U::Time, B::None, NEVER, NONE, &TTL),
    row("event.reply_ttl.ttl", HOLDS, U::Number, B::None, NEVER, NONE, &TTL),
    // Absent: the first one of this run for the target, or its address changed.
    row("event.reply_ttl.before", K::Event, U::Number, B::None, NOT_HERE, NONE, &TTL),
    row("event.reply_ttl.left_out", LEFT_OUT, U::Count, B::None, ZERO, NONE, &TTL),
];
