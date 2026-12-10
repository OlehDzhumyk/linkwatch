//! The Ukrainian words of the readiness rules. The English words and the rules themselves are in
//! `lw_config::RULES` (config/risks.rs); this table has one row per rule code, which a test holds.

use super::Lang;

/// What one rule spoils and its threshold, in Ukrainian.
pub(crate) struct RuleWords {
    pub code: &'static str,
    pub spoils: &'static str,
    pub threshold: &'static str,
}

const fn w(code: &'static str, spoils: &'static str, threshold: &'static str) -> RuleWords {
    RuleWords { code, spoils, threshold }
}

pub(crate) static UK: &[RuleWords] = &[
    w("icmp_permission", "кожен запит (ping неможливий)", "gid у межах net.ipv4.ping_group_range"),
    w("data_dir", "запис (нічого не можна зберегти)", "data_dir доступна для запису"),
    w("wifi_blocked", "шлях Wi-Fi (радіо заблоковане)", "програмне й апаратне блокування rfkill вимкнені"),
    w(
        "no_live_path",
        "кожну відповідь (жоден шлях не отримує відповіді)",
        "один інтерфейс з адресою IPv4 і відповіддю від свого шлюзу чи цілі в інтернеті",
    ),
    w(
        "path_isolation",
        "розділення Wi-Fi та Ethernet (відповіді повертаються не на той інтерфейс або шлях не працює)",
        "відповідь приходить на інтерфейс, що надіслав запит; rp_filter < 1, arp_ignore=1 і arp_announce=2 у спільній підмережі",
    ),
    w(
        "wifi_not_connected",
        "цей шлях (ОС не приєднала його до жодної мережі Wi-Fi, тому він не вимірюється)",
        "кожен інтерфейс Wi-Fi, що відстежується, приєднаний до мережі",
    ),
    w("iface_missing", "цей шлях (він не вимірюється)", "кожен інтерфейс, що відстежується, присутній"),
    w("iface_no_ipv4", "цей шлях (жоден запит не може вийти)", "адреса IPv4 на інтерфейсі зі зв'язком"),
    w(
        "no_default_route",
        "цей шлях (у нього немає шлюзу для запитів)",
        "маршрут за замовчуванням на кожному інтерфейсі, що відстежується, або [targets] gateway",
    ),
    w("gateway_silent", "вердикт рівня для цього шляху (його роутер не відповідає)", "шлюз відповідає на ping протягом 900 мс"),
    w(
        "no_wired_path",
        "розділення Wi-Fi і роутера/провайдера (немає кабельного еталона)",
        "Ethernet присутній, зв'язок є, шлюз відповідає",
    ),
    w("vpn_active", "вердикти щодо провайдера та інтернету (запити можуть іти через тунель)", "жоден тунельний інтерфейс не піднятий"),
    w(
        "target_network",
        "порівняння шляхів і сеанс, який ви продовжуєте (не одна мережа)",
        "усі шляхи в мережі найновішого сеансу, немає VPN на маршруті за замовчуванням",
    ),
    w("clock_unsynced", "порівняння між пристроями та зіставлення з журналом роутера", "синхронізовано з NTP"),
    w("wifi_power_save", "числа затримки (RTT завищений, додано джитер)", "power_save вимкнено"),
    w("bluetooth_24ghz", "числа затримки Wi-Fi (спільна антена 2,4 ГГц)", "Bluetooth вимкнено або Wi-Fi не на 2,4 ГГц"),
    w("timer_jitter", "числа затримки (затримка пробудження хоста)", "затримка пробудження p99 < 5 мс"),
    w("host_pressure", "числа затримки й втрат (такти запитів запізнюються)", "PSI some avg10 < 5%"),
    w("conntrack_full", "числа втрат (хост відкидає нові потоки)", "заповнення conntrack < 70%"),
    w("two_net_managers", "причини обривів зв'язку (менеджери знову застосовують маршрути або DHCP)", "один менеджер мережі на інтерфейс"),
    w("random_mac", "облік пристроїв на роутері та стабільність DHCP/ARP", "постійна MAC-адреса"),
    w("clock_loose", "точне узгодження часу між пристроями", "макс. похибка годинника <= 100 мс"),
    w("disk_low", "тривалість заміру (запис може зупинитися раніше)", "вільне місце >= [storage] min_free_bytes"),
    w(
        "escalate_diagnose",
        "рівень інцидентів, які приховала умова (журнал не читається)",
        "менше 3 інцидентів за 7 днів не віднесено до причини через ту саму умову",
    ),
    w(
        "escalate_deep",
        "рівень інцидентів, які приховала умова (інцидент не трасується)",
        "менше 3 інцидентів за 7 днів не віднесено до причини через ту саму умову",
    ),
];

/// What a rule spoils and its threshold in `lang`; `en` is the pair of `lw_config::RULES`.
pub(crate) fn words(code: &str, en: (&'static str, &'static str), lang: Lang) -> (&'static str, &'static str) {
    match lang {
        Lang::En => en,
        Lang::Uk => UK.iter().find(|w| w.code == code).map_or(en, |w| (w.spoils, w.threshold)),
    }
}
