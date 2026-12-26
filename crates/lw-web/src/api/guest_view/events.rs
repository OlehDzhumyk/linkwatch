//! The guest rules of the events: what a reader that is not the owner loses of each event kind.
//! Every kind and every field is named, with no `_` arm and no `..` (see the parent module).

use super::meta::drop_network_addresses;
use super::{hide_addresses, scrub_in_place};
use crate::api::guest_names::GuestNames;
use crate::model::{
    DhcpLeaseEvent, EventKind, EvidenceLevelEvent, LateReply, LeaseHost, LeaseInfo, LogFact, ManagerEvent, Mark, NetworkChange, PathTrace,
    PmtuEvent, PmtuSize, PublicAddrEvent, RadioNoticeEvent, ReaderStateEvent, ReplyTtl, RetentionDeletion, RetentionEvent,
    RouterFactsEvent, RtnlEvent, SignalSet, TraceHop, UeventEvent,
};
use std::net::Ipv4Addr;

pub(super) fn strip_event(ev: &mut EventKind, names: &GuestNames) {
    match ev {
        EventKind::PathTrace(t) => strip_trace(t),
        EventKind::Mark(Mark { id: _, at: _, source: _, note, late: _ }) => *note = None, // person text
        // Task 0225: a guest never compares public addresses.
        EventKind::PublicAddr(PublicAddrEvent { iface: _, source: _, hash, class: _ }) => hash.clear(),
        EventKind::RouterFacts(f) => strip_router_facts(f),
        EventKind::LinkChange { iface: _, from, to } => [from, to].into_iter().for_each(hide_addresses),
        EventKind::DhcpLease(d) => drop_lease_addresses(d),
        EventKind::NetworkInfo { fingerprint } => drop_network_addresses(fingerprint),
        EventKind::Roam { iface: _, from_bssid, to_bssid, not_before: _ } => (*from_bssid, *to_bssid) = (None, None),
        EventKind::Reconnect { iface: _, bssid, not_before: _ }
        // `reason` is the name of `reason_code`.
        | EventKind::WifiDisconnect { iface: _, bssid, reason_code: _, reason: _, by_ap: _, timed_out: _ } => *bssid = None,
        // Free text: a note can name the ISP hop ("isp hop <addr> (was <prev>)"). No UI reads it.
        EventKind::Note { text } => text.clear(),
        // Free text: the gateway, its MACs, the DHCP and DNS servers, our SSID, a BSSID. The
        // detector, the severity and the interface stay.
        EventKind::Security { detector: _, severity: _, iface: _, detail } => detail.clear(),
        // Free text of the kernel and of an error: it can hold an address or a MAC (task 0491). The
        // form rule takes those; the rest stays, so a guest still reads what failed.
        EventKind::HostAlert { alert: _, detail: text, iface: _, cause: _ } | EventKind::TaskRestart { task: _, error: text } => {
            scrub_in_place(text);
        }
        // As stored: a guest saw these before task 0486; they are times, counts, states and codes
        // of the path or of the service. They hold no address, network name or model.
        // The boot ids are identifiers: a random value of the kernel for one boot. They stay
        // because the UI compares the two to say "the computer restarted".
        EventKind::Start { version: _, gap_s: _, boot_id: _, prev_boot_id: _ }
        | EventKind::Stop { reason: _ }
        | EventKind::StateChange { iface: _, from: _, to: _, prev_duration_s: _ }
        | EventKind::VerdictChange { from: _, to: _, prev_duration_s: _, host_stalled: _ }
        | EventKind::ChannelChange { iface: _, from_mhz: _, to_mhz: _, not_before: _ }
        | EventKind::ClockJump { wall_delta_s: _, mono_delta_s: _ }
        | EventKind::SuspendGap { secs: _ }
        | EventKind::DroppedRecords { count: _ }
        | EventKind::DiskPressure { free_bytes: _, mode: _ }
        | EventKind::Readiness { level: _ }
        // The path and the step of the rule that decided, not the network.
        | EventKind::NetworkChange(NetworkChange { iface: _, step: _ })
        // The hash of the gateway MAC has a random key of one listener run.
        | EventKind::Rtnl(RtnlEvent { change: _, iface: _, family: _, gateway_mac_hash: _, lost: _ })
        | EventKind::Uevent(UeventEvent { action: _, subsystem: _, iface: _, driver: _, lost: _ })
        | EventKind::LogFact(LogFact { template: _, at: _, driver: _, iface: _, role: _, reason_code: _, why: _ })
        | EventKind::EvidenceLevel(EvidenceLevelEvent { level: _, configured: _, until: _, why: _, not_met: _ })
        // Task 0626: codes only (a platform, signal names, reasons). A guest sees the set: it says
        // what this report cannot know.
        | EventKind::Signals(SignalSet { platform: _, given: _, missing: _ })
        // Task 0667: codes, counts and a time. The DNS servers are two counts, never an address.
        | EventKind::ReaderState(ReaderStateEvent {
            reader: _, iface: _, state: _, why: _, changes: _, since: _, left_out_ipv6: _, left_out_port: _,
        })
        // Task 0649: codes and counts of the radio link, without an address or a name of a network.
        | EventKind::RadioNotice(RadioNoticeEvent { notice: _, iface: _, packets: _, of: _, lost: _ })
        // Task 0668: numbers and a place in the config, without the address of the target.
        | EventKind::LateReply(LateReply { iface: _, probe: _, index: _, tick: _, rtt_ms: _, left_out: _ })
        | EventKind::ReplyTtl(ReplyTtl { iface: _, probe: _, index: _, tick: _, ttl: _, before: _, left_out: _ })
        // `Unknown` holds no field.
        | EventKind::Unknown => {}
        EventKind::Manager(m) => keep_manager(m),
        EventKind::Retention(r) => strip_retention(r, names),
        EventKind::Pmtu(p) => keep_pmtu(p),
    }
}

/// The addresses of the hops go. The target goes (task 0540 f10: a LAN host or the ISP hop). The
/// class of each hop and the results stay.
fn strip_trace(t: &mut PathTrace) {
    let PathTrace { iface: _, trigger: _, onset: _, state: _, target, stop: _, duration_ms: _, hops, error: _ } = t;
    *target = Ipv4Addr::UNSPECIFIED;
    for TraceHop { ttl: _, class: _, addr, sent: _, answered: _, kind: _, rtt_ms: _, other: _ } in hops {
        *addr = None;
    }
}

/// Task 0687: only the path stays. An open firewall, a count of open ports and the restart number tell a stranger
/// how to reach this home; the causes tell which of them the router has.
fn strip_router_facts(f: &mut RouterFactsEvent) {
    let RouterFactsEvent {
        iface: _,
        nat,
        connection,
        idle_disconnect_s,
        port_rules,
        port_rules_at_least,
        ipv6_firewall,
        ipv6_pinholes,
        restart_number,
        no_value,
    } = f;
    (*nat, *connection, *idle_disconnect_s, *port_rules, *port_rules_at_least) = (None, None, None, None, false);
    (*ipv6_firewall, *ipv6_pinholes, *restart_number, *no_value) = (None, None, None, Default::default());
}

/// The addresses of the DHCP server, the DNS servers and the server before; their roles stay.
fn drop_lease_addresses(d: &mut DhcpLeaseEvent) {
    let DhcpLeaseEvent { iface: _, lease, changed: _, prev_server, not_seen: _ } = d;
    if let Some(LeaseInfo { source: _, server, dns, start: _, lease_s: _, renew_s: _, rebind_s: _ }) = lease {
        server.iter_mut().chain(dns).for_each(drop_host_address);
    }
    prev_server.iter_mut().for_each(drop_host_address);
}

fn drop_host_address(h: &mut LeaseHost) {
    let LeaseHost { role: _, addr } = h;
    *addr = None;
}

/// As stored (task 0426): codes and a path of the run only, no D-Bus path, SSID or MAC.
fn keep_manager(m: &ManagerEvent) {
    let ManagerEvent {
        source: _,
        change: _,
        iface: _,
        role: _,
        new_state: _,
        old_state: _,
        reason: _,
        disconnect_reason: _,
        auth_status: _,
        assoc_status: _,
        roam_ms: _,
        state: _,
        why: _,
        lost: _,
    } = m;
}

/// The times and sizes stay; the id of a deleted session loses its point (task 0840).
fn strip_retention(r: &mut RetentionEvent, names: &GuestNames) {
    let RetentionEvent { clock: _, since: _, until: _, ahead_days: _, age_backlog_days: _, deleted, over_budget_bytes: _, ahead_at: _ } = r;
    for RetentionDeletion { session, day: _, rule: _, bytes: _, bundle: _ } in deleted {
        *session = names.session_id(session);
    }
}

/// As stored: the target is a role, the error a code.
fn keep_pmtu(p: &PmtuEvent) {
    let PmtuEvent { iface: _, trigger: _, target_role: _, sizes, error: _ } = p;
    for PmtuSize { size: _, sent: _, answered: _, local_emsgsize: _, frag_needed_mtu: _ } in sizes {}
}
