//! The packet counters of the host (task 0683): `/proc/net/snmp` and `/proc/net/netstat`.
//!
//! | Case of a counter | Stored | `not_seen` |
//! |---|---|---|
//! | First read (a start, or a path that joined) | 0 | - |
//! | Higher than before | the change | - |
//! | The same | no field | - |
//! | Lower than before | no field | its name: the change is not known |
//! | A value now, none at the read before | no field | its name: the change is not known |
//! | No file, no right, or no such name in this kernel | no field | its name |
//! | A system without these files (`sys::BUILT`) | no `packets` at all | - |

use crate::model::{PacketCounters, ReaderName};
use std::collections::HashMap;
use std::io;

/// A reader and what its last read gave: a value, or why there is none.
pub type SourceRead = (ReaderName, Result<(), io::ErrorKind>);

/// `any`: the source gave at least one value that the reader understands.
pub(super) fn outcome<T>(read: &io::Result<T>, any: bool) -> Result<(), io::ErrorKind> {
    match read {
        Err(e) => Err(e.kind()),
        Ok(_) if any => Ok(()),
        Ok(_) => Err(io::ErrorKind::InvalidData),
    }
}

/// The values of `snmp` or `netstat` by protocol and name: a line of names, and then a line of values.
#[derive(Default)]
pub(super) struct Table<'a>(HashMap<(&'a str, &'a str), &'a str>);

impl<'a> Table<'a> {
    pub(super) fn parse(text: &'a str) -> Self {
        let mut found = HashMap::new();
        let mut names = None;
        for (protocol, rest) in text.lines().filter_map(|l| l.split_once(':')) {
            match names.take() {
                Some((p, columns)) if p == protocol => {
                    let (columns, values): (Vec<_>, Vec<_>) = (str::split_whitespace(columns).collect(), rest.split_whitespace().collect());
                    // Lines of different length: nobody knows which value has which name.
                    if columns.len() == values.len() {
                        columns.into_iter().zip(values).for_each(|(c, v)| {
                            found.entry((protocol, c)).or_insert(v);
                        });
                    }
                }
                _ => names = Some((protocol, rest)),
            }
        }
        Self(found)
    }

    /// None: no such name, or no count (`Tcp: MaxConn` is -1).
    pub(super) fn get(&self, protocol: &str, column: &str) -> Option<u64> {
        self.0.get(&(protocol, column))?.parse().ok()
    }
}

/// One counter: its name in the record and in `not_seen`, its place in the file, and its field.
struct Counter {
    name: &'static str,
    protocol: &'static str,
    column: &'static str,
    field: fn(&mut PacketCounters) -> &mut Option<u64>,
}

/// The rows `field of the group = protocol column`: the name of a counter is the name of its field.
macro_rules! counters {
    ($($group:ident.$field:ident = $protocol:ident $column:ident),+ $(,)?) => {
        &[$(Counter {
            name: stringify!($field),
            protocol: stringify!($protocol),
            column: stringify!($column),
            field: |p| &mut p.$group.$field,
        }),+]
    };
}

const SNMP: &[Counter] = counters![
    ip.ip_in_discards = Ip InDiscards,
    ip.ip_out_discards = Ip OutDiscards,
    ip.ip_out_no_routes = Ip OutNoRoutes,
    ip.ip_in_hdr_errors = Ip InHdrErrors,
    icmp.icmp_in_dest_unreachs = Icmp InDestUnreachs,
    icmp.icmp_in_time_excds = Icmp InTimeExcds,
    icmp.icmp_in_param_probs = Icmp InParmProbs,
    icmp.icmp_in_src_quenchs = Icmp InSrcQuenchs,
    icmp.icmp_in_redirects = Icmp InRedirects,
    icmp.icmp_out_dest_unreachs = Icmp OutDestUnreachs,
    icmp.icmp_out_time_excds = Icmp OutTimeExcds,
    icmp.icmp_out_param_probs = Icmp OutParmProbs,
    icmp.icmp_out_src_quenchs = Icmp OutSrcQuenchs,
    icmp.icmp_out_redirects = Icmp OutRedirects,
    udp.udp_in_errors = Udp InErrors,
    udp.udp_no_ports = Udp NoPorts,
    udp.udp_sndbuf_errors = Udp SndbufErrors,
    udp.udp_in_csum_errors = Udp InCsumErrors,
    tcp.tcp_out_segs = Tcp OutSegs,
    tcp.tcp_in_segs = Tcp InSegs,
    tcp.tcp_attempt_fails = Tcp AttemptFails,
    tcp.tcp_estab_resets = Tcp EstabResets,
    tcp.tcp_out_rsts = Tcp OutRsts,
];

const NETSTAT: &[Counter] = counters![
    ip.ip_in_no_routes = IpExt InNoRoutes,
    ip.ip_in_csum_errors = IpExt InCsumErrors,
    ip.ip_in_ce_pkts = IpExt InCEPkts,
    ip.ip_in_mcast_pkts = IpExt InMcastPkts,
    ip.ip_in_bcast_pkts = IpExt InBcastPkts,
    tcp_ext.tcp_timeouts = TcpExt TCPTimeouts,
    tcp_ext.tcp_syn_retrans = TcpExt TCPSynRetrans,
    tcp_ext.tcp_lost_retransmit = TcpExt TCPLostRetransmit,
    tcp_ext.tcp_listen_drops = TcpExt ListenDrops,
    tcp_ext.tcp_backlog_drop = TcpExt TCPBacklogDrop,
    tcp_ext.tcp_rcvq_drop = TcpExt TCPRcvQDrop,
    tcp_ext.tcp_abort_on_timeout = TcpExt TCPAbortOnTimeout,
    tcp_ext.tcp_abort_on_memory = TcpExt TCPAbortOnMemory,
    tcp_ext.tcp_out_of_order = TcpExt TCPOFOQueue,
];

/// The totals of one read. None: the counter was not there.
#[derive(Debug)]
pub(super) struct PacketRead {
    /// In the order of `SNMP`, then `NETSTAT`.
    totals: Vec<Option<u64>>,
    curr_estab: Option<u64>,
}

impl PacketRead {
    pub(super) fn of(snmp: &Table, netstat: &Table) -> Self {
        let values = |list: &'static [Counter], table: &Table| -> Vec<_> { list.iter().map(|c| table.get(c.protocol, c.column)).collect() };
        Self { totals: [values(SNMP, snmp), values(NETSTAT, netstat)].concat(), curr_estab: snmp.get("Tcp", "CurrEstab") }
    }

    /// The file `snmp` gave a counter.
    pub(super) fn has_snmp(&self) -> bool {
        self.totals.iter().take(SNMP.len()).any(Option::is_some)
    }

    pub(super) fn has_netstat(&self) -> bool {
        self.totals.iter().skip(SNMP.len()).any(Option::is_some)
    }

    /// The counters since `before`. None: this is the first read.
    pub(super) fn since(&self, before: Option<&Self>, not_seen: &mut Vec<String>) -> PacketCounters {
        let mut out = PacketCounters::default();
        for (n, (counter, now)) in SNMP.iter().chain(NETSTAT).zip(&self.totals).enumerate() {
            let before = before.map(|b| b.totals.get(n).copied().flatten());
            *(counter.field)(&mut out) = growth(*now, before, || counter.name.to_string(), not_seen);
        }
        out.tcp.tcp_curr_estab = self.curr_estab;
        if self.curr_estab.is_none() {
            not_seen.push("tcp_curr_estab".to_string());
        }
        out
    }
}

/// The stored form of a counter, by the table of this module. `before` None: this is the first read. `Some(None)`:
/// the read before gave no value.
pub(super) fn growth(
    now: Option<u64>,
    before: Option<Option<u64>>,
    name: impl FnOnce() -> String,
    not_seen: &mut Vec<String>,
) -> Option<u64> {
    let grew = match before {
        None => now.map(|_| 0),
        Some(before) => super::change(now, before),
    };
    kept(grew, before.is_none(), name, not_seen)
}

/// The stored form of a change that is known (`grew`) or not (None), by the same table. `first`: the first read.
pub(super) fn kept<T: Default + PartialEq>(
    grew: Option<T>,
    first: bool,
    name: impl FnOnce() -> String,
    not_seen: &mut Vec<String>,
) -> Option<T> {
    if grew.is_none() {
        not_seen.push(name());
    }
    grew.filter(|g| first || *g != T::default()) // 0 later: it did not change
}
