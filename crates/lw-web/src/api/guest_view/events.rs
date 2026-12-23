//! The guest rules of the events: what a reader that is not the owner loses of each event kind.
//! Every kind is named, with no `_` arm (see the parent module).

use super::{drop_network_addresses, hide_addresses, scrub_in_place};
use crate::model::{DhcpLeaseEvent, EventKind, LeaseHost};
use std::net::Ipv4Addr;

pub(super) fn strip_event(ev: &mut EventKind) {
    match ev {
        EventKind::PathTrace(t) => {
            t.hops.iter_mut().for_each(|h| h.addr = None);
            t.target = Ipv4Addr::UNSPECIFIED; // task 0540 f10: a LAN host or the ISP hop
        }
        EventKind::Mark(m) => m.note = None,
        EventKind::PublicAddr(p) => p.hash.clear(), // task 0225: a guest never compares public addresses
        EventKind::LinkChange { from, to, .. } => [from, to].into_iter().for_each(hide_addresses),
        EventKind::DhcpLease(d) => drop_lease_addresses(d),
        EventKind::NetworkInfo { fingerprint } => drop_network_addresses(fingerprint),
        EventKind::Roam { from_bssid, to_bssid, .. } => (*from_bssid, *to_bssid) = (None, None),
        EventKind::Reconnect { bssid, .. } | EventKind::WifiDisconnect { bssid, .. } => *bssid = None,
        // Free text: a note can name the ISP hop ("isp hop <addr> (was <prev>)"). No UI reads it.
        EventKind::Note { text } => text.clear(),
        // Free text: the gateway, its MACs, the DHCP and DNS servers, our SSID, a BSSID. The
        // detector, the severity and the interface stay.
        EventKind::Security { detail, .. } => detail.clear(),
        EventKind::Manager(_) => {} // task 0426: codes and a path of the run only (no D-Bus path, SSID or MAC)
        // Free text of the kernel and of an error: it can hold an address or a MAC (task 0491). The
        // form rule takes those; the rest stays, so a guest still reads what failed.
        EventKind::HostAlert { detail: text, .. } | EventKind::TaskRestart { error: text, .. } => scrub_in_place(text),
        // Task 0626: codes only (a platform, signal names, reasons). A guest sees the set: it says
        // what this report cannot know.
        EventKind::Signals(_) => {}
        // As stored: a guest saw these before task 0486; they hold no address, network name or
        // model. `Unknown` holds no field.
        EventKind::Start { .. }
        | EventKind::Stop { .. }
        | EventKind::StateChange { .. }
        | EventKind::VerdictChange { .. }
        | EventKind::ChannelChange { .. }
        | EventKind::ClockJump { .. }
        | EventKind::SuspendGap { .. }
        | EventKind::DroppedRecords { .. }
        | EventKind::DiskPressure { .. }
        | EventKind::Rtnl(_)
        | EventKind::Uevent(_)
        | EventKind::NetworkChange(_)
        | EventKind::Retention(_)
        | EventKind::LogFact(_)
        | EventKind::Readiness { .. }
        | EventKind::EvidenceLevel(_)
        | EventKind::Pmtu(_)
        | EventKind::Unknown => {}
    }
}

/// The addresses of the DHCP server, the DNS servers and the server before; their roles stay.
fn drop_lease_addresses(d: &mut DhcpLeaseEvent) {
    let lease = d.lease.iter_mut().flat_map(|l| l.server.iter_mut().chain(l.dns.iter_mut()));
    lease.chain(d.prev_server.iter_mut()).for_each(|h: &mut LeaseHost| h.addr = None);
}
