//! The 1.0 promise for stored sessions (docs/RELEASE-1.0.md C4): the fields of the files change only
//! by adding. `testdata/compat/session-fields.txt` lists every field path of every record kind of the
//! JSON lines, of `meta.json` and of `heartbeat`; a path that leaves that list is data that an old
//! session has and this version no longer reads.
//!
//! The list comes from the writer's own serializer, on samples with every field set. A struct literal
//! below names every field, so a new field does not compile until it is set here, and
//! `the_samples_set_every_field` refuses an unset value (`skip_serializing_if` would hide it). A new
//! record or event kind does not compile until `every_variant!` names it.

use crate::model::*;
use crate::recover::Heartbeat;
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::BTreeSet;
use std::net::{Ipv4Addr, Ipv6Addr};

const SNAPSHOT: &str = include_str!("../../../testdata/compat/session-fields.txt");
const IP: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);
const IP6: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);

fn at() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default()
}

fn text() -> String {
    "x".into()
}

fn probe() -> ProbeResult {
    ProbeResult { ok: true, rtt_ms: Some(1.0), err: Some(text()), server: Some(IP), host_ms: Some(1.0) }
}

fn multi() -> MultiResult {
    MultiResult { ok: 1, of: 3, rtt_ms: Some(1.0), host_ms: Some(1.0) }
}

fn link() -> LinkState {
    let v6 = Link6 { ipv6: Some(IP6), ipv6_dad_failed: true, gateway6: Some(IP6) };
    LinkState {
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(IP),
        prefix_len: Some(24),
        gateway: Some(IP),
        rx_bytes: 1,
        tx_bytes: 1,
        v6,
    }
}

fn fingerprint() -> NetworkFingerprint {
    NetworkFingerprint { gateway_ip: Some(IP), gateway_mac: Some(text()), subnet: Some(text()), bssids: vec![text()], isp_hop: Some(IP) }
}

/// In full on purpose, not from `base_sample`: a new field must stop the build here (task 0184).
fn sample() -> Sample {
    Sample {
        v6: Sample6 {
            gw6: Some(probe()),
            net6: Some(multi()),
            tcp6: Some(multi()),
            dns6: Some(probe()),
            dns6_class: Some(Dns6Class::Host),
            state6: Some(PathState::Ok),
        },
        iface: text(),
        role: IfaceRole::Wifi,
        link: Some(link()),
        gw: Some(probe()),
        isp: Some(probe()),
        net: multi(),
        tcp: Some(multi()),
        dns: Some(probe()),
        rx_delta: Some(1),
        tx_delta: Some(1),
        state: PathState::Ok,
        speedtest_active: true,
        overrun: true,
        scan_active: true,
        scan_external: Some(true),
        t: Some(at()),
        freq_mhz: Some(5180),
        dns_class: Some(DnsClass::Router),
        dns_answer: Some(DnsAnswer::Servfail),
        dns_used: Some(true),
        pkt_delta: Some(1),
    }
}

fn station() -> WifiStation {
    WifiStation {
        iface: text(),
        connected: true,
        bssid: Some(text()),
        ssid: Some(text()),
        freq_mhz: Some(5180),
        channel: Some(36),
        width_mhz: Some(80),
        signal_dbm: Some(-50),
        signal_avg_dbm: Some(-50),
        tx_bitrate_mbps: Some(1.0),
        rx_bitrate_mbps: Some(1.0),
        tx_retries: Some(1),
        tx_failed: Some(1),
        beacon_loss: Some(1),
        connected_s: Some(1),
        power_save: Some(true),
        tx_mcs: Some(1),
        tx_nss: Some(1),
        tx_rate_width_mhz: Some(20),
        expected_tput_mbps: Some(1.0),
        beacon_rx: Some(1),
        rx_drop_misc: Some(1),
        chain_signal_dbm: Some(vec![-50]),
        inactive_ms: Some(1),
        fcs_errors: Some(1),
        tx_packets: Some(1),
        rx_packets: Some(1),
        tx_bytes: Some(1),
        rx_bytes: Some(1),
        rx_mcs: Some(1),
        rx_nss: Some(1),
        rx_rate_width_mhz: Some(20),
        rx_guard_ns: Some(800),
        chain_signal_avg_dbm: Some(vec![-50]),
        wmm: Some(true),
        mfp: Some(true),
        short_slot: Some(true),
        dtim_period: Some(1),
        tx_class_frames: Some(class_counts()),
        tx_class_retries: Some(class_counts()),
        tx_class_failed: Some(class_counts()),
        tx_airtime_us: Some(1),
        rx_airtime_us: Some(1),
        ack_signal_avg_dbm: Some(-50),
        beacon_signal_avg_dbm: Some(-50),
    }
}

fn class_counts() -> TxClassCounts {
    TxClassCounts { be: Some(1), bk: Some(1), vi: Some(1), vo: Some(1), other: Some(1) }
}

fn survey() -> SurveyEntry {
    SurveyEntry {
        freq_mhz: 5180,
        in_use: true,
        noise_dbm: Some(-90),
        active_ms: Some(1),
        busy_ms: Some(1),
        rx_ms: Some(1),
        tx_ms: Some(1),
        ext_busy_ms: Some(1),
        bss_rx_ms: Some(1),
        scan_ms: Some(1),
    }
}

fn channel_load() -> ChannelLoad {
    ChannelLoad {
        iface: text(),
        freq_mhz: 5180,
        noise_dbm: Some(-90),
        busy_pct: 1.0,
        rx_pct: Some(1.0),
        tx_pct: Some(1.0),
        interval_ms: 1,
        ext_busy_pct: Some(1.0),
        bss_rx_pct: Some(1.0),
    }
}

fn scan() -> ScanReport {
    let bss = ScanBss {
        bssid: text(),
        ssid: Some(text()),
        freq_mhz: 5180,
        channel: Some(36),
        width_mhz: Some(80),
        signal_dbm: Some(-50.0),
        seen_ms_ago: Some(1),
        associated: true,
        security: Some(text()),
        wps: true,
        pmf: Some(text()),
        bss_load_stations: Some(1),
        bss_load_util_255: Some(1),
        // Never in a record (task 0570): a line with this field fails the compare of the lines.
        password: crate::model::WifiPassword::Yes,
    };
    ScanReport { iface: text(), bss: vec![bss], fresh: true, reason: Some(text()) }
}

fn speed() -> SpeedResult {
    SpeedResult {
        iface: text(),
        url: text(),
        bytes: 1,
        secs: 1.0,
        mbps: Some(1.0),
        mbps_all: Some(1.0),
        warmup_excluded_s: Some(1.0),
        err: Some(text()),
        tcp: Some(SpeedTcp { min_rtt_ms: 1.0, rcv_rtt_ms: Some(1.0), out_of_order: 1, segments_in: 1, rcv_mss: 1, pmtu: 1 }),
    }
}

fn host() -> HostSample {
    HostSample {
        cpu_pct: Some(1.0),
        load1: Some(1.0),
        mem_used_pct: Some(1.0),
        mem_avail_mb: Some(1),
        disk_free_bytes: Some(1),
        temp_c: Some(1.0),
        rpi_throttled: Some(1),
        throttled: true,
        clock_synced: Some(true),
        clock_offset_ms: Some(1.0),
        clock_max_error_ms: Some(1.0),
        wifi_power_save: [(text(), true)].into(),
        on_battery: Some(true),
        power_profile: Some(text()),
        tunnel_up: Some(true),
        vpn_default_route: Some(true),
    }
}

fn router() -> RouterSample {
    RouterSample {
        source: Some(text()),
        model: Some(text()),
        wan_access: Some(text()),
        phy_status: Some(text()),
        wan_status: Some(text()),
        last_error: Some(text()),
        uptime_s: Some(1),
        link_down_mbps: Some(1.0),
        link_up_mbps: Some(1.0),
        wan_rx_mbps: Some(1.0),
        wan_tx_mbps: Some(1.0),
        wan_rx_pps: Some(1.0),
        wan_tx_pps: Some(1.0),
        no_rate: NoRates {
            rx_mbps: Some(NoRateCause::NoTotal),
            tx_mbps: Some(NoRateCause::NoTotal),
            rx_pps: Some(NoRateCause::NoTotal),
            tx_pps: Some(NoRateCause::NoTotal),
        },
        bytes_saturated: true,
        wan_rx_bytes: Some(1),
        wan_tx_bytes: Some(1),
        wan_rx_pkts: Some(1),
        wan_tx_pkts: Some(1),
        counter_reset: Some(true),
    }
}

fn lan() -> LanSample {
    LanSample { iface: text(), prefix_len: Some(24), probed: 1, ping_alive: 1, arp_alive: 1, unique_seen: 1 }
}

fn counters() -> RunCounters {
    let link = LinkCounters {
        iface: text(),
        carrier_changes: Some(1),
        rx_errors: Some(1),
        tx_errors: Some(1),
        rx_dropped: Some(1),
        tx_dropped: Some(1),
        rx_crc_errors: Some(1),
        speed_mbps: Some(1000),
        duplex: Some(text()),
        tx_watchdog: Some(TxWatchdog {
            queues: 1,
            total: Some(1),
            grew: Some(1),
            why: Some(WatchdogWhy::QueuesChanged),
            meaning: WatchdogMeaning::Counts,
        }),
        packets: Some(LinkPackets { tx_packets: Some(1), rx_multicast: Some(1) }),
        igmp: Some(IgmpLevel { groups: 1, querier: IgmpQuerier::V2 }),
    };
    let host = HostCounters {
        icmp_in_errors: Some(1),
        tcp_retrans: Some(1),
        udp_rcvbuf_errors: Some(1),
        icmp6_in_errors: Some(1),
        udp6_in_errors: Some(1),
        udp6_rcvbuf_errors: Some(1),
        ip6_in_discards: Some(1),
        ip6_out_discards: Some(1),
        ip6_out_no_routes: Some(1),
        softnet_dropped: Some(1),
        oom_kills: Some(1),
        swap_in: Some(1),
        swap_out: Some(1),
        cpu_stall_us: Some(1),
        io_stall_us: Some(1),
        memory_stall_us: Some(1),
        softnet_time_squeeze: Some(1),
        cpu_full_stall_us: Some(1),
        io_full_stall_us: Some(1),
        memory_full_stall_us: Some(1),
        rfkill: Some(vec![RfkillRadio { kind: text(), soft: Some(true), hard: Some(true) }]),
        power_supplies: Some(vec![PowerSupply { kind: text(), online: Some(true), status: Some(text()) }]),
        cpu_khz: Some(1),
        cpu_max_khz: Some(1),
        core_throttles: Some(1),
        package_throttles: Some(1),
        tunnel_up: Some(true),
        vpn_active: Some(true),
        pcie_errors: Some(vec![PcieErrors { iface: text(), correctable: Some(1), nonfatal: Some(1), fatal: Some(1) }]),
        trace_dropped: Some(1),
    };
    RunCounters {
        secs: Some(10.0),
        links: vec![link],
        host,
        packets: Some(Box::new(packets())),
        sockets: Some(Box::new(sockets())),
        tcp_settings: Some(Box::new(TcpSettings {
            tcp_congestion: Some(CongestionControl::Cubic),
            tcp_ecn: Some(1),
            tcp_rmem: Some([1; 3]),
            tcp_wmem: Some([1; 3]),
            tcp_mem: Some([1; 3]),
        })),
        not_seen: vec![text()],
    }
}

/// A literal with each field set to 1: a new field does not compile until it is here.
macro_rules! ones {
    ($group:ident: $($field:ident)+) => { $group { $($field: Some(1)),+ } };
}

fn packets() -> PacketCounters {
    PacketCounters {
        ip: ones![
            IpCounters: ip_in_discards ip_out_discards ip_out_no_routes ip_in_hdr_errors ip_in_no_routes
            ip_in_csum_errors ip_in_ce_pkts ip_in_mcast_pkts ip_in_bcast_pkts
        ],
        icmp: ones![
            IcmpCounters: icmp_in_dest_unreachs icmp_in_time_excds icmp_in_param_probs icmp_in_src_quenchs
            icmp_in_redirects icmp_out_dest_unreachs icmp_out_time_excds icmp_out_param_probs icmp_out_src_quenchs
            icmp_out_redirects
        ],
        udp: ones![
            UdpCounters: udp_in_errors udp_no_ports udp_sndbuf_errors udp_in_csum_errors
        ],
        tcp: ones![
            TcpCounters: tcp_out_segs tcp_in_segs tcp_attempt_fails tcp_estab_resets tcp_out_rsts tcp_curr_estab
        ],
        tcp_ext: ones![
            TcpExtCounters: tcp_timeouts tcp_syn_retrans tcp_lost_retransmit tcp_listen_drops tcp_backlog_drop
            tcp_rcvq_drop tcp_abort_on_timeout tcp_abort_on_memory tcp_out_of_order
        ],
    }
}

fn sockets() -> SocketLevels {
    ones![
        SocketLevels: sockets_used tcp_inuse tcp_orphan tcp_tw tcp_alloc tcp_mem_pages udp_inuse udp_mem_pages
        tcp6_inuse udp6_inuse conntrack_count conntrack_max
    ]
}

/// The events about one path or the radio.
fn path_events() -> Vec<EventKind> {
    use EventKind::*;
    vec![
        StateChange { iface: text(), from: PathState::Ok, to: PathState::Ok, prev_duration_s: 1.0 },
        VerdictChange { from: Verdict::AllOk, to: Verdict::Dns, prev_duration_s: 1.0, host_stalled: true },
        // The marks of the stored form (`verdict_stored`).
        VerdictChange { from: Verdict::RouterOrBeyond, to: Verdict::RouterOrBeyond, prev_duration_s: 1.0, host_stalled: true },
        LinkChange { iface: text(), from: link(), to: link() },
        Roam { iface: text(), from_bssid: Some(text()), to_bssid: Some(text()), not_before: Some(at()) },
        ChannelChange { iface: text(), from_mhz: Some(5180), to_mhz: Some(5200), not_before: Some(at()) },
        Reconnect { iface: text(), bssid: Some(text()), not_before: Some(at()) },
        WifiDisconnect {
            iface: text(),
            bssid: Some(text()),
            reason_code: Some(1),
            reason: Some(text()),
            by_ap: Some(true),
            timed_out: true,
        },
    ]
}

/// The events about the run, the host and the network.
fn run_events() -> Vec<EventKind> {
    use EventKind::*;
    vec![
        Start { version: text(), gap_s: Some(1.0), boot_id: text(), prev_boot_id: Some(text()) },
        Stop { reason: text() },
        ClockJump { wall_delta_s: 1.0, mono_delta_s: 1.0 },
        SuspendGap { secs: 1.0 },
        DroppedRecords { count: 1 },
        TaskRestart { task: text(), error: text() },
        DiskPressure { free_bytes: 1, mode: text() },
        Note { text: text() },
        HostAlert { alert: HostAlertKind::HighCpu, detail: text(), iface: Some(text()), cause: Some(HostAlertCause::Gone) },
        Security { detector: text(), severity: text(), iface: Some(text()), detail: text() },
        NetworkInfo { fingerprint: fingerprint() },
        Rtnl(RtnlEvent {
            change: RtnlChange::Gap,
            iface: Some(text()),
            family: Some(IpFamily::V4),
            gateway_mac_hash: Some(text()),
            lost: Some(1),
        }),
        DhcpLease(DhcpLeaseEvent {
            iface: text(),
            lease: Some(LeaseInfo {
                source: LeaseSource::Networkd,
                server: Some(LeaseHost { role: HostRole::Public, addr: Some(IP) }),
                dns: vec![LeaseHost { role: HostRole::Public, addr: Some(IP) }],
                start: Some(at()),
                lease_s: Some(1),
                renew_s: Some(1),
                rebind_s: Some(1),
            }),
            changed: vec![LeaseField::Server],
            prev_server: Some(LeaseHost { role: HostRole::Public, addr: Some(IP) }),
            not_seen: Some(LeaseNotSeen::NoFile),
        }),
        Uevent(UeventEvent {
            action: UeventAction::Gap,
            subsystem: Some(UeventSubsystem::Net),
            iface: Some(text()),
            driver: Some(text()),
            lost: Some(1),
        }),
        NetworkChange(crate::model::NetworkChange { iface: text(), step: TargetStep::Ssid }),
        Retention(RetentionEvent {
            clock: RetentionClock::Hold,
            since: Some(at()),
            until: Some(at()),
            ahead_days: Some(1),
            age_backlog_days: 1,
            deleted: vec![RetentionDeletion { session: text(), day: at().date_naive(), rule: RetentionRule::Age, bytes: 1, bundle: true }],
            over_budget_bytes: Some(1),
            ahead_at: Some(at()),
        }),
        LogFact(crate::model::LogFact {
            template: LogTemplate::FirmwareRestart,
            at: Some(at()),
            driver: Some(text()),
            iface: Some(text()),
            role: Some(IfaceRole::Wifi),
            reason_code: Some(1),
            why: Some(LogNotSeen::Permission),
        }),
        Readiness { level: StartReadiness::GoWithCaveats },
        EvidenceLevel(EvidenceLevelEvent {
            level: crate::model::EvidenceLevel::Deep,
            configured: crate::model::EvidenceLevel::Diagnose,
            until: Some(at()),
            why: LevelWhy::RuntimeSet,
            not_met: vec![LevelSource::Journal],
        }),
        Unknown,
    ]
    .into_iter()
    .chain(trace_events())
    .chain(manager_events())
    .collect()
}

/// The network manager event (task 0426).
fn manager_events() -> Vec<EventKind> {
    use EventKind::*;
    vec![Manager(crate::model::ManagerEvent {
        source: crate::model::ManagerSource::NetworkManager,
        change: crate::model::ManagerChange::DeviceState,
        iface: Some(text()),
        role: Some(IfaceRole::Wifi),
        new_state: Some(1),
        old_state: Some(1),
        reason: Some(1),
        disconnect_reason: Some(1),
        auth_status: Some(1),
        assoc_status: Some(1),
        roam_ms: Some(1),
        state: Some(crate::model::ManagerState::Routable),
        why: Some(crate::model::ManagerNotSeen::Permission),
        lost: Some(1),
    })]
}

/// The trace and Path MTU events of level `deep` (task 0226), and the events added after it.
fn trace_events() -> Vec<EventKind> {
    use EventKind::*;
    vec![
        PathTrace(crate::model::PathTrace {
            iface: text(),
            trigger: TraceTrigger::Incident,
            onset: Some(at()),
            state: Some(PathState::WanDown),
            target: IP,
            stop: TraceStop::Silent,
            duration_ms: 1,
            hops: vec![TraceHop {
                ttl: 1,
                class: HopClass::Public,
                addr: Some(IP),
                sent: 3,
                answered: 1,
                kind: Some(HopAnswer::TimeExceeded),
                rtt_ms: Some(1.0),
                other: true,
            }],
            error: Some(text()),
        }),
        Pmtu(PmtuEvent {
            iface: text(),
            trigger: PmtuTrigger::LinkChange,
            target_role: PmtuRole::Gateway,
            sizes: vec![PmtuSize { size: 1500, sent: 3, answered: 0, local_emsgsize: true, frag_needed_mtu: Some(1492) }],
            error: Some(text()),
        }),
        Mark(crate::model::Mark { id: text(), at: at(), source: MarkSource::Web, note: Some(text()), late: true }),
        PublicAddr(PublicAddrEvent { iface: text(), source: PublicAddrSource::Stun, hash: text(), class: PublicAddrClass::Cgnat }),
        Signals(signals()),
        ReaderState(crate::model::ReaderStateEvent {
            reader: crate::model::ReaderName::DnsServers,
            iface: Some(text()),
            state: crate::model::ReaderState::Failed,
            why: Some(crate::model::ReaderWhy::Permission),
            changes: Some(1),
            since: Some(at()),
            left_out_ipv6: Some(1),
            left_out_port: Some(1),
        }),
        RadioNotice(crate::model::RadioNoticeEvent {
            notice: crate::model::RadioNotice::Gap,
            iface: Some(text()),
            packets: Some(1),
            of: Some(crate::model::RadioNotice::PacketLoss),
            lost: Some(1),
        }),
    ]
}

fn records() -> Vec<Record> {
    let mut v = vec![
        Record::Sample(sample()),
        Record::Wifi(station()),
        Record::Survey { iface: text(), entries: vec![survey()] },
        Record::ChannelLoad(channel_load()),
        Record::Scan(scan()),
        Record::Speed(speed()),
        Record::Heartbeat { uptime_s: 1.0 },
        Record::Host(host()),
        Record::Router(router()),
        Record::Lan(lan()),
        Record::Counters(counters()),
        Record::Unknown,
    ];
    v.extend(path_events().into_iter().chain(run_events()).map(Record::Event));
    v
}

fn meta() -> SessionMeta {
    SessionMeta {
        v: SCHEMA_VERSION,
        session: text(),
        started: at(),
        host: text(),
        version: text(),
        point: Some(text()),
        label: Some(text()),
        note: Some(text()),
        // Free JSON (the config of the run): its keys are the promise of the config test.
        config: Value::Bool(true),
        host_id: Some(text()),
        tz_offset_s: Some(1),
        clock_synced: Some(true),
        network: Some(fingerprint()),
        targets: vec![PathTarget {
            iface: text(),
            role: IfaceRole::Wifi,
            gateway_ip: Some(IP.into()),
            gateway_mac: Some(text()),
            subnet: Some(text()),
            ssid: Some(text()),
        }],
        signals: Some(signals()),
        adapters: vec![AdapterId {
            iface: text(),
            since: at(),
            kernel: Some(text()),
            driver: Some(text()),
            driver_version: Some(text()),
            bus: Some(text()),
            vendor: Some(text()),
            device: Some(text()),
            antennas: Some(1),
        }],
    }
}

fn signals() -> SignalSet {
    SignalSet { platform: Platform::Macos, given: [Signal::Link].into(), missing: [(Signal::DriverReset, SignalMissing::Platform)].into() }
}

fn envelope(rec: Record) -> Envelope {
    Envelope { v: SCHEMA_VERSION, run: text(), seq: 1, ts: at(), mono_ns: 1, rec }
}

/// Every field path below `v`: `a.b`, `a[].b` for a list, `a{}` for a map with data keys.
fn paths(v: &Value, prefix: &str, out: &mut BTreeSet<String>) {
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                // The maps of the records: their keys are interface names or signal names, not fields.
                if k == "wifi_power_save" || k == "missing" {
                    out.insert(format!("{prefix}.{k}{{}}"));
                    continue;
                }
                let path = format!("{prefix}.{k}");
                out.insert(path.clone());
                paths(x, &path, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| paths(x, &format!("{prefix}[]"), out)),
        _ => {}
    }
}

fn json<T: serde::Serialize>(v: &T) -> serde_json::Map<String, Value> {
    match serde_json::to_value(v) {
        Ok(Value::Object(o)) => o,
        other => panic!("not a JSON object: {other:?}"),
    }
}

/// The paths of one stored line: `line.*` for the envelope, `<type>.*` for the record, and for an
/// event `event.<kind>.*`.
fn line_paths(rec: Record, out: &mut BTreeSet<String>) {
    let mut fields = json(&rec);
    let mut line = json(&envelope(rec));
    line.retain(|k, _| !fields.contains_key(k));
    paths(&Value::Object(line), "line", out);
    let tag = |fields: &mut serde_json::Map<String, Value>, key: &str| fields.remove(key).and_then(|v| v.as_str().map(String::from));
    let mut name = tag(&mut fields, "type").unwrap_or_default();
    out.insert("line.type".into());
    if let Some(kind) = tag(&mut fields, "kind") {
        out.insert(format!("{name}.kind"));
        name = format!("{name}.{kind}");
    }
    out.insert(name.clone());
    paths(&Value::Object(fields), &name, out);
}

fn current() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    records().into_iter().for_each(|r| line_paths(r, &mut out));
    paths(&Value::Object(json(&meta())), "meta", &mut out);
    paths(&Value::Object(json(&Heartbeat { ts: at(), boot_id: text(), mono_ns: 1, boot_ns: Some(1) })), "heartbeat_file", &mut out);
    out
}

#[test]
fn session_fields_change_only_by_adding() {
    let then: BTreeSet<String> =
        SNAPSHOT.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect();
    let now = current();
    let gone: Vec<_> = then.difference(&now).collect();
    let new: Vec<_> = now.difference(&then).collect();
    assert!(
        gone.is_empty() && new.is_empty(),
        "the fields of stored sessions differ from testdata/compat/session-fields.txt.\n\
         Gone (old sessions have them: keep them; a rename or removal breaks the 1.0 promise and needs an owner decision): {gone:#?}\n\
         New (a new field is optional; add one line for each to testdata/compat/session-fields.txt): {new:#?}"
    );
}

/// Tasks 0557, 0558: a scan line of a version without the BSS Load values and the reason reads as "not known" and is
/// written back byte for byte.
#[test]
fn a_scan_line_without_bss_load_and_reason_reads_and_writes_back_unchanged() {
    let old = r#"{"v":1,"run":"r","seq":9,"ts":"2026-03-01T12:00:00Z","mono_ns":3,"type":"scan","iface":"wlo1","bss":[{"bssid":"02:00:00:00:00:01","ssid":"net-a","freq_mhz":5180,"channel":36,"width_mhz":80,"signal_dbm":-50.5,"seen_ms_ago":7,"associated":true,"security":"WPA2","wps":true,"pmf":"none"},{"bssid":"02:00:00:00:00:02","freq_mhz":2412}],"fresh":true}"#;
    let env: Envelope = serde_json::from_str(old).unwrap();
    let Record::Scan(s) = &env.rec else { panic!("{old}") };
    assert!(s.bss.iter().all(|b| b.bss_load_stations.is_none() && b.bss_load_util_255.is_none()), "{s:?}");
    assert_eq!(s.reason, None);
    assert_eq!(serde_json::to_string(&env).unwrap(), old);
}

/// Task 0548: an old channel load line (both shares are numbers) and a line without a share read as
/// they are and are written back byte for byte. `null` reads as not known.
#[test]
fn a_channel_load_line_keeps_a_number_and_an_absent_share() {
    let line = |shares: &str| {
        format!(
            r#"{{"v":1,"run":"r","seq":9,"ts":"2026-03-01T12:00:00Z","mono_ns":3,"type":"channel_load","iface":"wlo1","freq_mhz":5180,"busy_pct":20.5,{shares}"interval_ms":10000}}"#
        )
    };
    // (RX and TX in the file, read as, written back as)
    let rows = [
        (r#""rx_pct":10.5,"tx_pct":0.0,"#, (Some(10.5), Some(0.0)), r#""rx_pct":10.5,"tx_pct":0.0,"#),
        (r#""rx_pct":10.5,"#, (Some(10.5), None), r#""rx_pct":10.5,"#),
        (r#""tx_pct":1.5,"#, (None, Some(1.5)), r#""tx_pct":1.5,"#),
        ("", (None, None), ""),
        (r#""rx_pct":null,"tx_pct":null,"#, (None, None), ""),
    ];
    for (stored, want, written) in rows {
        let env: Envelope = serde_json::from_str(&line(stored)).unwrap();
        let Record::ChannelLoad(c) = &env.rec else { panic!("{stored}") };
        assert_eq!((c.rx_pct, c.tx_pct, c.busy_pct), (want.0, want.1, 20.5), "{stored}");
        assert_eq!(serde_json::to_string(&env).unwrap(), line(written));
    }
}

/// Task 0226 (spec path-trace §5.3 rule 3): one pinned line of each new kind loads, and an older
/// reader that does not know a kind keeps the line as `unknown`.
#[test]
fn a_pinned_path_trace_and_pmtu_line_load() {
    let trace = r#"{"v":1,"run":"r","seq":7,"ts":"2026-03-01T12:00:00Z","mono_ns":1,"type":"event","kind":"path_trace","iface":"eth0","trigger":"incident","onset":"2026-03-01T11:59:57Z","state":"wan_down","target":"192.0.2.1","stop":"silent","duration_ms":4100,"hops":[{"ttl":1,"class":"gateway","sent":3,"answered":3,"kind":"time_exceeded","rtt_ms":1.2},{"ttl":2,"class":"public","addr":"192.0.2.9","sent":3,"answered":1,"other":true},{"ttl":3,"class":"none","sent":3,"answered":0}]}"#;
    let pmtu = r#"{"v":1,"run":"r","seq":8,"ts":"2026-03-01T12:00:00Z","mono_ns":2,"type":"event","kind":"pmtu","iface":"eth0","trigger":"deep_start","target_role":"internet","sizes":[{"size":1500,"sent":3,"answered":0,"frag_needed_mtu":1492},{"size":1492,"sent":3,"answered":3}]}"#;
    let Ok(Envelope { rec: Record::Event(EventKind::PathTrace(t)), .. }) = serde_json::from_str::<Envelope>(trace) else {
        panic!("{trace}")
    };
    assert_eq!((t.stop, t.hops.len(), t.hops[1].addr, t.hops[1].other), (TraceStop::Silent, 3, Some(Ipv4Addr::new(192, 0, 2, 9)), true));
    assert_eq!((t.hops[0].class, t.hops[0].addr, t.hops[2].class), (HopClass::Gateway, None, HopClass::None));
    assert_eq!(t.error, None, "a line of an older session has no error");
    let Ok(Envelope { rec: Record::Event(EventKind::Pmtu(p)), .. }) = serde_json::from_str::<Envelope>(pmtu) else { panic!("{pmtu}") };
    assert_eq!((p.sizes[0].frag_needed_mtu, p.sizes[0].local_emsgsize, p.sizes[1].answered), (Some(1492), false, 3));
    // A newer value of an enum reads as `other`, not as an error.
    let newer = trace.replace("\"silent\"", "\"from_a_newer_version\"");
    let Ok(Envelope { rec: Record::Event(EventKind::PathTrace(t)), .. }) = serde_json::from_str::<Envelope>(&newer) else {
        panic!("{newer}")
    };
    assert_eq!(t.stop, TraceStop::Other);
    // Review 0483 r1 f5b: the code of a failed trace.
    let failed = trace.replace("\"stop\":\"silent\"", "\"stop\":\"error\",\"error\":\"permission\"");
    let Ok(Envelope { rec: Record::Event(EventKind::PathTrace(t)), .. }) = serde_json::from_str::<Envelope>(&failed) else {
        panic!("{failed}")
    };
    assert_eq!((t.stop, t.error.as_deref()), (TraceStop::Error, Some("permission")));
}

/// Task 0626: a set in `meta.json` and a `signals` event in the middle of a session are read back as they
/// were written, and the lines on both sides of the event too.
#[test]
fn a_signals_event_in_the_middle_of_a_session_keeps_its_place() {
    let tmp = tempfile::tempdir().unwrap();
    let meta = SessionMeta { signals: Some(signals()), ..crate::synth::meta("s", at()) };
    let mut s = crate::synth::SynthSession::create(tmp.path(), &meta, at()).unwrap();
    let mut later = signals();
    later.missing.insert(Signal::WifiId, SignalMissing::Permission);
    let events = [EventKind::Note { text: text() }, EventKind::Signals(later), EventKind::SuspendGap { secs: 1.0 }];
    for (i, ev) in (1..).zip(&events) {
        s.write(at() + chrono::TimeDelta::seconds(i), vec![Record::Event(ev.clone())]);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();

    let read: Vec<Record> = crate::read::iter(&dir, Stream::Events).map(|e| e.rec).collect();
    assert_eq!(read, events.map(Record::Event));
    let stored: SessionMeta = crate::read::read_json_file(&dir.join(crate::META_FILE)).unwrap();
    assert_eq!(stored.signals, Some(signals()), "the event does not change the set of the start");
}

/// An unset value would hide its field from the list (`skip_serializing_if`).
#[test]
fn the_samples_set_every_field() {
    for sample in records().iter().map(|r| format!("{r:?}")).chain([format!("{:?}", meta())]) {
        for unset in ["None", "false", "[]", "{}"] {
            assert!(!sample.contains(unset), "set every field in crates/lw-store/src/compat_tests.rs ({unset}): {sample}");
        }
    }
}

/// Names every variant of an enum: a new one does not compile until it is here, and then fails
/// until a sample has it.
macro_rules! every_variant {
    ($samples:expr, $($variant:pat => $name:literal),+ $(,)?) => {{
        let seen: BTreeSet<&str> = $samples.iter().map(|s| match s { $($variant => $name),+ }).collect();
        let missing: Vec<&str> = [$($name),+].into_iter().filter(|n| !seen.contains(n)).collect();
        assert!(missing.is_empty(), "add a sample to crates/lw-store/src/compat_tests.rs for: {missing:?}");
    }};
}

#[test]
fn the_samples_have_every_record_and_event_kind() {
    use Record as R;
    every_variant!(records(),
        R::Sample(_) => "sample", R::Event(_) => "event", R::Wifi(_) => "wifi", R::Survey { .. } => "survey",
        R::ChannelLoad(_) => "channel_load", R::Scan(_) => "scan", R::Speed(_) => "speed",
        R::Heartbeat { .. } => "heartbeat", R::Host(_) => "host", R::Router(_) => "router", R::Lan(_) => "lan",
        R::Unknown => "unknown",
        R::Counters(_) => "counters",
    );
    use EventKind as E;
    let events: Vec<EventKind> = path_events().into_iter().chain(run_events()).collect();
    every_variant!(events,
        E::Start { .. } => "start", E::Stop { .. } => "stop", E::StateChange { .. } => "state_change",
        E::VerdictChange { .. } => "verdict_change", E::LinkChange { .. } => "link_change", E::Roam { .. } => "roam",
        E::ChannelChange { .. } => "channel_change", E::ClockJump { .. } => "clock_jump",
        E::SuspendGap { .. } => "suspend_gap", E::DroppedRecords { .. } => "dropped_records",
        E::TaskRestart { .. } => "task_restart", E::DiskPressure { .. } => "disk_pressure", E::Note { .. } => "note",
        E::Reconnect { .. } => "reconnect", E::WifiDisconnect { .. } => "wifi_disconnect",
        E::HostAlert { .. } => "host_alert", E::Security { .. } => "security", E::NetworkInfo { .. } => "network_info",
        E::Rtnl(_) => "rtnl",
        E::DhcpLease { .. } => "dhcp_lease",
        E::Uevent(_) => "uevent",
        E::NetworkChange(_) => "network_change",
        E::Unknown => "unknown",
        E::Retention(_) => "retention",
        E::LogFact(_) => "log_fact",
        E::Readiness { .. } => "readiness",
        E::EvidenceLevel(_) => "evidence_level",
        E::PathTrace(_) => "path_trace",
        E::Pmtu(_) => "pmtu",
        E::Mark(_) => "mark",
        E::Manager(_) => "manager",
        E::PublicAddr(_) => "public_addr",
        E::Signals(_) => "signals",
        E::ReaderState(_) => "reader_state",
        E::RadioNotice(_) => "radio_notice",
    );
}
