//! The words of the asks and the security notes. Which ask the evidence gives, its severity and
//! its reader are in `lw_core::pack_rules`.

use super::facts::PackFacts;
use super::incident_rows::{self, AskStamps};
use super::points::SupportPointRow;
use super::redact::Redactor;
use super::{AskSeverity, SupportAsk, SupportAudience, SupportInput, SupportLang, SupportOpts, i18n};
use lw_core::pack_rules::{self, Ask, AskKind, Audience, FaultRules, RuleFacts, Severity};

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
    pub(super) facts: &'a RuleFacts,
    pub(super) f: &'a PackFacts<'s>,
    pub(super) rules: &'a FaultRules,
    pub(super) points: &'a [SupportPointRow],
    pub(super) stamps: &'a AskStamps,
    pub(super) has_docsis: bool,
    pub(super) host_continuous_uptime: bool,
}

/// The summary, the rationale and the quoted times of one ask.
type Words = (&'static str, String, String, Vec<String>);

impl AskWords<'_, '_> {
    pub(super) fn ask(&self, due: &Ask) -> SupportAsk {
        let (code, summary, rationale, evidence_timestamps) = match due.kind {
            AskKind::IspAccessLine => self.isp_line(),
            AskKind::RogueDhcp | AskKind::Router | AskKind::Dns | AskKind::Bufferbloat | AskKind::EveningCongestion => {
                self.line_words(due.kind)
            }
            AskKind::LandlordWiredAp | AskKind::LandlordNoRepeaters | AskKind::AdminWifi => self.wifi_words(due.kind),
            AskKind::FirmwareHardening => self.hardening(),
        };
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

    fn isp_line(&self) -> Words {
        let counts = [self.facts.isp_incidents(), self.facts.line_incidents];
        let (summary, rationale, times) = incident_rows::isp_line_words(self.lang, self.stamps, counts, self.has_docsis);
        ("isp_check_access_line", summary, rationale, times)
    }

    /// The asks about the line, the router and the network behind them.
    fn line_words(&self, kind: AskKind) -> Words {
        let (lang, f) = (self.lang, self.f);
        match kind {
            AskKind::RogueDhcp => {
                ("local_rogue_dhcp", i18n::ask_rogue_dhcp_sum(lang).into(), i18n::ask_rogue_dhcp_rat(lang).into(), Vec::new())
            }
            AskKind::Router => (
                "replace_or_inspect_router",
                i18n::ask_router_sum(lang).into(),
                i18n::ask_router_rat(lang, f.router_incidents, f.router_resets, self.host_continuous_uptime),
                self.stamps.router(),
            ),
            AskKind::Dns => {
                ("dns_resolver_check", i18n::ask_dns_sum(lang).into(), i18n::ask_dns_rat(lang, f.dns_incidents), self.stamps.dns())
            }
            AskKind::Bufferbloat => (
                "sqm_or_bridge_mode",
                i18n::ask_bufferbloat_sum(lang).into(),
                i18n::ask_bufferbloat_rat(lang, f.loaded_rtt_peak, f.idle_rtt_med, f.total_load_incidents),
                f.load_eps_ts.iter().take(5).cloned().collect(),
            ),
            _ => (
                "isp_evening_congestion",
                i18n::ask_evening_congestion_sum(lang).into(),
                i18n::ask_evening_congestion_rat(lang).into(),
                Vec::new(),
            ),
        }
    }

    fn wifi_words(&self, kind: AskKind) -> Words {
        let lang = self.lang;
        match kind {
            AskKind::LandlordWiredAp => {
                let max_walls = self.points.iter().filter_map(|p| p.walls_crossed).max();
                let max_loss = self.points.iter().filter_map(|p| p.obstacle_loss_db).reduce(f64::max);
                let rationale = i18n::ask_landlord_poe_rat(lang, max_walls, max_loss);
                ("landlord_wired_hallway_ap", i18n::ask_landlord_poe_sum(lang).into(), rationale, Vec::new())
            }
            AskKind::LandlordNoRepeaters => (
                "landlord_avoid_wireless_repeaters",
                i18n::ask_landlord_no_repeater_sum(lang).into(),
                i18n::ask_landlord_no_repeater_rat(lang).into(),
                Vec::new(),
            ),
            _ => (
                "admin_wifi_channel_placement",
                i18n::ask_admin_wifi_sum(lang).into(),
                i18n::ask_admin_wifi_rat(lang, self.f.worst_signal, self.f.max_retry_rate),
                Vec::new(),
            ),
        }
    }

    fn hardening(&self) -> Words {
        let rationale = hardening_rationale(self.input, self.lang);
        ("admin_firmware_hardening", i18n::ask_sec_hardening_sum(self.lang).into(), rationale, Vec::new())
    }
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
    } else if opts.audience == SupportAudience::Admin && input.router_audit.is_none() {
        notes.push(i18n::sec_passive_scope_only(lang).into());
    }
    for s in input.sessions {
        for ev in &s.report.security_events {
            notes.push(redactor.text(ev));
        }
    }
    notes
}
