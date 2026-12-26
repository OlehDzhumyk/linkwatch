//! The event `reader_state` (task 0667): whether a reader of the measuring host works.
//!
//! A value that is absent in a record has two causes: the source has no value, or nobody read it. This
//! event keeps the two apart. Spec: docs/design/lan-and-web-collection.md 1.1.

use super::EventKind;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A reader that says when it does not work. A new reader is a new value here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReaderName {
    /// The UPnP poll of the router: the records of the `router` stream.
    RouterUpnp,
    /// The STUN request for the public address: the event `public_addr`.
    Stun,
    /// The station of the Wi-Fi path: the records `wifi`.
    WifiStation,
    /// The channel survey: the records `survey` and `channel_load`.
    WifiSurvey,
    /// The scan results: the records `scan`.
    WifiScan,
    /// The listener for the notices of the kernel about the radio link: the event `radio_notice` (task 0649).
    WifiNotices,
    /// The list of DNS servers of the host, for the two counts of [`ReaderStateEvent`].
    DnsServers,
    /// The transmit watchdog counters of a path: `tx_watchdog` in the records `counters` (Linux). `on` says that
    /// the counters were read, not that the driver has a watchdog.
    TxWatchdog,
    /// The file `/proc/net/snmp` of this host: `packets` in the records `counters` (Linux, task 0683).
    ProcSnmp,
    /// The file `/proc/net/netstat`: `packets` in the records `counters`.
    ProcNetstat,
    /// The files `/proc/net/sockstat` and `sockstat6`: `sockets` in the records `counters`. The state is that of
    /// `sockstat`: a failed read of `sockstat6` has its names in `not_seen` and no cause.
    Sockets,
    /// The connection table of the firewall: `conntrack_count` and `conntrack_max` in `sockets`. `no_source`: the
    /// kernel module is not loaded. The state is that of `conntrack_count`: `conntrack_max` has no cause.
    Conntrack,
    /// The file `/proc/net/igmp`: `igmp` of each path in the records `counters`.
    IgmpGroups,
    /// The files `/proc/sys/net/ipv4/tcp_*`: `tcp_settings`, one time for each run. One setting that was read is
    /// enough for `on`; the absent ones have no cause.
    TcpSettings,
    /// The error queue of the echo sockets of the tick, one state for all paths and both families: `refused` of a probe
    /// (Linux, task 0668). `failed`: the kernel refused the option, and the probes run without it; or it refused the echo
    /// socket itself (cause `permission`).
    EchoErrors,
    /// The TTL of the answers to the echoes of the tick, one state for all paths and both families: the event `reply_ttl`
    /// (Linux, task 0668).
    EchoTtl,
    /// The file `/proc/stat` of this host: the shares and the waiting programs of `cpu` in the records `counters` (Linux,
    /// task 0684).
    ProcStat,
    /// The file `/proc/softirqs`: `net_softirqs` in `cpu`.
    Softirqs,
    /// The file `/proc/pressure/irq`: `irq_stall_us` in `cpu`. `no_source`: this kernel does not have it.
    IrqPressure,
    /// The interrupts of a path in `/proc/interrupts`: `interrupts` of the path in the records `counters`. `no_source`: no
    /// line is certainly of this adapter, as for a USB adapter, or beside an interface with a longer name (`lan` and `lan-2`).
    Interrupts,
    /// The file `/proc/self/stat`: `own_cpu_ms` in `own` of the records `counters`.
    OwnCpu,
    /// The files `/proc/self/task/*/schedstat`: `own_cpu_wait_us` in `own`. `no_source`: this kernel does not count it.
    OwnWait,
    /// The files `status` of the process and of its threads: `own_rss_kb` and `own_forced_switches` in `own`. The state is
    /// that of `/proc/self/status`.
    OwnStatus,
    /// The files `scaling_governor`: `cpu_governor` in `system` of the records `counters` (Linux, task 0684).
    CpuGovernor,
    /// The files of `cpuidle`: `cpu_idle_exit_us` in `system`.
    CpuIdle,
    /// The swap lines of `/proc/meminfo`: `swap_total_kb` and `swap_used_kb` in `system`.
    Swap,
    /// The line of the disk with the session in `/proc/diskstats`: `disk_*` in `system`. `no_source`: the file system has no
    /// such line, as tmpfs, btrfs and overlay, or the kernel never counted for this disk
    /// (`queue/iostats` = 0 from the start). When the count is turned off later, the state stays `on`.
    SessionDisk,
    /// The error count of ext4: `fs_errors` in `system`. `no_source`: another file system.
    FsErrors,
    /// The flags in `/proc/cpuinfo`: `virtual_machine` in the records `counters`, one time for each run. `no_source`: this
    /// processor has no such list, as ARM.
    VirtualMachine,
    /// A name of a newer version.
    #[serde(other)]
    Other,
}

/// What a reader does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReaderState {
    /// It reads: the last read gave at least one value. Another value of the same read can be absent, because
    /// the source does not have it or did not give it this time: the state does not tell these two apart.
    /// A listener (`wifi_notices`) has no read with a value: `on` says that the source is open, and not that this
    /// driver sends a notice. Ask `radio_notice_support` for that.
    On,
    /// The config turns it off.
    Off,
    /// This host, platform or build does not have the source.
    NotHere,
    /// It does not read: three reads in sequence failed.
    Failed,
    /// A state of a newer version.
    #[serde(other)]
    Other,
}

/// Why a reader does not read. A class, never the text of an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReaderWhy {
    /// The system refused the read.
    Permission,
    /// No answer came: the source is silent, or it cannot be reached and was not asked.
    NoAnswer,
    /// An answer or a file came that the reader does not understand.
    Unreadable,
    /// linkwatch has no such reader for this platform.
    NotBuilt,
    /// The host has no such device, file or service.
    NoSource,
    /// Another cause, or a cause of a newer version.
    #[serde(other)]
    Other,
}

/// The state of one reader: at the start of a run, and at each change. Bounded: at most one event per
/// reader and path in 10 minutes. A session without this event does not say that a reader worked:
/// ask [`reader_state_at_end`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct ReaderStateEvent {
    pub reader: ReaderName,
    /// The path that the reader reads. Absent: the reader is one for the whole host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iface: Option<String>,
    pub state: ReaderState,
    /// Absent: the state is `on` or `off`, which need no cause.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<ReaderWhy>,
    /// Count of the changes between the event before and this one that no event shows (the bound held them
    /// back). Absent: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<u32>,
    /// The time from which the reader is in this state, when the bound held the event back. Absent: the
    /// time of the event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<DateTime<Utc>>,
    /// `dns_servers` only: count of the different IPv6 DNS servers of the host that the DNS probe over IPv4
    /// does not ask. Absent: another reader, or not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_out_ipv6: Option<u32>,
    /// `dns_servers` only: count of the different DNS servers of the host with a port other than 53, which
    /// no probe asks. Absent: another reader, or not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_out_port: Option<u32>,
}

/// The last known state of `reader` for `iface` in the events of a session, oldest first.
///
/// None is "not read": the session is older than the event, or the reader did not say anything yet. It
/// never means "on". A `start` event ends the knowledge of the run before it.
///
/// Wi-Fi readers: without a Wi-Fi path the state has no `iface` (`not_here` of the whole host). A path can
/// join later and never leaves the list of a run, so the first state with an `iface` ends the state of the
/// host. No event marks the join itself: until its first state, ask for the path, which is "not read".
pub fn reader_state_at_end<'a>(
    events: impl IntoIterator<Item = &'a EventKind>,
    reader: ReaderName,
    iface: Option<&str>,
) -> Option<ReaderState> {
    let mut last = None;
    for ev in events {
        if let EventKind::ReaderState(e) = ev {
            if e.reader == reader && e.iface.as_deref() == iface {
                last = Some(e.state);
            } else if e.reader == reader && iface.is_none() {
                last = None; // a path of this reader joined
            }
        } else if matches!(ev, EventKind::Start { .. }) {
            last = None;
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> EventKind {
        serde_json::from_str(line).unwrap()
    }

    #[test]
    fn the_line_of_the_spec_is_read_and_written() {
        let line = r#"{"kind":"reader_state","reader":"router_upnp","iface":null,"state":"failed","why":"no_answer"}"#;
        let ev = read(line);
        let EventKind::ReaderState(e) = &ev else { panic!("{ev:?}") };
        assert_eq!((e.reader, e.state, e.why), (ReaderName::RouterUpnp, ReaderState::Failed, Some(ReaderWhy::NoAnswer)));
        assert_eq!((e.changes, e.since, e.left_out_ipv6, e.left_out_port), (None, None, None, None));
        // An absent field takes no byte.
        let short = r#"{"kind":"reader_state","reader":"router_upnp","state":"failed","why":"no_answer"}"#;
        assert_eq!(serde_json::to_string(&ev).unwrap(), short);
    }

    #[test]
    fn a_name_a_state_and_a_cause_of_a_newer_version_read_as_other() {
        let ev = read(r#"{"kind":"reader_state","reader":"modem","state":"resting","why":"tired","new_field":1}"#);
        let EventKind::ReaderState(e) = &ev else { panic!("{ev:?}") };
        assert_eq!((e.reader, e.state, e.why), (ReaderName::Other, ReaderState::Other, Some(ReaderWhy::Other)));
    }

    #[test]
    fn no_event_is_not_read_and_never_on() {
        let stun = |events: &[EventKind]| reader_state_at_end(events, ReaderName::Stun, Some("eth0"));
        let ev =
            |iface: &str, state: &str| read(&format!(r#"{{"kind":"reader_state","reader":"stun","iface":"{iface}","state":"{state}"}}"#));
        // An old session: other events, also an answer of the reader, but no state.
        let old = [read(r#"{"kind":"start","version":"1.0.0","boot_id":"b"}"#), read(r#"{"kind":"note","text":"x"}"#)];
        assert_eq!(stun(&old), None);
        // Another path or another reader says nothing about this one.
        assert_eq!(stun(&[ev("wlo1", "on"), read(r#"{"kind":"reader_state","reader":"router_upnp","state":"on"}"#)]), None);
        assert_eq!(stun(&[ev("eth0", "on"), ev("eth0", "failed"), ev("wlo1", "on")]), Some(ReaderState::Failed));
        // Wi-Fi: a path that joins ends the "not here" of the host, and does not take it.
        let wifi = |iface: &str| read(&format!(r#"{{"kind":"reader_state","reader":"wifi_scan"{iface}}}"#));
        let joined = [wifi(r#","state":"not_here","why":"no_source""#), wifi(r#","iface":"wlx9","state":"on""#)];
        let scan = |events: &[EventKind], iface| reader_state_at_end(events, ReaderName::WifiScan, iface);
        assert_eq!((scan(&joined[..1], None), scan(&joined[..1], Some("wlx9"))), (Some(ReaderState::NotHere), None));
        assert_eq!((scan(&joined, None), scan(&joined, Some("wlx9"))), (None, Some(ReaderState::On)));
        // A restart in the same session: the run before says nothing about this run.
        assert_eq!(stun(&[ev("eth0", "on"), old[0].clone()]), None);
    }
}
