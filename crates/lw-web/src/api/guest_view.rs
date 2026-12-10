//! What a reader that is not the owner may see of a stored line (task 0483 f1, ADR 0017): a
//! `path_trace` event loses its hop addresses, and a `mark` event its note (task 0428, design
//! canary-mark-and-stats §1.2 rule 2). A sample or a `link_change` event loses the host's global
//! IPv6 address and the IPv6 gateway (task 0462: the address holds the home's delegated prefix).
//! A `dhcp_lease` event loses the addresses of its servers (task 0486: they name the ISP as the
//! trace hops do); the roles stay. A sample loses the DNS server address, a Wi-Fi station and a
//! scan their SSIDs and BSSIDs, a router sample its model, a roam, reconnect or Wi-Fi disconnect
//! event its BSSIDs, a `note` event its text, a `security` event its detail, and the network
//! fingerprint (a `network_info` event and `session.network` of `/api/status`) its gateway
//! address and MAC, BSSIDs and ISP hop (task 0486 r2 to r4, owner decision "strip now": they
//! name the home, the ISP or the router).
//! The owner keeps them (the ISP hop is shown to the owner already). Used by `/api/events`,
//! `/api/sessions/{id}/events`, the `/api/live` feed, `/api/status` and `/api/scan`. The other
//! routes (report, summary, support pack, compare, evidence, router audit) do not use it yet:
//! task 0491.
//!
//! Every record type and event kind is named below, with no `_` arm (task 0486): a new kind does
//! not compile until it is decided here.

use crate::Role;
use crate::live::LiveSnapshot;
use crate::model::{
    DhcpLeaseEvent, Envelope, EventKind, LeaseHost, Link6, LinkState, NetworkFingerprint, Record, RouterSample, Sample, ScanReport,
    WifiStation,
};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// `env` as `role` may see it. No copy when nothing is taken away.
pub(crate) fn for_role(env: &Envelope, role: Role) -> Cow<'_, Envelope> {
    if role == Role::Owner {
        return Cow::Borrowed(env);
    }
    let mut out = env.clone();
    strip(&mut out.rec);
    if out == *env { Cow::Borrowed(env) } else { Cow::Owned(out) }
}

/// `v` as a reader that is not the owner may see it, with `strip` applied; `None`: as stored.
fn copy_for<T: Clone + PartialEq>(v: &T, role: Role, strip: fn(&mut T)) -> Option<T> {
    if role == Role::Owner {
        return None;
    }
    let mut out = v.clone();
    strip(&mut out);
    (out != *v).then_some(out)
}

/// The last sample of a path as a reader that is not the owner may see it; `None`: as stored.
pub(crate) fn sample_for(s: &Sample, role: Role) -> Option<Sample> {
    copy_for(s, role, strip_sample)
}

/// The copies of the live state that `/api/status` and `/api/scan` give to `role` in place of the
/// stored values, by path name. Empty for the owner and where nothing is taken away.
#[derive(Default)]
pub(crate) struct LiveCopies {
    pub last: BTreeMap<String, Sample>,
    pub wifi: BTreeMap<String, WifiStation>,
    pub scan: BTreeMap<String, ScanReport>,
    pub router: Option<RouterSample>,
    /// `session.network` of the status.
    pub network: Option<NetworkFingerprint>,
}

impl LiveCopies {
    pub(crate) fn of(snap: &LiveSnapshot, role: Role) -> Self {
        if role == Role::Owner {
            return Self::default();
        }
        Self {
            last: by_name(&snap.ifaces, |i| i.last.as_ref().and_then(|s| sample_for(s, role))),
            wifi: by_name(&snap.ifaces, |i| i.wifi.as_ref().and_then(|w| copy_for(w, role, drop_network_ids))),
            scan: by_name(&snap.last_scan, |r| copy_for(r, role, strip_scan)),
            router: snap.router.as_ref().and_then(|r| copy_for(r, role, |r| r.model = None)),
            network: snap.session.as_ref().and_then(|m| m.network.as_ref()).and_then(|n| copy_for(n, role, drop_network_addresses)),
        }
    }
}

/// The values that `copy` gives, by the name of their path.
fn by_name<S, T>(m: &BTreeMap<String, S>, copy: impl Fn(&S) -> Option<T>) -> BTreeMap<String, T> {
    m.iter().filter_map(|(n, v)| copy(v).map(|c| (n.clone(), c))).collect()
}

/// Takes from `rec` every value that only the owner may see.
fn strip(rec: &mut Record) {
    match rec {
        Record::Sample(s) => strip_sample(s),
        Record::Event(ev) => strip_event(ev),
        Record::Wifi(w) => drop_network_ids(w),
        Record::Scan(r) => strip_scan(r),
        Record::Router(r) => r.model = None,
        // As stored: radio, speed, host and LAN counts hold no address, network name or model.
        Record::Survey { .. }
        | Record::ChannelLoad(_)
        | Record::Speed(_)
        | Record::Heartbeat { .. }
        | Record::Host(_)
        | Record::Lan(_)
        | Record::Counters(_)
        | Record::Unknown => {}
    }
}

/// The IPv6 addresses of the link and the address of the DNS server asked.
fn strip_sample(s: &mut Sample) {
    drop_v6_address(&mut s.link);
    if let Some(d) = s.dns.as_mut() {
        d.server = None;
    }
}

fn drop_network_ids(w: &mut WifiStation) {
    (w.ssid, w.bssid) = (None, None);
}

/// Every network of a scan loses its name and BSSID (the BSSID becomes empty: it is not optional).
fn strip_scan(r: &mut ScanReport) {
    for b in &mut r.bss {
        (b.ssid, b.bssid) = (None, String::new());
    }
}

fn strip_event(ev: &mut EventKind) {
    match ev {
        EventKind::PathTrace(t) => t.hops.iter_mut().for_each(|h| h.addr = None),
        EventKind::Mark(m) => m.note = None,
        EventKind::LinkChange { from, to, .. } => [from, to].into_iter().for_each(drop_v6_address),
        EventKind::DhcpLease(d) => drop_lease_addresses(d),
        EventKind::NetworkInfo { fingerprint } => drop_network_addresses(fingerprint),
        EventKind::Roam { from_bssid, to_bssid, .. } => (*from_bssid, *to_bssid) = (None, None),
        EventKind::Reconnect { bssid, .. } | EventKind::WifiDisconnect { bssid, .. } => *bssid = None,
        // Free text: a note can name the ISP hop ("isp hop <addr> (was <prev>)"). No UI reads it.
        EventKind::Note { text } => text.clear(),
        // Free text: the gateway, its MACs, the DHCP and DNS servers, our SSID, a BSSID. The
        // detector, the severity and the interface stay.
        EventKind::Security { detail, .. } => detail.clear(),
        // As stored: a guest saw these before task 0486. Not checked here: the free text of
        // `HostAlert.detail` and `TaskRestart.error` (task 0491). `Unknown` holds no field.
        EventKind::Start { .. }
        | EventKind::Stop { .. }
        | EventKind::StateChange { .. }
        | EventKind::VerdictChange { .. }
        | EventKind::ChannelChange { .. }
        | EventKind::ClockJump { .. }
        | EventKind::SuspendGap { .. }
        | EventKind::DroppedRecords { .. }
        | EventKind::TaskRestart { .. }
        | EventKind::DiskPressure { .. }
        | EventKind::HostAlert { .. }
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

/// The gateway address and MAC, the BSSIDs and the ISP hop. The subnet stays: a LAN prefix that
/// many homes share.
fn drop_network_addresses(f: &mut NetworkFingerprint) {
    *f = NetworkFingerprint { subnet: f.subnet.take(), ..NetworkFingerprint::default() };
}

/// Every IPv6 address of the link goes: the IPv6 part is cleared as a whole, so a later address
/// field goes too (fails closed). The flag of a failed DAD stays: it is an observer fact.
fn drop_v6_address(l: &mut LinkState) {
    l.v6 = Link6 { ipv6_dad_failed: l.v6.ipv6_dad_failed, ..Link6::default() };
}

/// The addresses of the DHCP server, the DNS servers and the server before; their roles stay.
fn drop_lease_addresses(d: &mut DhcpLeaseEvent) {
    let lease = d.lease.iter_mut().flat_map(|l| l.server.iter_mut().chain(l.dns.iter_mut()));
    lease.chain(d.prev_server.iter_mut()).for_each(|h: &mut LeaseHost| h.addr = None);
}
