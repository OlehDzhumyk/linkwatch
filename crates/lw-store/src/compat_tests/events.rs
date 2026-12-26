//! A sample of each event kind with every field set. No literal here has `..`.

use super::sample::link;
use super::*;

/// The events about one path or the radio.
pub(super) fn path_events() -> Vec<EventKind> {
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
pub(super) fn run_events() -> Vec<EventKind> {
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
        RouterFacts(router_facts()),
        ReplyTtl(crate::model::ReplyTtl {
            iface: text(),
            probe: crate::model::EchoKind::Gw,
            index: 1,
            tick: at(),
            ttl: 1,
            before: Some(1),
            left_out: Some(1),
        }),
        LateReply(crate::model::LateReply {
            iface: text(),
            probe: crate::model::EchoKind::Gw,
            index: 1,
            tick: at(),
            rtt_ms: 1.5,
            left_out: Some(1),
        }),
    ]
}

fn router_facts() -> crate::model::RouterFactsEvent {
    use crate::model::NoFactCause::*;
    crate::model::RouterFactsEvent {
        iface: Some(text()),
        nat: Some(true),
        connection: Some(crate::model::RouterConnection::Routed),
        idle_disconnect_s: Some(1),
        port_rules: Some(64),
        port_rules_at_least: true,
        ipv6_firewall: Some(true),
        ipv6_pinholes: Some(true),
        restart_number: Some(1),
        no_value: crate::model::NoFacts {
            outside_addr: Some(Refused),
            nat: Some(NotOffered),
            connection: Some(NoValue),
            idle_disconnect_s: Some(NoAnswer),
            port_rules: Some(NotAsked),
            ipv6_firewall: Some(Refused),
            ipv6_pinholes: Some(Refused),
            restart_number: Some(NotOffered),
        },
    }
}
