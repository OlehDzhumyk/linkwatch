//! Network evidence of one incident: what the router, the access point, the cable and the other
//! paths show, independent of the host. Gives the likely network causes, the confidence, and the
//! test "does independent evidence contradict this host suspect?".

use super::candidates::Candidate;
use super::{Attribution, Confidence, DnsFacts, Evidence, Finding, IncidentFacts, Msg, NetworkCause, Strength, Suspect, busy};
use crate::classify::limits::{DNS_ALL_MIN_CLASSES, DNS_CLASS_FAILS_MIN};
use crate::model::DnsClass;
use crate::model::IfaceRole;

pub(super) struct NetworkSignals {
    /// Likely network causes, strongest first.
    pub causes: Vec<NetworkCause>,
    /// Confidence of a network result without a host suspect.
    pub confidence: Confidence,
    /// Independent of the host: the router acted.
    router_side: bool,
    /// Independent of the host: the access point acted.
    ap_side: bool,
    /// Independent of the host: the cable dropped.
    cable_side: bool,
    /// Another path failed at the same time.
    other_failed: bool,
    /// Number of other failed paths without the host's own heavy traffic.
    other_clean: usize,
}

impl NetworkSignals {
    /// Does independent evidence contradict suspect `c`?
    pub(super) fn contradicts(&self, c: &Candidate) -> bool {
        if self.router_side {
            return true;
        }
        if self.cable_side && (c.iface_only || c.strength == Strength::Weak) {
            return true;
        }
        match c.suspect {
            Suspect::SpeedTest => self.other_failed,
            Suspect::SelfTraffic => self.other_clean > 0 || self.ap_side,
            Suspect::Scan | Suspect::PowerSave => self.other_failed || self.ap_side,
            // A weak hint (throttling, low memory, a few late ticks) does not outweigh an
            // independent path failing at the same time.
            _ if c.iface_only || c.strength == Strength::Weak => self.other_failed,
            _ => false,
        }
    }
}

fn hint(causes: &mut Vec<NetworkCause>, evidence: &mut Vec<Evidence>, c: NetworkCause, m: Msg) {
    causes.push(c);
    evidence.push(Evidence { suspect: None, explains_s: 0.0, host: false, msg: m });
}

/// Collects the network evidence lines (appended to `evidence`) and the signals that grade them.
pub(super) fn collect(f: &IncidentFacts, evidence: &mut Vec<Evidence>) -> NetworkSignals {
    let wifi = f.role == IfaceRole::Wifi;
    let router_hit = f.router_hit && !f.clock_unsynced;
    let mut causes = Vec::new();
    router_and_link_hints(f, wifi, &mut causes, evidence);
    wifi_quality_hints(f, wifi, &mut causes, evidence);
    let other_clean = f.other_failed.iter().filter(|o| !o.self_traffic).count();
    other_path_evidence(f, evidence);
    router_log_and_ap(f, wifi, router_hit, &mut causes, evidence);
    // The DNS class is direct evidence of a DNS episode: its cause goes first (task 0224).
    if let Some((c, m)) = f.dns.as_ref().and_then(dns_cause) {
        causes.insert(0, c);
        evidence.push(Evidence { suspect: None, explains_s: 0.0, host: false, msg: m });
    }
    // A change that only a poll saw has no exact time: the last cause, never the first (review f10).
    if f.channel_switch_hint && !f.channel_switch_near && wifi {
        hint(&mut causes, evidence, NetworkCause::ChannelSwitch, channel_switch_msg());
    }
    let router_side = router_hit || f.router_reboot_near || f.router_wan_down_near;
    let ap_side = wifi && (f.ap_disconnect || f.channel_switch_near);
    let cable_side = !wifi && f.carrier_loss_near;
    // A WAN uptime reset is a reconnect of the WAN, not a reboot of the router (task 0541): it
    // still contradicts host suspects, but alone it gives Medium, not High.
    let router_acted = router_hit || f.router_wan_down_near;
    // Another path that failed too makes the network sure, but not when no path tells the router
    // from the connection behind it (ADR 0027): then only a fact of the router gives High.
    let others = !f.other_failed.is_empty();
    let confidence = if (others && !f.layer_open) || router_acted || ap_side || cable_side {
        Confidence::High
    } else if others || f.comparable_paths > 0 || f.router_reboot_near {
        Confidence::Medium
    } else {
        Confidence::Low
    };
    NetworkSignals { causes, confidence, router_side, ap_side, cable_side, other_failed: others, other_clean }
}

fn router_and_link_hints(f: &IncidentFacts, wifi: bool, causes: &mut Vec<NetworkCause>, evidence: &mut Vec<Evidence>) {
    if f.router_reboot_near {
        // `NewUptime` of UPnP is the uptime of the WAN connection (task 0541). The code and the
        // cause key stay for old reports and the UI.
        let m =
            crate::msg!("a_router_reboot", "The router's internet connection (WAN) reconnected at this time (its WAN uptime went back).");
        hint(causes, evidence, NetworkCause::RouterReboot, m);
    }
    if f.router_wan_down_near {
        let m = crate::msg!("a_router_wan_down", "The router reported its internet line (WAN) down.");
        hint(causes, evidence, NetworkCause::RouterWanDown, m);
    }
    if f.carrier_loss_near && !wifi {
        let m = crate::msg!("a_carrier_loss", "The cable lost carrier: check the cable, the port and the network card.");
        hint(causes, evidence, NetworkCause::CarrierLoss, m);
    }
    if f.channel_switch_near && wifi {
        hint(causes, evidence, NetworkCause::ChannelSwitch, channel_switch_msg());
    }
    if f.roam_near && wifi {
        hint(causes, evidence, NetworkCause::Roam, crate::msg!("a_roam", "The device roamed to another access point."));
    }
    if f.no_ip {
        hint(causes, evidence, NetworkCause::Dhcp, crate::msg!("a_dhcp", "The path had a link but no address (DHCP)."));
    }
}

/// The DNS cause of a `dns_down` incident from its queries per server class (task 0224), with
/// its evidence line. The one place of this rule. A class fails with
/// [`DNS_CLASS_FAILS_MIN`] failed queries and more failures than answers: the episode lasts until
/// every failed class answers again, so the answer of a class that recovered first falls in it. A
/// class works with one answer; a class without queries is unknown, never good.
/// - `dns_provider`: the provider fails and a public server works (the router may fail too: it
///   relays to the provider).
/// - `dns_provider` via the router relay (review r1 f4, r2 f1 and f3): the router fails with a
///   SERVFAIL majority (at least [`DNS_CLASS_FAILS_MIN`], more than half of its failures), and
///   either the provider fails too, or no provider class was asked and a public server works. The
///   relay answers, so its upstream (the provider) fails.
/// - A class that never answered in the session is not in the facts (`stages::dns_tally`): it is
///   unknown, so a network that blocks public DNS does not turn a provider outage into `dns_all`.
/// - `dns_router`: the router fails, the provider does not fail, and the provider or a public
///   server works. A timeout or REFUSED of the router is the router when the provider class
///   answered. Without a provider class (no answer from another assigned DNS server was counted:
///   the lease may name only the gateway, or its other servers never answered) the line names the
///   router or the provider DNS behind it (task 0489): a relay can time out when its upstream does.
/// - The provider class holds the servers of the lease, and a lease can name a public resolver:
///   no line calls them "the provider's" (task 0489).
/// - `dns_all`: every measured class fails, at least [`DNS_ALL_MIN_CLASSES`] of them, while TCP to
///   the internet answered. The `dns_down` state needs an ICMP or a TCP answer; this rule needs
///   TCP.
fn dns_cause(d: &DnsFacts) -> Option<(NetworkCause, Msg)> {
    let tally = |c: DnsClass| d.classes.of(c);
    let fails = |c: DnsClass| tally(c).fail >= DNS_CLASS_FAILS_MIN && tally(c).fail > tally(c).ok;
    let works = |c: DnsClass| tally(c).ok > 0;
    let counts = |c: DnsClass| format!("{}/{}", tally(c).fail, tally(c).ok + tally(c).fail);
    let (router, provider, public) = (counts(DnsClass::Router), counts(DnsClass::Provider), counts(DnsClass::Public));
    let measured: Vec<DnsClass> = DnsClass::ALL.into_iter().filter(|c| !tally(*c).is_empty()).collect();
    if fails(DnsClass::Provider) && works(DnsClass::Public) {
        let m = crate::msg!(
            "a_dns_provider",
            "The assigned DNS servers (from the DHCP lease) failed ({provider} queries) while a public DNS server answered ({public} failed).",
            provider = provider,
            public = public
        );
        return Some((NetworkCause::DnsProvider, m));
    }
    let servfail = d.router_servfail >= DNS_CLASS_FAILS_MIN && d.router_servfail * 2 > tally(DnsClass::Router).fail;
    let upstream = fails(DnsClass::Provider) || (tally(DnsClass::Provider).is_empty() && works(DnsClass::Public));
    if fails(DnsClass::Router) && servfail && upstream {
        let m = crate::msg!(
            "a_dns_provider_relay",
            "The router's DNS relay answered SERVFAIL ({servfail} of {router} queries): the relay works and the provider DNS behind it failed (assigned {provider}, public {public} failed).",
            servfail = d.router_servfail.to_string(),
            router = router,
            provider = provider,
            public = public
        );
        return Some((NetworkCause::DnsProvider, m));
    }
    if fails(DnsClass::Router) && tally(DnsClass::Provider).is_empty() && works(DnsClass::Public) {
        let m = crate::msg!(
            "a_dns_router_or_upstream",
            "The router's DNS failed ({router} queries) while a public DNS server answered ({public} failed), and no answer from another assigned DNS server was counted: the router or the provider DNS behind it failed.",
            router = router,
            public = public
        );
        return Some((NetworkCause::DnsRouter, m));
    }
    if fails(DnsClass::Router) && !fails(DnsClass::Provider) && (works(DnsClass::Provider) || works(DnsClass::Public)) {
        let m = crate::msg!(
            "a_dns_router",
            "The router's DNS failed ({router} queries) while other DNS servers answered (assigned {provider}, public {public} failed).",
            router = router,
            provider = provider,
            public = public
        );
        return Some((NetworkCause::DnsRouter, m));
    }
    let all_fail = measured.len() >= DNS_ALL_MIN_CLASSES && measured.iter().all(|c| fails(*c));
    (all_fail && d.tcp_ok > 0).then(|| {
        let m = crate::msg!(
            "a_dns_all",
            "Every DNS server failed (router {router}, assigned {provider}, public {public}) while the internet answered: port 53 is blocked or intercepted.",
            router = router,
            provider = provider,
            public = public
        );
        (NetworkCause::DnsAll, m)
    })
}

fn channel_switch_msg() -> Msg {
    crate::msg!("a_channel_switch", "The Wi-Fi channel changed (radar detection or the router moved channel).")
}

fn wifi_quality_hints(f: &IncidentFacts, wifi: bool, causes: &mut Vec<NetworkCause>, evidence: &mut Vec<Evidence>) {
    if wifi && f.signal_dbm.is_some_and(crate::limits::is_weak_signal) {
        let dbm = format!("{:.0}", f.signal_dbm.unwrap_or_default());
        hint(causes, evidence, NetworkCause::WeakSignal, crate::msg!("a_weak_signal", "The Wi-Fi signal was weak ({dbm} dBm).", dbm = dbm));
    }
    if let Some(cause) = busy::of(f).and_then(|b| b.cause) {
        hint(causes, evidence, NetworkCause::BusyChannel, cause);
    }
}

fn other_path_evidence(f: &IncidentFacts, evidence: &mut Vec<Evidence>) {
    if f.other_failed.is_empty() {
        return;
    }
    let names: Vec<&str> = f.other_failed.iter().map(|o| o.iface.as_str()).collect();
    evidence.push(Evidence {
        suspect: None,
        explains_s: 0.0,
        host: false,
        msg: crate::msg!("a_other_path", "{ifs} failed at the same time.", ifs = names.join(", ")),
    });
}

/// The router log line goes first among the causes; the access point disconnect goes after the
/// router causes.
fn router_log_and_ap(f: &IncidentFacts, wifi: bool, router_hit: bool, causes: &mut Vec<NetworkCause>, evidence: &mut Vec<Evidence>) {
    if router_hit {
        causes.insert(0, NetworkCause::RouterLog);
        evidence.push(Evidence {
            suspect: None,
            explains_s: 0.0,
            host: false,
            msg: crate::msg!("a_router_log", "The router log has an event at this time."),
        });
    }
    if f.ap_disconnect && wifi {
        let at = causes
            .iter()
            .position(|c| !matches!(c, NetworkCause::RouterLog | NetworkCause::RouterReboot | NetworkCause::RouterWanDown))
            .unwrap_or(causes.len());
        causes.insert(at, NetworkCause::ApDisconnect);
        evidence.push(Evidence {
            suspect: None,
            explains_s: 0.0,
            host: false,
            msg: crate::msg!("a_ap_disconnect", "The access point disconnected this device (or the association timed out)."),
        });
    }
}

/// No host effect applies: the result is `Network`.
pub(super) fn network_only(net: NetworkSignals, evidence: Vec<Evidence>, d: f64) -> Finding {
    // Only a single path with nothing independent needs the hint; a healthy second path
    // already makes the network result plausible.
    let flip = (net.confidence == Confidence::Low).then(|| {
        crate::msg!("a_flip_unconfirmed", "Nothing independent confirms it: a second path or the router log would make this certain.")
    });
    Finding {
        attribution: Attribution::Network,
        confidence: net.confidence,
        host_s: 0.0,
        network_s: d,
        main_suspect: None,
        evidence,
        flip,
        network_causes: net.causes,
        blinded: Vec::new(),
        dns_classes: None,
    }
}

#[cfg(test)]
mod tests;
