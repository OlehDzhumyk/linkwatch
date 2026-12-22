//! Localized English and Ukrainian copy for [`crate::support_report`].

use super::{Audience, ReadinessLevel, SupportLang};
use lw_core::pack_rules::{ClockSync, RowOrder};

mod ask;
pub use ask::*;
mod catalog;
pub use catalog::*;
mod evidence;
pub use evidence::*;
mod headline;
pub use headline::*;

pub fn report_title(lang: SupportLang, aud: Audience) -> &'static str {
    match (lang, aud) {
        (SupportLang::En, Audience::Isp) => "Network Connection Diagnostic Report — ISP Escalation",
        (SupportLang::En, Audience::Landlord) => "Apartment Wi-Fi & Line Diagnostic Summary",
        (SupportLang::En, Audience::Admin) => "Local Network & Router Audit Pack",
        (SupportLang::Uk, Audience::Isp) => "Діагностичний звіт підключення — звернення до провайдера",
        (SupportLang::Uk, Audience::Landlord) => "Стислий діагностичний звіт Wi-Fi та лінії для орендодавця",
        (SupportLang::Uk, Audience::Admin) => "Технічний аудит локальної мережі та роутера",
    }
}

pub fn audience_label(lang: SupportLang, aud: Audience) -> &'static str {
    match (lang, aud) {
        (SupportLang::En, Audience::Isp) => "ISP Support",
        (SupportLang::En, Audience::Landlord) => "Landlord",
        (SupportLang::En, Audience::Admin) => "Network Admin",
        (SupportLang::Uk, Audience::Isp) => "Підтримка провайдера",
        (SupportLang::Uk, Audience::Landlord) => "Орендодавець",
        (SupportLang::Uk, Audience::Admin) => "Адміністратор мережі",
    }
}

pub fn readiness_label(lang: SupportLang, lv: ReadinessLevel) -> &'static str {
    match (lang, lv) {
        (SupportLang::En, ReadinessLevel::High) => "High confidence",
        (SupportLang::En, ReadinessLevel::Medium) => "Medium confidence",
        (SupportLang::En, ReadinessLevel::Low) => "Low confidence / preliminary",
        (SupportLang::Uk, ReadinessLevel::High) => "Висока доказовість",
        (SupportLang::Uk, ReadinessLevel::Medium) => "Середня доказовість",
        (SupportLang::Uk, ReadinessLevel::Low) => "Низька доказовість / попередній звіт",
    }
}

pub fn status_good(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Good",
        SupportLang::Uk => "Добре",
    }
}

pub fn status_degraded(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Degraded",
        SupportLang::Uk => "Погіршено",
    }
}

/// Printed in place of the numbers and the status of a point without measured time.
pub fn no_data(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "no data",
        SupportLang::Uk => "немає даних",
    }
}

/// After the availability of a point with not-measured time (task 0470): the words of `cov.of_time`
/// on the web page. `pct` is rounded down (`Coverage::measured_pct`).
pub fn measured_of_time(lang: SupportLang, pct: u64) -> String {
    match lang {
        SupportLang::En => format!("measured {pct}% of the time"),
        SupportLang::Uk => format!("виміряно {pct}% часу"),
    }
}

pub fn status_poor(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Poor",
        SupportLang::Uk => "Погано",
    }
}

/// The router caveat of a layer that one path named alone (ADR 0010): the same words as the
/// headline (`verdict::ROUTER_NOT_EXCLUDED`) and the web page (`hero.one_path`).
pub fn router_not_excluded(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => lw_core::verdict::ROUTER_NOT_EXCLUDED,
        SupportLang::Uk => lw_core::verdict::text::router_not_excluded_uk(),
    }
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

pub fn methodology_lines(lang: SupportLang, tick_s: f64, m: MethodFacts) -> Vec<String> {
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
            format!("Continuous {tick_s:.1}s direct ICMP, TCP, and DNS probes with {paths}."),
            format!("Recorded with {clock}; observer host faults and own speedtest load spikes separated from unprovoked network outages."),
            "Every metric and timestamp comes directly from reproducible per-second session logs.".into(),
        ],
        SupportLang::Uk => vec![
            format!("Безперервні прямі ICMP-, TCP- та DNS-перевірки кожні {tick_s:.1} с: {paths}."),
            format!(
                "Використані {clock}; збої самого пристрою-спостерігача та короткі просідання під власним тестом швидкості відокремлено від неспровокованих збоїв мережі."
            ),
            "Усі числа та мітки часу взято безпосередньо з похвилинних і посекундних журналів сеансу.".into(),
        ],
    }
}

pub fn warn_no_sessions(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "No recorded session data found for this pack.",
        SupportLang::Uk => "Для цього звіту не знайдено записаних даних сеансу.",
    }
}

pub fn warn_network_mismatch(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Selected sessions belong to different networks; cross-session ISP line attribution is disabled.",
        SupportLang::Uk => "Вибрані сеанси належать до різних мереж; спільні висновки щодо лінії провайдера вимкнено.",
    }
}

pub fn warn_short_run(lang: SupportLang, hours: f64) -> String {
    match lang {
        SupportLang::En => format!("Short capture ({hours:.1} h < 2 h): treat as preliminary or emergency evidence."),
        SupportLang::Uk => format!("Короткий замір ({hours:.1} год < 2 год): використовуйте як попередні або екстрені докази."),
    }
}

/// `polluted_cable`: a cable was measured, but only on polluted points (task 0414).
pub fn warn_wifi_only_for_isp(lang: SupportLang, polluted_cable: bool) -> &'static str {
    match (lang, polluted_cable) {
        (SupportLang::En, false) => {
            "Wi-Fi-only test: ISP support may attribute drops to local wireless interference. Add a wired Ethernet run if possible."
        }
        (SupportLang::En, true) => {
            "Wired Ethernet was measured only on a busy or faulty point, so the test counts as Wi-Fi only: ISP support may attribute drops to local wireless interference. Add a wired Ethernet run on a healthy point if possible."
        }
        (SupportLang::Uk, false) => {
            "Тест лише по Wi-Fi: підтримка провайдера може списати обриви на бездротові завади. Бажано додати замір по кабелю Ethernet."
        }
        (SupportLang::Uk, true) => {
            "Кабель Ethernet вимірювали лише на перевантаженій або несправній точці, тому тест вважається тестом тільки по Wi-Fi: підтримка провайдера може списати обриви на бездротові завади. Бажано додати замір по кабелю Ethernet на справній точці."
        }
    }
}

pub fn warn_power_save(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Wi-Fi power-save was enabled on the monitor host, adding local latency jitter.",
        SupportLang::Uk => "На пристрої спостерігача було ввімкнено енергозбереження Wi-Fi, що додає локальні затримки.",
    }
}

pub fn warn_ntp_unsynced(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Host clock was not NTP-synchronised during part of the capture; correlate external logs cautiously.",
        SupportLang::Uk => "Годинник хоста не був синхронізований по NTP; зіставляйте зовнішні журнали з урахуванням можливого зсуву.",
    }
}

pub fn warn_ntp_unknown(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "The NTP state of the host clock is not known for every session; correlate external logs cautiously.",
        SupportLang::Uk => "Стан NTP годинника хоста відомий не для кожного сеансу; зіставляйте зовнішні журнали обережно.",
    }
}

pub fn warn_monitor_gaps(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Monitor gaps or host sleep periods occurred; those gaps are excluded from uptime claims.",
        SupportLang::Uk => "Під час виміру були паузи або сон хоста; ці інтервали виключені з розрахунку.",
    }
}

pub fn warn_isp_line_healthy_wifi_only(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "ISP line is healthy (~100% wired Ethernet availability): do NOT file an ISP line outage ticket. Escalate indoor Wi-Fi coverage to landlord or admin instead."
        }
        SupportLang::Uk => {
            "Лінія провайдера справна (~100% доступність по кабелю Ethernet): НЕ подавайте заявку на обрив лінії провайдеру. Натомість адресуйте проблему покриття Wi-Fi орендодавцю чи адміну."
        }
    }
}

pub fn warn_observer_polluted(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "The measuring device itself was unreliable for a large part of the run (late probe ticks or throttling): fix the host and measure again before filing a ticket."
        }
        SupportLang::Uk => {
            "Сам вимірювальний пристрій був ненадійним значну частину часу (запізнілі такти проб або троттлінг): виправте хост і виміряйте знову, перш ніж подавати заявку."
        }
    }
}

pub fn warn_load_provoked_only(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "All drops happened strictly during own heavy load/speedtest (bufferbloat): do NOT file an unprovoked ISP outage ticket."
        }
        SupportLang::Uk => {
            "Усі короткі збої стались лише під час власного тесту швидкості (bufferbloat): НЕ подавайте заявку про спонтанні обриви лінії."
        }
    }
}

pub fn warn_rogue_dhcp_local(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Secondary/rogue DHCP server detected on LAN: fix locally inside the building before contacting the ISP.",
        SupportLang::Uk => "У локальній мережі виявлено сторонній DHCP-сервер: усуньте це всередині мережі до звернення до провайдера.",
    }
}

/// `polluted_cable`: only polluted points measured the cable, so it rules out nothing (task 0414).
pub fn ro_wired(lang: SupportLang, polluted_cable: bool) -> &'static str {
    match (lang, polluted_cable) {
        (SupportLang::En, false) => "Tested directly via wired Ethernet at the router.",
        (SupportLang::En, true) => "Wired Ethernet was tested only on a busy or faulty measuring point, so it rules out nothing.",
        (SupportLang::Uk, false) => "Протестовано напряму по кабелю Ethernet біля роутера.",
        (SupportLang::Uk, true) => "Кабель Ethernet перевіряли лише на перевантаженій або несправній точці, тому це нічого не виключає.",
    }
}

pub fn ro_ntp(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "System clock verified NTP-synchronised.",
        SupportLang::Uk => "Системний годинник синхронізовано по NTP.",
    }
}

pub fn ro_power_save_off(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Wi-Fi power-save disabled on monitor adapter.",
        SupportLang::Uk => "Енергозбереження Wi-Fi адаптера вимкнено.",
    }
}

pub fn ro_router_uptime(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Router showed continuous WAN uptime with 0 reboots.",
        SupportLang::Uk => "Роутер працював безперервно: 0 перезавантажень WAN.",
    }
}

pub fn ro_host_uptime(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Monitor host remained awake with continuous uptime and no power interruption.",
        SupportLang::Uk => "Хост спостерігача не засинав і працював без перебоїв живлення.",
    }
}

pub fn ro_observer_excluded(lang: SupportLang, count: u32) -> String {
    match lang {
        SupportLang::En => format!("Observer-device events ({count}) isolated and excluded from network counts."),
        SupportLang::Uk => format!("Інциденти пристрою-спостерігача ({count}) відокремлено й виключено з мережевої статистики."),
    }
}

pub fn ro_load_excluded(lang: SupportLang, count: u32) -> String {
    match lang {
        SupportLang::En => format!("Short load spikes during own speedtest ({count}) separated from idle outages."),
        SupportLang::Uk => format!("Короткі збої під час власного тесту швидкості ({count}) відділено від фонових обривів."),
    }
}

pub fn sec_passive_scope_only(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Scope note: only passive beacon/probe telemetry is included; active router admin login audit was not run.",
        SupportLang::Uk => {
            "Межі перевірки: використано лише пасивну телеметрію ефіру та зондів; активний аудит веб-інтерфейсу роутера не запускався."
        }
    }
}

pub fn finding_household_evening_surge(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "Note: evening latency/throughput shift coincides with increased active household device count, so local traffic sharing contributes to peak load."
        }
        SupportLang::Uk => {
            "Примітка: вечірні коливання збігаються зі зростанням числа активних пристроїв у мережі — локальне навантаження частково пояснює просідання."
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "the summary takes the measured numbers of both sessions one by one")]
pub fn before_after_summary(
    lang: SupportLang,
    label: &str,
    a1: f64,
    a2: f64,
    o1: u32,
    o2: u32,
    s1: Option<f64>,
    s2: Option<f64>,
    r1: Option<f64>,
    r2: Option<f64>,
) -> String {
    let sig_part = match (s1, s2) {
        (Some(x), Some(y)) => format!(", Wi-Fi {} → {} dBm", lw_core::verdict::printed_dbm(x), lw_core::verdict::printed_dbm(y)),
        _ => String::new(),
    };
    let ret_part = match (lang, r1, r2) {
        (SupportLang::En, Some(x), Some(y)) => format!(", retries {x:.0} → {y:.0}/min"),
        (SupportLang::Uk, Some(x), Some(y)) => format!(", повтори {x:.0} → {y:.0}/хв"),
        _ => String::new(),
    };
    match lang {
        SupportLang::En => {
            format!("Before/After check ({label}): availability {a1:.2}% → {a2:.2}%, outages {o1} → {o2}{sig_part}{ret_part}.")
        }
        SupportLang::Uk => {
            format!("Перевірка «До / Після» ({label}): доступність {a1:.2}% → {a2:.2}%, обривів {o1} → {o2}{sig_part}{ret_part}.")
        }
    }
}

/// How many incidents of the log a format lists, and, when it lists fewer, which ones (`order`).
pub(crate) fn incidents_shown(lang: SupportLang, order: RowOrder, shown: usize, total: u32) -> String {
    let cut = u32::try_from(shown).is_ok_and(|n| n < total);
    match (lang, cut.then_some(order)) {
        (SupportLang::En, Some(RowOrder::Longest)) => {
            format!("{shown} of {total} incidents shown: the longest ones, listed newest first.")
        }
        (SupportLang::En, Some(RowOrder::NetworkFirst)) => {
            format!("{shown} of {total} incidents shown: network-caused first, then the longest; listed newest first.")
        }
        (SupportLang::En, None) => format!("{shown} of {total} incidents shown, newest first."),
        (SupportLang::Uk, Some(RowOrder::Longest)) => {
            format!("Показано збоїв: {shown} з {total}. Це найдовші; спочатку найновіші.")
        }
        (SupportLang::Uk, Some(RowOrder::NetworkFirst)) => {
            format!("Показано збоїв: {shown} з {total}. Це спершу збої з вини мережі, далі найдовші; у списку спочатку найновіші.")
        }
        (SupportLang::Uk, None) => format!("Показано збоїв: {shown} з {total}, спочатку найновіші."),
    }
}

pub fn sec_headings(lang: SupportLang) -> Headings {
    match lang {
        SupportLang::En => Headings {
            audience: "Audience",
            readiness: "Evidence readiness",
            ruled_out: "Already ruled out",
            asks: "Requested actions",
            findings: "Key findings",
            points: "Measured rooms / points",
            incidents: "Unprovoked incident log (UTC & local)",
            security: "Security & scope notes",
            free_notes: "Free-text session notes (untranslated)",
            method: "Measurement methodology",
            no_incidents: "No unprovoked network outages recorded.",
            not_attributed: "not attributed",
            limits: "Limits of this session",
            note: "Note",
            timestamps: "Timestamps",
            point_cols: [
                "Point",
                "Path",
                "Hours",
                "Avail",
                "Outages/h",
                "Router RTT",
                "Net RTT (idle / load)",
                "Wi-Fi",
                "RF path",
                "Status",
            ],
            net_rtt_short: "Net RTT",
            incident_cols: ["Start (UTC)", "Local time", "Dur (s)", "Path", "State", "Cause", "Detail"],
        },
        SupportLang::Uk => Headings {
            audience: "Отримувач",
            readiness: "Рівень доказовості",
            ruled_out: "Що вже виключено",
            asks: "Конкретні прохання та дії",
            findings: "Ключові висновки",
            points: "Порівняння точок / кімнат",
            incidents: "Журнал неспровокованих збоїв (UTC та місцевий час)",
            security: "Безпека та межі перевірки",
            free_notes: "Нотатки користувача (без автоперекладу)",
            method: "Методологія вимірів",
            no_incidents: "Неспровокованих мережевих обривів не зафіксовано.",
            not_attributed: "не атрибутовано",
            limits: "Обмеження цього сеансу",
            note: "Примітка",
            timestamps: "Мітки часу",
            point_cols: [
                "Точка",
                "Шлях",
                "Годин",
                "Доступність",
                "Обривів/год",
                "RTT роутера",
                "RTT інтернету (спокій / навантаження)",
                "Wi-Fi",
                "Радіошлях",
                "Оцінка",
            ],
            net_rtt_short: "RTT інтернету",
            incident_cols: ["Початок (UTC)", "Місцевий час", "Тривалість (с)", "Шлях", "Стан", "Причина", "Деталі"],
        },
    }
}

pub struct Headings {
    pub audience: &'static str,
    pub readiness: &'static str,
    pub ruled_out: &'static str,
    pub asks: &'static str,
    pub findings: &'static str,
    pub points: &'static str,
    pub incidents: &'static str,
    pub security: &'static str,
    pub free_notes: &'static str,
    pub method: &'static str,
    pub no_incidents: &'static str,
    /// Marks an outage that the analyzer could not attribute. It is not a network fault.
    pub not_attributed: &'static str,
    /// What the session cannot prove (`findings::session_limits`).
    pub limits: &'static str,
    pub note: &'static str,
    pub timestamps: &'static str,
    pub point_cols: [&'static str; 10],
    /// The HTML table has a shorter header for column 7 of `point_cols`.
    pub net_rtt_short: &'static str,
    pub incident_cols: [&'static str; 7],
}

/// Units that the tables write after a number.
pub struct Units {
    pub ms: &'static str,
    pub second: &'static str,
    pub per_min: &'static str,
    pub metre: &'static str,
    pub walls: &'static str,
}

pub fn units(lang: SupportLang) -> Units {
    match lang {
        SupportLang::En => Units { ms: "ms", second: "s", per_min: "/min", metre: "m", walls: "w" },
        SupportLang::Uk => Units { ms: "мс", second: " с", per_min: "/хв", metre: "м", walls: " ст." },
    }
}

/// The word of an anonymous point name ("Point A").
pub fn point_word(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Point",
        SupportLang::Uk => "Точка",
    }
}
