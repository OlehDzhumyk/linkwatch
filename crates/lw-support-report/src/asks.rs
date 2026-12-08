//! The words of the asks and the security notes. Which ask the evidence gives, its severity and
//! its reader are in `lw_core::pack_rules`.

use super::facts::PackFacts;
use super::incident_rows::{self, AskStamps};
use super::points::SupportPointRow;
use super::redact::Redactor;
use super::{AskSeverity, SupportAsk, SupportAudience, SupportInput, SupportLang, SupportOpts, i18n};
use lw_core::pack_rules::{self, Ask, AskEvidence, AskKind, Audience, Severity};

impl From<SupportAudience> for Audience {
    fn from(a: SupportAudience) -> Self {
        match a {
            SupportAudience::Isp => Self::Isp,
            SupportAudience::Landlord => Self::Landlord,
            SupportAudience::Admin => Self::Admin,
        }
    }
}

/// The evidence that the words of an ask quote.
pub(super) struct AskWords<'a, 's> {
    pub(super) lang: SupportLang,
    pub(super) input: &'a SupportInput<'a>,
    pub(super) f: &'a PackFacts<'s>,
    pub(super) points: &'a [SupportPointRow],
    pub(super) stamps: &'a AskStamps,
    pub(super) has_docsis: bool,
    pub(super) host_continuous_uptime: bool,
}

/// The summary, the rationale and the quoted times of one ask.
type Words = (&'static str, String, String, Vec<String>);

impl AskWords<'_, '_> {
    pub(super) fn ask(&self, due: &Ask) -> SupportAsk {
        let (code, summary, rationale, evidence_timestamps) = self.words(due.kind);
        SupportAsk {
            code: code.into(),
            severity: match due.severity {
                Severity::Critical => AskSeverity::Critical,
                Severity::High => AskSeverity::High,
                Severity::Medium => AskSeverity::Medium,
                Severity::Info => AskSeverity::Info,
            },
            target: match due.target {
                Audience::Isp => SupportAudience::Isp,
                Audience::Landlord => SupportAudience::Landlord,
                Audience::Admin => SupportAudience::Admin,
            },
            summary,
            rationale,
            evidence_timestamps,
        }
    }

    fn words(&self, kind: AskKind) -> Words {
        let (lang, f) = (self.lang, self.f);
        let (code, summary, rationale, times): (_, &str, String, _) = match kind {
            AskKind::IspAccessLine => return self.isp_line(),
            AskKind::RogueDhcp => ("local_rogue_dhcp", i18n::ask_rogue_dhcp_sum(lang), i18n::ask_rogue_dhcp_rat(lang).into(), Vec::new()),
            AskKind::Router => (
                "replace_or_inspect_router",
                i18n::ask_router_sum(lang),
                i18n::ask_router_rat(lang, count(self.stamps.router()), f.router_resets, self.host_continuous_uptime),
                incident_rows::quoted(self.stamps.router()),
            ),
            AskKind::Dns => (
                "dns_resolver_check",
                i18n::ask_dns_sum(lang),
                self.with_dns_classes(i18n::ask_dns_rat(lang, count(self.stamps.dns())), &self.dns_causes().classes),
                incident_rows::quoted(self.stamps.dns()),
            ),
            AskKind::DnsRouter => (
                "dns_router_check",
                i18n::ask_dns_router_sum(lang),
                self.with_dns_classes(i18n::ask_dns_router_rat(lang, count(self.stamps.dns_router())), &self.dns_causes().router_classes),
                incident_rows::quoted(self.stamps.dns_router()),
            ),
            AskKind::Bufferbloat => (
                "sqm_or_bridge_mode",
                i18n::ask_bufferbloat_sum(lang),
                i18n::ask_bufferbloat_rat(lang, f.loaded_rtt_peak, f.idle_rtt_med, f.total_load_incidents),
                incident_rows::first_quoted(&f.load_eps_ts),
            ),
            AskKind::EveningCongestion => (
                "isp_evening_congestion",
                i18n::ask_evening_congestion_sum(lang),
                i18n::ask_evening_congestion_rat(lang).into(),
                Vec::new(),
            ),
            AskKind::LandlordWiredAp => ("landlord_wired_hallway_ap", i18n::ask_landlord_poe_sum(lang), self.wired_ap(), Vec::new()),
            AskKind::LandlordNoRepeaters => (
                "landlord_avoid_wireless_repeaters",
                i18n::ask_landlord_no_repeater_sum(lang),
                i18n::ask_landlord_no_repeater_rat(lang).into(),
                Vec::new(),
            ),
            AskKind::AdminWifi => (
                "admin_wifi_channel_placement",
                i18n::ask_admin_wifi_sum(lang),
                i18n::ask_admin_wifi_rat(lang, f.worst_signal, f.max_retry_rate),
                Vec::new(),
            ),
            AskKind::FirmwareHardening => {
                let rationale = hardening_rationale(self.input, lang);
                ("admin_firmware_hardening", i18n::ask_sec_hardening_sum(lang), rationale, Vec::new())
            }
        };
        (code, summary.into(), rationale, times)
    }

    fn isp_line(&self) -> Words {
        let (summary, rationale, times) = incident_rows::isp_line_words(self.lang, self.stamps, self.has_docsis);
        ("isp_check_access_line", summary, rationale, times)
    }

    /// The `dns` incidents of the pack by their DNS cause (task 0224).
    fn dns_causes(&self) -> pack_rules::DnsCauses {
        pack_rules::DnsCauses::from_sessions(self.input.sessions)
    }

    /// A DNS rationale with the failed queries per server class of its own incidents
    /// (`classes`), when the queries have a class.
    fn with_dns_classes(&self, rationale: String, classes: &lw_model::DnsClassCounts) -> String {
        let line = i18n::dns_classes_line(self.lang, classes);
        if line.is_empty() { rationale } else { format!("{rationale} {line}") }
    }

    /// The walls and the loss of the worst point, for the access point ask.
    fn wired_ap(&self) -> String {
        let max_walls = self.points.iter().filter_map(|p| p.walls_crossed).max();
        let max_loss = self.points.iter().filter_map(|p| p.obstacle_loss_db).reduce(f64::max);
        i18n::ask_landlord_poe_rat(self.lang, max_walls, max_loss)
    }
}

/// The incident count of an ask: the length of its evidence (task 0176), never a second count.
fn count(evidence: Option<&AskEvidence<String>>) -> u32 {
    evidence.map_or(0, AskEvidence::incidents)
}

/// The risky ports and the CVE counts, as the hardening ask and the security notes say them.
fn hardening_rationale(input: &SupportInput<'_>, lang: SupportLang) -> String {
    let ports = input.router_audit.into_iter().flat_map(|a| &a.ports);
    let port_list: Vec<String> =
        ports.filter(|p| pack_rules::is_risky_port(p.open, &p.risk)).map(|p| format!("{}/{}", p.service, p.port)).collect();
    let cve_total = input.cve.map_or(0, |c| c.total);
    let cve_kevs = input.cve.map_or(0, |c| c.kev_count);
    i18n::ask_sec_hardening_rat(lang, &port_list, cve_total, cve_kevs)
}

/// Security & hardware audit findings (S7). `hardening`: the pack has the hardening ask.
pub(super) fn security_notes(input: &SupportInput<'_>, opts: &SupportOpts, redactor: &Redactor, hardening: bool) -> Vec<String> {
    let lang = opts.lang;
    let mut notes = Vec::new();
    if hardening {
        notes.push(redactor.text(&hardening_rationale(input, lang)));
    } else if pack_rules::passive_scope_only(opts.audience.into(), input.router_audit.is_some()) {
        notes.push(i18n::sec_passive_scope_only(lang).into());
    }
    for s in input.sessions {
        for ev in &s.report.security_events {
            notes.push(redactor.text(ev));
        }
    }
    notes
}
