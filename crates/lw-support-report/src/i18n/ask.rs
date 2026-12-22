//! Localized copy of the "ask" items of the support report: one summary and one rationale per item.

use super::router_not_excluded;
use crate::SupportLang;
use lw_core::verdict::printed_dbm;
use lw_model::{DnsClass, DnsClassCounts};

/// The Ukrainian form of a noun phrase after the number `n` (task 0373): `one` for 1, 21, 31...
/// (not 11), `few` for 2..4, 22..24... (not 12..14), `many` for the rest.
fn uk_plural<'a>(n: impl Into<u64>, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    let n = n.into();
    match (n % 10, n % 100) {
        (1, r) if r != 11 => one,
        (2..=4, r) if !(12..=14).contains(&r) => few,
        _ => many,
    }
}

/// "{n} неспровокований збій / неспровоковані збої / неспровокованих збоїв".
fn uk_unprovoked(n: u32) -> String {
    format!("{n} {}", uk_plural(n, "неспровокований збій", "неспровоковані збої", "неспровокованих збоїв"))
}

/// "{n} раз / рази / разів".
fn uk_times(n: u32) -> String {
    format!("{n} {}", uk_plural(n, "раз", "рази", "разів"))
}

pub fn ask_rogue_dhcp_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Locate and disconnect unauthorized DHCP server / second router LAN port on local network",
        SupportLang::Uk => "Знайдіть та вимкніть сторонній DHCP-сервер або неправильно підключений другий роутер у локальній мережі",
    }
}

pub fn ask_rogue_dhcp_rat(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "Security detector recorded a second DHCP gateway offering leases on LAN. Clients alternate between routers and lose internet even when the ISP line is fine."
        }
        SupportLang::Uk => {
            "Детектор безпеки зафіксував другий DHCP-шлюз у локальній мережі. Клієнти отримують чужий маршрут і втрачають інтернет навіть при справній лінії."
        }
    }
}

/// The ISP ask names the access line only when an episode saw the ISP hop down (`line_proven`),
/// and then quotes only those times; otherwise the fault is somewhere beyond the router, line or
/// ISP network (ADR 0009).
pub fn ask_isp_line_sum(lang: SupportLang, line_proven: bool) -> &'static str {
    match (lang, line_proven) {
        (SupportLang::En, true) => "Escalate to L2/NOC to inspect access line, CMTS/ONT signal/T3-T4 counters at listed UTC timestamps",
        (SupportLang::En, false) => {
            "Escalate to L2/NOC to inspect the path beyond the router (line or ISP network) at listed UTC timestamps"
        }
        (SupportLang::Uk, true) => "Передайте заявку до L2/NOC для перевірки лінії доступу та лічильників на вузлі в наведені UTC-вікна",
        (SupportLang::Uk, false) => {
            "Передайте заявку до L2/NOC для перевірки ділянки за роутером (лінія або мережа провайдера) в наведені UTC-вікна"
        }
    }
}

pub use lw_core::pack_rules::OutagePaths;

/// `n` outages beyond the router that the ask covers; `line_n` of them saw the ISP hop down. When
/// the ask names the line it quotes only those times, so the rationale says so when `n` is more.
pub fn ask_isp_line_rat(lang: SupportLang, n: u32, line_n: u32, has_docsis: bool, paths: OutagePaths) -> String {
    let mut text = match paths {
        OutagePaths::One => isp_line_one_path_rat(lang, n, has_docsis),
        OutagePaths::Every => isp_line_every_path_rat(lang, n, has_docsis),
        OutagePaths::Partly => isp_line_partly_one_path_rat(lang, n, has_docsis),
    };
    if line_n > 0 && line_n < n {
        text.push_str(&isp_line_only_line_times(lang, line_n));
    }
    text
}

/// The rationale of outages that one path saw alone.
fn isp_line_one_path_rat(lang: SupportLang, n: u32, has_docsis: bool) -> String {
    match (lang, has_docsis) {
        (SupportLang::En, true) => format!(
            "{n} unprovoked outage(s) beyond the router on the one monitored path while the router answered on it, matching DOCSIS event log entries. {}",
            router_not_excluded(lang)
        ),
        (SupportLang::En, false) => format!(
            "{n} unprovoked outage(s) beyond the router on the one monitored path while the router answered on it. {}",
            router_not_excluded(lang)
        ),
        (SupportLang::Uk, true) => format!(
            "Зафіксовано {} за роутером на єдиному відстежуваному підключенні, поки роутер на ньому відповідав; це збігається з журналом модема. {}",
            uk_unprovoked(n),
            router_not_excluded(lang)
        ),
        (SupportLang::Uk, false) => format!(
            "Зафіксовано {} за роутером на єдиному відстежуваному підключенні, поки роутер на ньому відповідав. {}",
            uk_unprovoked(n),
            router_not_excluded(lang)
        ),
    }
}

/// The rationale of outages of which only some came from one path alone.
fn isp_line_partly_one_path_rat(lang: SupportLang, n: u32, has_docsis: bool) -> String {
    match lang {
        SupportLang::En => {
            let log = if has_docsis { ", matching DOCSIS event log entries" } else { "" };
            format!(
                "{n} unprovoked outage(s) beyond the router while the router answered{log}. Some of them were seen on one path only. {}",
                router_not_excluded(lang)
            )
        }
        SupportLang::Uk => {
            let log = if has_docsis { "; це збігається з журналом модема" } else { "" };
            format!(
                "Зафіксовано {} за роутером, поки роутер відповідав{log}. Частина з них спостерігалася лише на одному підключенні. {}",
                uk_unprovoked(n),
                router_not_excluded(lang)
            )
        }
    }
}

/// The rationale of outages that every monitored path saw together.
fn isp_line_every_path_rat(lang: SupportLang, n: u32, has_docsis: bool) -> String {
    match (lang, has_docsis) {
        (SupportLang::En, true) => format!(
            "{n} unprovoked outage(s) beyond the router hit every monitored path together while router LAN answered normally, matching DOCSIS event log entries."
        ),
        (SupportLang::En, false) => format!(
            "{n} unprovoked outage(s) beyond the router hit every monitored path together while router LAN answered normally; issue is intermittent beyond the router."
        ),
        (SupportLang::Uk, true) => format!(
            "Зафіксовано {} за роутером одночасно на всіх відстежуваних підключеннях, поки роутер відповідав у локальній мережі; це збігається з журналом модема.",
            uk_unprovoked(n)
        ),
        (SupportLang::Uk, false) => format!(
            "Зафіксовано {} за роутером одночасно на всіх відстежуваних підключеннях, поки роутер відповідав у локальній мережі; збої періодичні.",
            uk_unprovoked(n)
        ),
    }
}

fn isp_line_only_line_times(lang: SupportLang, line_n: u32) -> String {
    match lang {
        SupportLang::En => format!(
            " The listed times are only the {line_n} outage(s) in which the ISP hop did not answer; in the other outages the ISP hop could not be checked."
        ),
        SupportLang::Uk => format!(
            " Наведено час лише {line_n} {}, під час {} вузол провайдера не відповідав; під час решти збоїв вузол провайдера не вдалося перевірити.",
            uk_plural(line_n, "збою", "збоїв", "збоїв"),
            uk_plural(line_n, "якого", "яких", "яких")
        ),
    }
}

/// The ask quotes `shown` of `total` times (the list stops at `MAX_QUOTED`): the count of
/// outages in the rationale and the list say the same thing only with this note. An outage that
/// two paths saw has two times and counts once in the rationale, so the note says what a time is.
/// `None` when the list is whole (tasks 0169 item 1, 0599).
pub fn ask_times_cut(lang: SupportLang, shown: usize, total: usize) -> Option<String> {
    (shown < total).then(|| match lang {
        SupportLang::En => format!(" The list shows the newest {shown} of {total} times (one for each outage of each path)."),
        SupportLang::Uk => format!(" У списку найновіші {shown} з {total} моментів часу (по одному на кожен збій кожного підключення)."),
    })
}

pub fn ask_router_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Inspect or replace router/gateway hardware or firmware (LAN stalls / reboots observed)",
        SupportLang::Uk => "Перевірте або замініть роутер чи його блок живлення/прошивку (фіксуються збої або ребути шлюзу)",
    }
}

pub fn ask_router_rat(lang: SupportLang, inc: u32, resets: u32, host_up: bool) -> String {
    match (lang, host_up) {
        (SupportLang::En, true) => format!(
            "Router failed to answer on LAN {inc} time(s) and reset WAN uptime {resets} time(s) while monitor host kept continuous uptime on the same mains power."
        ),
        (SupportLang::En, false) => format!("Router failed to answer on LAN {inc} time(s) and recorded {resets} WAN uptime reset(s)."),
        (SupportLang::Uk, true) => format!(
            "Роутер не відповідав у локальній мережі ({}) або перезавантажувався ({}), хоча хост на тій самій розетці працював безперервно.",
            uk_times(inc),
            uk_times(resets)
        ),
        (SupportLang::Uk, false) => format!(
            "Роутер не відповідав у LAN ({}) і зафіксував {resets} {} WAN.",
            uk_times(inc),
            uk_plural(resets, "перезавантаження", "перезавантаження", "перезавантажень")
        ),
    }
}

pub fn ask_dns_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Verify upstream DNS resolvers (IP probes stayed online while DNS timed out)",
        SupportLang::Uk => "Перевірте DNS-сервери провайдера або змініть DNS у DHCP роутера (IP-пінги проходили, а DNS зависав)",
    }
}

pub fn ask_dns_rat(lang: SupportLang, n: u32) -> String {
    match lang {
        SupportLang::En => {
            format!("{n} incident(s) failed DNS name resolution while direct IPv4/TCP probes to external targets kept answering.")
        }
        SupportLang::Uk => {
            format!("Зафіксовано {n} {} DNS при 100% доступності прямих IP/TCP цілей.", uk_plural(n, "збій", "збої", "збоїв"))
        }
    }
}

/// Task 0224: the router's DNS relay failed while the provider or a public server answered.
pub fn ask_dns_router_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "Check the router's DNS relay, or set the provider's or a public DNS server in the router's DHCP (other DNS servers answered)"
        }
        SupportLang::Uk => {
            "Перевірте DNS-ретранслятор роутера або вкажіть у DHCP роутера DNS провайдера чи публічний (інші DNS-сервери відповідали)"
        }
    }
}

pub fn ask_dns_router_rat(lang: SupportLang, n: u32) -> String {
    match lang {
        SupportLang::En => {
            format!("In {n} DNS incident(s) the router's DNS relay failed while the assigned or public DNS servers answered.")
        }
        SupportLang::Uk => format!(
            "У {n} {} DNS-ретранслятор роутера не відповідав, а призначені чи публічні DNS-сервери відповідали.",
            uk_plural(n, "інциденті", "інцидентах", "інцидентах")
        ),
    }
}

/// Review 0489 r1 f4: the router DNS failed and no provider class answered in any of these
/// incidents: the router or the provider DNS behind it failed; only public servers answered.
pub fn ask_dns_router_upstream_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "Set a public DNS server in the router's DHCP: the router's DNS or the provider DNS behind it failed (public DNS servers answered)"
        }
        SupportLang::Uk => {
            "Вкажіть у DHCP роутера публічний DNS-сервер: збій у DNS роутера або в DNS провайдера за ним (публічні DNS-сервери відповідали)"
        }
    }
}

pub fn ask_dns_router_upstream_rat(lang: SupportLang, n: u32) -> String {
    match lang {
        SupportLang::En => format!(
            "In {n} DNS incident(s) the router's DNS failed while public DNS servers answered; the provider DNS behind the router is not measured."
        ),
        SupportLang::Uk => format!(
            "У {n} {} DNS роутера не відповідав, а публічні DNS-сервери відповідали; DNS провайдера за роутером не вимірюється.",
            uk_plural(n, "інциденті", "інцидентах", "інцидентах")
        ),
    }
}

/// The failed DNS queries of the incidents by server class (task 0224), for the DNS asks. A class
/// without queries is not named: it is unknown, not good. Empty when no query has a class.
pub fn dns_classes_line(lang: SupportLang, counts: &DnsClassCounts) -> String {
    let parts: Vec<String> = DnsClass::ALL
        .into_iter()
        .filter(|c| !counts.of(*c).is_empty())
        .map(|c| {
            let t = counts.of(c);
            let name = match (lang, c) {
                (SupportLang::En, DnsClass::Router) => "router",
                (SupportLang::En, DnsClass::Provider) => "assigned (DHCP)",
                (SupportLang::En, DnsClass::Public) => "public",
                (SupportLang::Uk, DnsClass::Router) => "роутер",
                (SupportLang::Uk, DnsClass::Provider) => "призначені (DHCP)",
                (SupportLang::Uk, DnsClass::Public) => "публічні",
            };
            match lang {
                SupportLang::En => format!("{name} {} of {}", t.fail, t.ok + t.fail),
                SupportLang::Uk => format!("{name} — {} з {}", t.fail, t.ok + t.fail),
            }
        })
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    match lang {
        SupportLang::En => format!("Failed DNS queries in these incidents: {}.", parts.join(", ")),
        SupportLang::Uk => format!("Невдалі DNS-запити в цих інцидентах: {}.", parts.join(", ")),
    }
}

pub fn ask_bufferbloat_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Enable SQM/AQM queue management or enable modem/bridge mode with an SQM-capable router",
        SupportLang::Uk => "Увімкніть SQM/AQM керування чергами або переведіть модем у режим моста з SQM-роутером",
    }
}

pub fn ask_bufferbloat_rat(lang: SupportLang, loaded: Option<f64>, idle: Option<f64>, load_inc: u32) -> String {
    let l = loaded.map_or("-".into(), |v| format!("{v:.0} ms"));
    let i = idle.map_or("-".into(), |v| format!("{v:.0} ms"));
    match lang {
        SupportLang::En => format!(
            "Latency jumped under saturation load (loaded median {l} vs idle {i}; {load_inc} brief speedtest-coincident drop(s)), causing interactive calls/games to freeze during downloads."
        ),
        SupportLang::Uk => format!(
            "Під завантаженням каналу затримка різко зростала (медіана під навантаженням {l} проти {i} у спокої; {load_inc} {} лише на піку тесту швидкості).",
            uk_plural(load_inc, "короткий збій", "короткі збої", "коротких збоїв")
        ),
    }
}

pub fn ask_evening_congestion_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Investigate peak-evening upstream capacity/node congestion (18:00–24:00) on wired baseline",
        SupportLang::Uk => "Перевірте вечірнє перевантаження вузла доступу провайдера (18:00–24:00) — підтверджено по кабелю",
    }
}

pub fn ask_evening_congestion_rat(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "Wired throughput and/or latency degraded significantly in peak hours without any corresponding surge in active household devices."
        }
        SupportLang::Uk => {
            "Швидкість або затримка на кабелі суттєво погіршуються ввечері без зростання кількості активних пристроїв у квартирі."
        }
    }
}

pub fn ask_landlord_poe_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "Install one wired PoE access point in the central hallway, powered from the existing kitchen socket next to the router"
        }
        SupportLang::Uk => {
            "Встановіть одну дротову точку доступу PoE у центральному коридорі, зажививши її від існуючої розетки біля роутера на кухні"
        }
    }
}

pub fn ask_landlord_poe_rat(lang: SupportLang, max_walls: Option<u32>, max_loss: Option<f64>) -> String {
    let geom = match (lang, max_walls, max_loss) {
        (SupportLang::En, Some(w), Some(db)) if w > 0 => {
            format!(" Current corner placement forces Wi-Fi through up to {w} interior wall(s) (~{db:.0} dB loss).")
        }
        (SupportLang::Uk, Some(w), Some(db)) if w > 0 => {
            format!(" Через розташування в кутку сигнал долає до {w} {} (~{db:.0} дБ втрат).", uk_plural(w, "стіни", "стін", "стін"))
        }
        _ => String::new(),
    };
    match lang {
        SupportLang::En => format!(
            "Wired Ethernet is clean, proving the ISP line works properly; drops occur indoors over Wi-Fi.{geom} A PoE injector next to the router sends both data and low-voltage power over one thin Ethernet cable into the hallway, so zero power socket or electrical work is needed in the hallway."
        ),
        SupportLang::Uk => format!(
            "Кабельний тест стабільний — інтернет-лінія працює добре, проблема саме у внутрішньому Wi-Fi.{geom} PoE-інжектор біля роутера на кухні подає і дані, і безпечне живлення по одному тонкому кабелю — розетка в коридорі взагалі не потрібна."
        ),
    }
}

pub fn ask_landlord_no_repeater_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Avoid plug-in wireless Wi-Fi repeaters/extenders",
        SupportLang::Uk => "Уникайте звичайних бездротових Wi-Fi підсилювачів (репітерів) у розетку",
    }
}

pub fn ask_landlord_no_repeater_rat(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "Wireless repeaters retransmit every packet on the same radio channel, roughly halving airtime and worsening micro-drops for nearby apartments."
        }
        SupportLang::Uk => {
            "Бездротові репітери повторно передають кожен пакет на тому ж каналі, удвічі зменшуючи пропускну здатність і посилюючи затримки та конфлікти в сусідніх квартирах."
        }
    }
}

pub fn ask_admin_wifi_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Reposition AP centrally and select clean 5 GHz channel / lower co-channel contention",
        SupportLang::Uk => "Перенесіть точку доступу в центр та переведіть на менш завантажений 5 ГГц канал",
    }
}

pub fn ask_admin_wifi_rat(lang: SupportLang, worst_sig: Option<f64>, retries: Option<f64>) -> String {
    let s = worst_sig.map_or("-".into(), |v| format!("{} dBm", printed_dbm(v)));
    let r = retries.map_or("-".into(), |v| format!("{v:.0}/min"));
    match lang {
        SupportLang::En => {
            format!("Observed indoor Wi-Fi degradation (weakest median signal {s}, max TX retries {r}) while wired path remained healthy.")
        }
        SupportLang::Uk => format!("Локальна деградація Wi-Fi (найслабша медіана сигналу {s}, макс. повторів {r}) при здоровому кабелі."),
    }
}

pub fn ask_sec_hardening_sum(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Close exposed insecure router LAN services and patch firmware CVEs",
        SupportLang::Uk => "Закрийте небезпечні сервіси на LAN-інтерфейсі роутера та оновіть прошивку проти відомих CVE",
    }
}

pub fn ask_sec_hardening_rat(lang: SupportLang, ports: &[String], cves: usize, kevs: usize) -> String {
    let p = if ports.is_empty() { "-".to_string() } else { ports.join(", ") };
    match lang {
        SupportLang::En => format!(
            "Router audit detected exposed LAN service(s) [{p}] and {cves} matched CVE(s) ({kevs} CISA KEV). Disable Telnet/FTP/plain-HTTP admin and install security updates."
        ),
        SupportLang::Uk => format!(
            "Аудит роутера виявив відкриті сервіси [{p}] та {cves} {} CVE (із них KEV: {kevs}). Вимкніть Telnet/FTP/HTTP-адмінку та оновіть прошивку.",
            uk_plural(u64::try_from(cves).unwrap_or(u64::MAX), "відому", "відомі", "відомих")
        ),
    }
}
