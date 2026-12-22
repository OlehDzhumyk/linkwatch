//! The words of the readiness and of the "already ruled out" list. The decisions are in
//! `lw_core::pack_rules`.

use super::{AlreadyRuledOut, Audience, ReadinessAssessment, ReadinessLevel, SupportLang, i18n};
use lw_core::pack_rules::{Level, Readiness, Recipient, Redirect, RuledOut, RuledOutItem, Warning};

/// `polluted_cable`: `RuleFacts::cable_only_polluted`.
pub(super) fn readiness_words(r: &Readiness, lang: SupportLang, polluted_cable: bool) -> ReadinessAssessment {
    let level = match r.level {
        Level::Low => ReadinessLevel::Low,
        Level::Medium => ReadinessLevel::Medium,
        Level::High => ReadinessLevel::High,
    };
    let redirected = r.redirect.map(|to| redirect_warning(to, lang));
    let (warning_codes, warnings): (Vec<String>, Vec<String>) =
        r.warnings.iter().map(|w| warning(*w, lang, polluted_cable)).chain(redirected).map(|(code, text)| (code.to_string(), text)).unzip();
    let suggested_audience = r.redirect.map(|to| match to.recipient() {
        Recipient::Landlord => Audience::Landlord,
        Recipient::Admin => Audience::Admin,
    });
    ReadinessAssessment {
        level,
        warnings,
        warning_codes,
        do_not_file_isp_line_ticket: r.redirect.is_some(),
        suggested_audience,
        choose_recipient: r.choose_recipient,
    }
}

fn warning(w: Warning, lang: SupportLang, polluted_cable: bool) -> (&'static str, String) {
    match w {
        Warning::NoSessions => ("warn_no_sessions", i18n::warn_no_sessions(lang).into()),
        Warning::NetworkMismatch => ("warn_network_mismatch", i18n::warn_network_mismatch(lang).into()),
        Warning::ShortRun { hours } => ("warn_short_run", i18n::warn_short_run(lang, hours)),
        Warning::WifiOnlyForIsp => ("warn_wifi_only_for_isp", i18n::warn_wifi_only_for_isp(lang, polluted_cable).into()),
        Warning::PowerSave => ("warn_power_save", i18n::warn_power_save(lang).into()),
        Warning::ObserverPolluted => ("warn_observer_polluted", i18n::warn_observer_polluted(lang).into()),
        Warning::NtpUnsynced => ("warn_ntp_unsynced", i18n::warn_ntp_unsynced(lang).into()),
        Warning::NtpUnknown => ("warn_ntp_unknown", i18n::warn_ntp_unknown(lang).into()),
        Warning::MonitorGaps => ("warn_monitor_gaps", i18n::warn_monitor_gaps(lang).into()),
    }
}

fn redirect_warning(to: Redirect, lang: SupportLang) -> (&'static str, String) {
    match to {
        Redirect::WifiOnly => ("warn_isp_line_healthy_wifi_only", i18n::warn_isp_line_healthy_wifi_only(lang).into()),
        Redirect::LoadOnly => ("warn_load_provoked_only", i18n::warn_load_provoked_only(lang).into()),
        Redirect::RogueDhcp => ("warn_rogue_dhcp_local", i18n::warn_rogue_dhcp_local(lang).into()),
    }
}

pub(super) fn ruled_out_words(r: &RuledOut, lang: SupportLang, polluted_cable: bool) -> AlreadyRuledOut {
    let words = |item: &RuledOutItem| -> String {
        match *item {
            RuledOutItem::WiredTested => i18n::ro_wired(lang, polluted_cable).into(),
            RuledOutItem::NtpSynced => i18n::ro_ntp(lang).into(),
            RuledOutItem::PowerSaveOff => i18n::ro_power_save_off(lang).into(),
            RuledOutItem::RouterNoReboot => i18n::ro_router_uptime(lang).into(),
            RuledOutItem::HostContinuous => i18n::ro_host_uptime(lang).into(),
            RuledOutItem::ObserverExcluded(n) => i18n::ro_observer_excluded(lang, n),
            RuledOutItem::LoadExcluded(n) => i18n::ro_load_excluded(lang, n),
        }
    };
    let has = |item: RuledOutItem| r.items.contains(&item);
    // Every pack with a session leaves both kinds out of the network incidents. The load line is
    // there only when there was something to leave out, so both flags read the observer line.
    let excluded = r.items.iter().any(|item| matches!(item, RuledOutItem::ObserverExcluded(_)));
    AlreadyRuledOut {
        wired_ethernet_tested: has(RuledOutItem::WiredTested),
        ntp_clock_synced: has(RuledOutItem::NtpSynced),
        wifi_power_save_off: has(RuledOutItem::PowerSaveOff),
        router_zero_reboots: has(RuledOutItem::RouterNoReboot),
        observer_faults_excluded: excluded,
        load_incidents_excluded: excluded,
        host_continuous_uptime: has(RuledOutItem::HostContinuous),
        items: r.items.iter().map(words).collect(),
    }
}
