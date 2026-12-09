//! Which asks the evidence of a pack gives, with their severity and their reader (task 0367).
//! The pack writes the words and quotes the times.

use super::{FaultRules, RuleFacts, limits};
use crate::model::Verdict;
use serde::Serialize;

// Who a pack, or one of its asks, is for. The web API and the `--audience` flag name it in
// lower case. Plain comments: a doc comment would reach the generated `SupportAudience.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "SupportAudience"))]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    Isp,
    Landlord,
    Admin,
}

// How urgent an ask is. The TypeScript name is `AskSeverity` (a plain comment, as above).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "AskSeverity"))]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Critical,
    High,
    Medium,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskKind {
    RogueDhcp,
    IspAccessLine,
    Router,
    Dns,
    /// The router's DNS relay failed while the provider or a public server answered (task 0224).
    DnsRouter,
    Bufferbloat,
    EveningCongestion,
    LandlordWiredAp,
    LandlordNoRepeaters,
    AdminWifi,
    FirmwareHardening,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ask {
    pub kind: AskKind,
    pub severity: Severity,
    pub target: Audience,
}

impl Ask {
    const fn new(kind: AskKind, severity: Severity, target: Audience) -> Self {
        Self { kind, severity, target }
    }
}

/// Whether a port of the router audit is a risk that the hardening ask names.
#[must_use]
pub fn is_risky_port(open: bool, risk: &str) -> bool {
    open && matches!(risk, "high" | "warn")
}

/// Whether the security notes of a pack say that only passive checks ran: the admin reads the
/// pack and no router audit ran. The pack has no such note when it has the hardening ask.
#[must_use]
pub fn passive_scope_only(audience: Audience, router_audited: bool) -> bool {
    audience == Audience::Admin && !router_audited
}

/// Whether the loaded RTT peak (ms) shows bufferbloat: slow, and (when the idle RTT is known)
/// several times the idle RTT.
fn is_bufferbloat(loaded_peak_ms: f64, idle_ms: Option<f64>) -> bool {
    loaded_peak_ms >= limits::SLOW_LOADED_RTT_MS && idle_ms.is_none_or(|idle| loaded_peak_ms >= idle * limits::BUFFERBLOAT_RATIO)
}

/// The asks of a pack for `audience`, in the order the pack lists them.
#[must_use]
pub fn asks(f: &RuleFacts, r: &FaultRules, audience: Audience) -> Vec<Ask> {
    let mut out: Vec<Ask> = [rogue_dhcp(f), isp_access_line(f, r), router(f, r, audience)].into_iter().flatten().collect();
    out.extend(dns(f, r, audience).into_iter().flatten());
    out.extend([bufferbloat(f, r, audience), evening_congestion(f)].into_iter().flatten());
    out.extend(wifi(r, audience));
    out.extend(firmware_hardening(f));
    out
}

fn rogue_dhcp(f: &RuleFacts) -> Option<Ask> {
    f.rogue_dhcp.then_some(Ask::new(AskKind::RogueDhcp, Severity::Critical, Audience::Admin))
}

fn isp_access_line(f: &RuleFacts, r: &FaultRules) -> Option<Ask> {
    let evidence = f.incidents.isp() > 0 || (r.shared_or_line_corr && f.incidents.total() > 0);
    let applies = evidence && !r.wifi_only_fault && !r.load_only_fault && !r.network_mismatch;
    applies.then_some(Ask::new(AskKind::IspAccessLine, Severity::High, Audience::Isp))
}

fn router(f: &RuleFacts, r: &FaultRules, audience: Audience) -> Option<Ask> {
    let applies = (f.incidents.of(Verdict::RouterProblem) > 0 || f.router_resets > 0) && !r.network_mismatch;
    let target = if audience == Audience::Isp { Audience::Isp } else { Audience::Admin };
    applies.then_some(Ask::new(AskKind::Router, Severity::High, target))
}

/// The admin, or else the provider, who runs the resolvers.
fn admin_or_isp(audience: Audience) -> Audience {
    if audience == Audience::Admin { Audience::Admin } else { Audience::Isp }
}

/// The router ask for `dns_router` incidents (the router runs that relay, whoever reads the
/// pack); the resolver ask for the other `dns` incidents (provider, all classes, or no class).
fn dns(f: &RuleFacts, r: &FaultRules, audience: Audience) -> [Option<Ask>; 2] {
    if r.network_mismatch {
        return [None, None];
    }
    let total = f.incidents.of(Verdict::Dns);
    let router = (total > 0 && f.dns.router > 0).then_some(Ask::new(AskKind::DnsRouter, Severity::Medium, Audience::Admin));
    let others = f.dns.unnamed(total) + f.dns.provider + f.dns.all;
    let resolver = (total > 0 && others > 0).then_some(Ask::new(AskKind::Dns, Severity::Medium, admin_or_isp(audience)));
    [router, resolver]
}

fn bufferbloat(f: &RuleFacts, r: &FaultRules, audience: Audience) -> Option<Ask> {
    let applies = f.loaded_rtt_peak_ms.is_some_and(|l| is_bufferbloat(l, f.idle_rtt_ms)) || f.load_incidents > 0;
    let severity = if r.load_only_fault { Severity::Medium } else { Severity::Info };
    applies.then_some(Ask::new(AskKind::Bufferbloat, severity, admin_or_isp(audience)))
}

fn evening_congestion(f: &RuleFacts) -> Option<Ask> {
    f.evening.upstream_congestion(f.counted_wired).then_some(Ask::new(AskKind::EveningCongestion, Severity::Medium, Audience::Isp))
}

/// A wired AP for the landlord, or channel and placement for the admin. The provider gets Wi-Fi
/// asks only when something upstream failed too, or the fault is only on Wi-Fi.
fn wifi(r: &FaultRules, audience: Audience) -> Vec<Ask> {
    let applies = r.wifi_symptoms && (!r.no_upstream_outages || r.wifi_only_fault || audience != Audience::Isp);
    if !applies {
        Vec::new()
    } else if audience == Audience::Landlord || r.wifi_only_fault {
        vec![
            Ask::new(AskKind::LandlordWiredAp, Severity::High, Audience::Landlord),
            Ask::new(AskKind::LandlordNoRepeaters, Severity::Medium, Audience::Landlord),
        ]
    } else if audience == Audience::Admin {
        vec![Ask::new(AskKind::AdminWifi, Severity::Medium, Audience::Admin)]
    } else {
        Vec::new()
    }
}

fn firmware_hardening(f: &RuleFacts) -> Option<Ask> {
    let applies = f.risky_ports || f.known_cves;
    let severity = if f.exploited_cves || f.high_risk_ports { Severity::High } else { Severity::Medium };
    applies.then_some(Ask::new(AskKind::FirmwareHardening, severity, Audience::Admin))
}
