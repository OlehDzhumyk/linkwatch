//! The events of a link, of its Wi-Fi and of the kernel (`crates/lw-model/src/model/event_kind.rs`, `lease.rs`,
//! `radio_notice.rs`, `rtnl_event.rs`, `sentinels.rs`, `log_fact.rs`, `crates/lw-model/src/manager_event.rs`).
//!
//! Three times are different here: a listener writes at the time when it heard of the change ([`TimeOf::Heard`]), a
//! poll later ([`TimeOf::Read`]), and a file or a journal has the time of the event in a field
//! ([`TimeOf::ReadEventIn`]).

use super::{Base as B, FirstReader as F, Kind as K, NotRead as N, Unit as U, *};

const LINK: Source = Source {
    scope: Scope::Path,
    period: Period::Config("intervals.probe_ms"),
    reader: "lw-run: tick/links.rs, read; hot_add.rs",
    platforms: Platforms::Linux,
    time: TimeOf::Read,
};
/// A poll sees the change later, a listener at once. `not_before` tells the two apart.
const STATION: Source = Source {
    period: Period::Rule("each intervals.wifi_s by the poll, or when the listener hears it"),
    reader: "lw-sense: wifi/station.rs",
    ..LINK
};
const ROAM: Source = Source { time: TimeOf::ReadEventIn("event.roam.not_before"), ..STATION };
const RECONNECT: Source = Source { time: TimeOf::ReadEventIn("event.reconnect.not_before"), ..STATION };
const CHANNEL: Source = Source { time: TimeOf::ReadEventIn("event.channel_change.not_before"), ..STATION };
/// What a listener hears.
const MLME: Source = Source { period: Period::OnEvent, reader: "lw-run: wifi_tasks/events.rs", time: TimeOf::Heard, ..LINK };
const RTNL: Source = Source { reader: "lw-run: rtnl_task.rs; lw-sense: rtnl_events.rs", ..MLME };
const UEVENT: Source = Source { scope: Scope::Host, reader: "lw-sense: sentinels/listener.rs", ..MLME };
const MANAGER: Source = Source { reader: "lw-run: managers_task.rs", ..MLME };
const JOURNAL: Source =
    Source { scope: Scope::Host, reader: "lw-sense: journal/facts.rs", time: TimeOf::ReadEventIn("event.log_fact.at"), ..MLME };
/// `lease.start` has the time of a new lease only. For `not_seen` and for another change the line time is all there is.
const LEASE: Source = Source {
    period: Period::ChangeLook(10),
    reader: "lw-sense: lease/watch.rs",
    time: TimeOf::ReadEventIn("event.dhcp_lease.lease.start"),
    ..LINK
};

/// A state that holds until the next event of the kind.
const HOLDS: Kind = K::Level(Hold::NextChange);
/// The kernel counts from the time when it made the interface.
const IFACE_TOTAL: Kind = K::Counter(Since::InterfaceStart);
/// Messages that one gap left out.
const LOST: Kind = K::Counter(Since::ThisTask);

const NEVER: &[NotRead] = &[N::Never];
const ABSENT: &[NotRead] = &[N::Absent];
const FALSE: &[NotRead] = &[N::AbsentFalse];
/// Linux writes false or 0 for a file that it could not read, and `present` is false when the look itself failed.
const LINK_FALSE: &[NotRead] = &[N::ZeroWritten];
/// No address is an answer; a failed read of the address looks the same.
const LINK_ADDRESS: &[NotRead] = &[N::NothingThere, N::Absent];
/// As `LINK_ADDRESS`. An address without a netmask gives 32.
const LINK_PREFIX: &[NotRead] = &[N::NothingThere, N::Absent, N::Placeholder("32")];
/// As `LINK_ADDRESS`. A platform can lack the IPv6 part.
const LINK_IPV6: &[NotRead] = &[N::NothingThere, N::Absent, N::SignalSet];
const LINK_DAD: &[NotRead] = &[N::AbsentFalse, N::SignalSet];
/// It did not happen, or the set of the platform does not have the signal.
const NO_SIGNAL: &[NotRead] = &[N::NothingThere, N::NoLine, N::SignalSet];
/// Between two polls nobody looks: the listener can be off.
const NO_CHANGE: &[NotRead] = &[N::NothingThere, N::NoLine, N::ReaderState];
const NO_CHANNEL_CHANGE: &[NotRead] = &[N::NothingThere, N::NoLine, N::ReaderState, N::SignalSet];
/// A listener: `gap` says that messages are missing, `reader_state` that the group is not open.
const NO_NOTICE: &[NotRead] = &[N::NothingThere, N::NoLine, N::ReaderState, N::LostMark];
const NO_DISCONNECT: &[NotRead] = &[N::NothingThere, N::NoLine, N::ReaderState, N::LostMark, N::SignalSet];
/// A listener with its own `gap` and `not_seen`.
const NO_MESSAGE: &[NotRead] = &[N::NothingThere, N::NoLine, N::LostMark];
const NO_LINK_MESSAGE: &[NotRead] = &[N::NothingThere, N::NoLine, N::LostMark, N::SignalSet];
/// The field belongs to another kind of the event.
const OTHER_KIND: &[NotRead] = &[N::NothingThere];
/// As `OTHER_KIND`, and for its own kind the source did not give it.
const GIVEN: &[NotRead] = &[N::NothingThere, N::Absent];
const NOT_SEEN: &[NotRead] = &[N::CauseIn("event.dhcp_lease.not_seen")];
/// The file does not state it.
const IN_LEASE: &[NotRead] = &[N::Absent, N::NoGroup];
/// The address is stored for the role `public` only.
const PUBLIC_ONLY: &[NotRead] = &[N::NothingThere];

const NONE: FirstReader = F::CollectedOnly;
const FACTS: FirstReader = F::Code("lw-core: analyze/stages/facts.rs");
const CONTEXT: FirstReader = F::Code("lw-core: analyze/stages/context.rs");
const INGEST: FirstReader = F::Code("lw-core: analyze/ingest.rs");
const SPAN: FirstReader = F::Code("lw-core: analyze/stages/windows.rs, span_in_window");
const WAN_KEYS: FirstReader = F::Code("lw-core: analyze/stages/shared_wan.rs, add_event_key");

pub(super) const LINK_ROWS: &[Row] = &[
    row("event.link_change", K::Event, U::None, B::None, NO_SIGNAL, FACTS, &LINK),
    row("event.link_change.iface", K::Key, U::Name, B::None, NEVER, FACTS, &LINK),
    row("event.link_change.from", K::Group, U::None, B::None, NEVER, FACTS, &LINK),
    row("event.link_change.from.present", K::Event, U::YesNo, B::None, LINK_FALSE, NONE, &LINK),
    row("event.link_change.from.up", K::Event, U::YesNo, B::None, LINK_FALSE, NONE, &LINK),
    row("event.link_change.from.carrier", K::Event, U::YesNo, B::None, LINK_FALSE, FACTS, &LINK),
    row("event.link_change.from.ipv4", K::Event, U::Address, B::None, LINK_ADDRESS, CONTEXT, &LINK),
    row("event.link_change.from.prefix_len", K::Event, U::PrefixBits, B::None, LINK_PREFIX, NONE, &LINK),
    row("event.link_change.from.gateway", K::Event, U::Address, B::None, LINK_ADDRESS, NONE, &LINK),
    row("event.link_change.from.rx_bytes", IFACE_TOTAL, U::Bytes, B::None, LINK_FALSE, NONE, &LINK),
    row("event.link_change.from.tx_bytes", IFACE_TOTAL, U::Bytes, B::None, LINK_FALSE, NONE, &LINK),
    row("event.link_change.from.ipv6", K::Event, U::Address, B::None, LINK_IPV6, NONE, &LINK),
    row("event.link_change.from.gateway6", K::Event, U::Address, B::None, LINK_IPV6, NONE, &LINK),
    row("event.link_change.from.ipv6_dad_failed", K::Event, U::YesNo, B::None, LINK_DAD, NONE, &LINK),
    row("event.link_change.to", K::Group, U::None, B::None, NEVER, FACTS, &LINK),
    row("event.link_change.to.present", HOLDS, U::YesNo, B::None, LINK_FALSE, NONE, &LINK),
    row("event.link_change.to.up", HOLDS, U::YesNo, B::None, LINK_FALSE, NONE, &LINK),
    row("event.link_change.to.carrier", HOLDS, U::YesNo, B::None, LINK_FALSE, FACTS, &LINK),
    row("event.link_change.to.ipv4", HOLDS, U::Address, B::None, LINK_ADDRESS, CONTEXT, &LINK),
    row("event.link_change.to.prefix_len", HOLDS, U::PrefixBits, B::None, LINK_PREFIX, NONE, &LINK),
    row("event.link_change.to.gateway", HOLDS, U::Address, B::None, LINK_ADDRESS, NONE, &LINK),
    row("event.link_change.to.rx_bytes", IFACE_TOTAL, U::Bytes, B::None, LINK_FALSE, NONE, &LINK),
    row("event.link_change.to.tx_bytes", IFACE_TOTAL, U::Bytes, B::None, LINK_FALSE, NONE, &LINK),
    // `lw-run: tick/links.rs, link_key` does not compare the three IPv6 fields: a change of them alone writes no event.
    row("event.link_change.to.ipv6", K::Event, U::Address, B::None, LINK_IPV6, NONE, &LINK),
    row("event.link_change.to.gateway6", K::Event, U::Address, B::None, LINK_IPV6, NONE, &LINK),
    row("event.link_change.to.ipv6_dad_failed", K::Event, U::YesNo, B::None, LINK_DAD, NONE, &LINK),
    row("event.dhcp_lease", K::Event, U::None, B::None, NO_SIGNAL, NONE, &LEASE),
    row("event.dhcp_lease.iface", K::Key, U::Name, B::None, NEVER, NONE, &LEASE),
    row("event.dhcp_lease.lease", K::Group, U::None, B::None, NOT_SEEN, NONE, &LEASE),
    // `lease/watch.rs, differences` compares the addresses of the server and of the DNS servers, and the own address (not
    // stored). A change of the source, of a role or of a time alone writes no event.
    row("event.dhcp_lease.lease.source", K::Event, U::Word, B::None, &[N::NoGroup], NONE, &LEASE),
    row("event.dhcp_lease.lease.server", K::Group, U::None, B::None, IN_LEASE, NONE, &LEASE),
    row("event.dhcp_lease.lease.server.role", K::Event, U::Word, B::None, &[N::NoGroup], NONE, &LEASE),
    row("event.dhcp_lease.lease.server.addr", HOLDS, U::Address, B::None, PUBLIC_ONLY, NONE, &LEASE),
    row("event.dhcp_lease.lease.dns", K::List, U::None, B::None, &[N::EmptyList, N::NoGroup], NONE, &LEASE),
    row("event.dhcp_lease.lease.dns[].role", K::Event, U::Word, B::None, NEVER, NONE, &LEASE),
    row("event.dhcp_lease.lease.dns[].addr", HOLDS, U::Address, B::None, PUBLIC_ONLY, NONE, &LEASE),
    // The time that the file states, else the time of its last write.
    row("event.dhcp_lease.lease.start", K::Event, U::Time, B::None, &[N::NoGroup], NONE, &LEASE),
    // Seconds from `start`. A change of these times alone writes no event.
    row("event.dhcp_lease.lease.lease_s", K::Event, U::Seconds, B::None, IN_LEASE, NONE, &LEASE),
    row("event.dhcp_lease.lease.renew_s", K::Event, U::Seconds, B::None, IN_LEASE, NONE, &LEASE),
    row("event.dhcp_lease.lease.rebind_s", K::Event, U::Seconds, B::None, IN_LEASE, NONE, &LEASE),
    // Not written: the first read, or seen again as before.
    row("event.dhcp_lease.changed", K::List, U::Word, B::None, &[N::NothingThere], NONE, &LEASE),
    row("event.dhcp_lease.prev_server", K::Group, U::None, B::None, GIVEN, NONE, &LEASE),
    row("event.dhcp_lease.prev_server.role", K::Event, U::Word, B::None, &[N::NoGroup], NONE, &LEASE),
    row("event.dhcp_lease.prev_server.addr", K::Event, U::Address, B::None, PUBLIC_ONLY, NONE, &LEASE),
    // Absent: the lease was seen.
    row("event.dhcp_lease.not_seen", HOLDS, U::Word, B::None, &[N::NothingThere], NONE, &LEASE),
];

pub(super) const WIFI_ROWS: &[Row] = &[
    row("event.roam", K::Event, U::None, B::None, NO_CHANGE, INGEST, &ROAM),
    row("event.roam.iface", K::Key, U::Name, B::None, NEVER, INGEST, &ROAM),
    row("event.roam.from_bssid", K::Event, U::Address, B::None, ABSENT, CONTEXT, &ROAM),
    row("event.roam.to_bssid", K::Event, U::Address, B::None, ABSENT, CONTEXT, &ROAM),
    // Absent: at the event time (a listener heard it).
    row("event.roam.not_before", K::Event, U::Time, B::None, &[N::NothingThere], SPAN, &ROAM),
    row("event.reconnect", K::Event, U::None, B::None, NO_CHANGE, INGEST, &RECONNECT),
    row("event.reconnect.iface", K::Key, U::Name, B::None, NEVER, INGEST, &RECONNECT),
    // Without the address nobody can say "the same AP": no event.
    row("event.reconnect.bssid", K::Event, U::Address, B::None, NEVER, NONE, &RECONNECT),
    row("event.reconnect.not_before", K::Event, U::Time, B::None, &[N::NothingThere], SPAN, &RECONNECT),
    row("event.channel_change", K::Event, U::None, B::None, NO_CHANNEL_CHANGE, FACTS, &CHANNEL),
    row("event.channel_change.iface", K::Key, U::Name, B::None, NEVER, FACTS, &CHANNEL),
    row("event.channel_change.from_mhz", K::Event, U::Mhz, B::None, ABSENT, CONTEXT, &CHANNEL),
    row("event.channel_change.to_mhz", K::Event, U::Mhz, B::None, ABSENT, CONTEXT, &CHANNEL),
    row("event.channel_change.not_before", K::Event, U::Time, B::None, &[N::NothingThere], FACTS, &CHANNEL),
    row("event.wifi_disconnect", K::Event, U::None, B::None, NO_DISCONNECT, FACTS, &MLME),
    row("event.wifi_disconnect.iface", K::Key, U::Name, B::None, NEVER, FACTS, &MLME),
    row("event.wifi_disconnect.bssid", K::Event, U::Address, B::None, ABSENT, NONE, &MLME),
    row("event.wifi_disconnect.reason_code", K::Event, U::Number, B::None, ABSENT, CONTEXT, &MLME),
    row("event.wifi_disconnect.reason", K::Event, U::Text, B::None, ABSENT, CONTEXT, &MLME),
    row("event.wifi_disconnect.by_ap", K::Event, U::YesNo, B::None, ABSENT, FACTS, &MLME),
    row("event.wifi_disconnect.timed_out", K::Event, U::YesNo, B::None, FALSE, FACTS, &MLME),
    row("event.radio_notice", K::Event, U::None, B::None, NO_NOTICE, NONE, &MLME),
    row("event.radio_notice.notice", K::Event, U::Word, B::None, NEVER, NONE, &MLME),
    // Absent: a gap of the listener, which can concern each Wi-Fi path.
    row("event.radio_notice.iface", K::Key, U::Name, B::None, &[N::NothingThere], NONE, &MLME),
    row("event.radio_notice.packets", K::Event, U::Count, B::None, GIVEN, NONE, &MLME),
    row("event.radio_notice.of", K::Event, U::Word, B::None, GIVEN, NONE, &MLME),
    row("event.radio_notice.lost", LOST, U::Count, B::None, GIVEN, NONE, &MLME),
];

pub(super) const KERNEL_ROWS: &[Row] = &[
    row("event.rtnl", K::Event, U::None, B::None, NO_LINK_MESSAGE, WAN_KEYS, &RTNL),
    row("event.rtnl.change", K::Event, U::Word, B::None, NEVER, NONE, &RTNL),
    // Absent: the change is about the listener.
    row("event.rtnl.iface", K::Key, U::Name, B::None, &[N::NothingThere], WAN_KEYS, &RTNL),
    row("event.rtnl.family", K::Event, U::Word, B::None, OTHER_KIND, NONE, &RTNL),
    // The key of the hash is new for each run of the listener: compare inside one run only.
    row("event.rtnl.gateway_mac_hash", K::Event, U::Hash, B::None, GIVEN, WAN_KEYS, &RTNL),
    row("event.rtnl.lost", LOST, U::Count, B::None, GIVEN, NONE, &RTNL),
    row("event.uevent", K::Event, U::None, B::None, NO_MESSAGE, NONE, &UEVENT),
    row("event.uevent.action", K::Event, U::Word, B::None, NEVER, NONE, &UEVENT),
    // Absent: the entry is about the listener.
    row("event.uevent.subsystem", K::Event, U::Word, B::None, &[N::NothingThere], NONE, &UEVENT),
    row("event.uevent.iface", K::Key, U::Name, B::None, OTHER_KIND, NONE, &UEVENT),
    row("event.uevent.driver", K::Event, U::Name, B::None, GIVEN, NONE, &UEVENT),
    row("event.uevent.lost", LOST, U::Count, B::None, GIVEN, NONE, &UEVENT),
    row("event.manager", K::Event, U::None, B::None, NO_MESSAGE, NONE, &MANAGER),
    row("event.manager.source", K::Key, U::Word, B::None, NEVER, NONE, &MANAGER),
    row("event.manager.change", K::Event, U::Word, B::None, NEVER, NONE, &MANAGER),
    // Absent: the event is about the program or the reader.
    row("event.manager.iface", K::Key, U::Name, B::None, &[N::NothingThere], NONE, &MANAGER),
    row("event.manager.role", K::Key, U::Word, B::None, &[N::NothingThere], NONE, &MANAGER),
    // The program sends it at its change; linkwatch compares nothing. A run writes no first state, and `gap` says that signals
    // are missing.
    row("event.manager.new_state", K::Event, U::Number, B::None, OTHER_KIND, NONE, &MANAGER),
    row("event.manager.old_state", K::Event, U::Number, B::None, OTHER_KIND, NONE, &MANAGER),
    row("event.manager.reason", K::Event, U::Number, B::None, OTHER_KIND, NONE, &MANAGER),
    // Negative: this host ended the link.
    row("event.manager.disconnect_reason", K::Event, U::Number, B::None, OTHER_KIND, NONE, &MANAGER),
    // Absent: no such code in the signal, or 0 (success), or not read.
    row("event.manager.auth_status", K::Event, U::Number, B::None, &[N::NothingThere, N::AbsentZero, N::LostMark], NONE, &MANAGER),
    row("event.manager.assoc_status", K::Event, U::Number, B::None, &[N::NothingThere, N::AbsentZero, N::LostMark], NONE, &MANAGER),
    // Absent: no roam that ended well, never "0 ms".
    row("event.manager.roam_ms", K::Event, U::Milliseconds, B::None, OTHER_KIND, NONE, &MANAGER),
    row("event.manager.state", K::Event, U::Word, B::None, OTHER_KIND, NONE, &MANAGER),
    row("event.manager.why", K::Event, U::Word, B::None, OTHER_KIND, NONE, &MANAGER),
    row("event.manager.lost", LOST, U::Count, B::None, GIVEN, NONE, &MANAGER),
    row("event.log_fact", K::Event, U::None, B::None, NO_MESSAGE, NONE, &JOURNAL),
    row("event.log_fact.template", K::Event, U::Word, B::None, NEVER, NONE, &JOURNAL),
    // Absent: a state of the reader, as `not_seen`.
    row("event.log_fact.at", K::Event, U::Time, B::None, GIVEN, NONE, &JOURNAL),
    row("event.log_fact.driver", K::Event, U::Name, B::None, GIVEN, NONE, &JOURNAL),
    // Absent: not a monitored interface, or not known.
    row("event.log_fact.iface", K::Key, U::Name, B::None, GIVEN, NONE, &JOURNAL),
    row("event.log_fact.role", K::Key, U::Word, B::None, GIVEN, NONE, &JOURNAL),
    row("event.log_fact.reason_code", K::Event, U::Number, B::None, GIVEN, NONE, &JOURNAL),
    row("event.log_fact.why", K::Event, U::Word, B::None, OTHER_KIND, NONE, &JOURNAL),
];
