//! The method lines of a pack: how, on which paths and with which clock it was measured.

use crate::SupportLang;
use lw_core::pack_rules::ClockSync;

/// The time between two probe rounds of the sessions of a pack.
#[derive(Debug, Clone, Copy)]
pub struct ProbeTick {
    pub smallest_s: f64,
    /// A session was probed more slowly, so the smallest tick is not the one of all of them.
    pub or_slower: bool,
}

/// The facts of a pack that the method line states. Named fields, so a swap cannot compile.
#[derive(Debug, Clone, Copy)]
pub struct MethodFacts {
    pub wired: bool,
    pub wifi: bool,
    /// `RuleFacts::cable_only_polluted`: every cable ran on a busy or faulty point.
    pub polluted_cable: bool,
    pub clock: ClockSync,
}

/// The paths that the method line names.
fn monitored_paths(lang: SupportLang, m: MethodFacts) -> &'static str {
    match (lang, m.wired, m.wifi, m.polluted_cable) {
        (SupportLang::En, true, true, false) => "parallel wired Ethernet and Wi-Fi monitoring against the same router",
        (SupportLang::En, true, true, true) => {
            "parallel wired Ethernet (on a busy or faulty point) and Wi-Fi monitoring against the same router"
        }
        (SupportLang::En, true, false, false) => "wired Ethernet monitoring at the router",
        (SupportLang::En, true, false, true) => "wired Ethernet monitoring at the router (on a busy or faulty point)",
        (SupportLang::En, false, true, _) => "Wi-Fi path monitoring",
        (SupportLang::En, false, false, _) => "passive session telemetry",
        (SupportLang::Uk, true, true, false) => "паралельний моніторинг по кабелю Ethernet та Wi-Fi до одного роутера",
        (SupportLang::Uk, true, true, true) => {
            "паралельний моніторинг по кабелю Ethernet (на перевантаженій або несправній точці) та Wi-Fi до одного роутера"
        }
        (SupportLang::Uk, true, false, false) => "кабельний моніторинг Ethernet біля роутера",
        (SupportLang::Uk, true, false, true) => "кабельний моніторинг Ethernet біля роутера (на перевантаженій або несправній точці)",
        (SupportLang::Uk, false, true, _) => "моніторинг через Wi-Fi",
        (SupportLang::Uk, false, false, _) => "пасивна телеметрія сеансу",
    }
}

pub fn methodology_lines(lang: SupportLang, tick: ProbeTick, m: MethodFacts) -> Vec<String> {
    let tick_s = tick.smallest_s;
    let paths = monitored_paths(lang, m);
    let clock = match (lang, m.clock) {
        (SupportLang::En, ClockSync::Synced) => "NTP-synchronised UTC and local timestamps",
        (SupportLang::En, ClockSync::Unknown) => "UTC and local timestamps (NTP state unknown on at least one host)",
        (SupportLang::En, ClockSync::Unsynced) => "UTC and local timestamps (NTP unsynchronised on at least one host)",
        (SupportLang::Uk, ClockSync::Synced) => "синхронізовані через NTP мітки часу UTC і місцевого часу",
        (SupportLang::Uk, ClockSync::Unknown) => "мітки часу UTC і місцевого часу (стан NTP невідомий щонайменше на одному хості)",
        (SupportLang::Uk, ClockSync::Unsynced) => "мітки часу UTC і місцевого часу (NTP не синхронізовано щонайменше на одному хості)",
    };
    match lang {
        SupportLang::En => vec![
            if tick.or_slower {
                format!("Continuous direct ICMP, TCP, and DNS probes every {tick_s:.1} s or slower with {paths}.")
            } else {
                format!("Continuous {tick_s:.1}s direct ICMP, TCP, and DNS probes with {paths}.")
            },
            format!("Recorded with {clock}; observer host faults and own speedtest load spikes separated from unprovoked network outages."),
            "Every metric and timestamp comes directly from reproducible per-second session logs.".into(),
        ],
        SupportLang::Uk => vec![
            format!(
                "Безперервні прямі ICMP-, TCP- та DNS-перевірки кожні {tick_s:.1} с{}: {paths}.",
                if tick.or_slower { " або рідше" } else { "" }
            ),
            format!(
                "Використані {clock}; збої самого пристрою-спостерігача та короткі просідання під власним тестом швидкості відокремлено від неспровокованих збоїв мережі."
            ),
            "Усі числа та мітки часу взято безпосередньо з похвилинних і посекундних журналів сеансу.".into(),
        ],
    }
}
