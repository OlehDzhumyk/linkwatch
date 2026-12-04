//! Headline copy of the support report: fixed sentences and the localized `verdict::headline`.

use crate::SupportLang;

pub fn headline_mismatch(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Sessions come from different networks — compare metrics separately before filing one ticket.",
        SupportLang::Uk => "Сеанси записано в різних мережах — оцінюйте їх окремо до подачі спільного звернення.",
    }
}

pub fn headline_rogue_dhcp(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "A secondary DHCP server/router was detected on the LAN — fix local wiring before blaming the ISP.",
        SupportLang::Uk => {
            "У локальній мережі виявлено сторонній DHCP-сервер або другий роутер — усуньте це локально до звернення до провайдера."
        }
    }
}

pub fn headline_wifi_only(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "The ISP cable connection at the router is stable (~100%); drops occur indoors over Wi-Fi due to walls and corner placement."
        }
        SupportLang::Uk => {
            "Кабельне підключення від провайдера на роутері стабільне (~100%); збої виникають усередині квартири на Wi-Fi через стіни та кутове розміщення."
        }
    }
}

pub fn headline_load_only(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => {
            "All monitored paths remained healthy when idle; brief stalls occurred only under full download saturation (bufferbloat)."
        }
        SupportLang::Uk => {
            "У стані спокою мережа стабільна; короткі зависання виникали лише під максимальним завантаженням каналу (bufferbloat)."
        }
    }
}

pub fn headline_router_resets(lang: SupportLang) -> &'static str {
    match lang {
        SupportLang::En => "Router telemetry shows WAN or uptime resets during the session; no single outage names the router.",
        SupportLang::Uk => "Телеметрія роутера показує скидання WAN або аптайму під час сеансу; жоден окремий обрив не вказує на роутер.",
    }
}

/// The headline sentence of `verdict::headline` in the pack language. English is the text of the
/// headline itself. Ukrainian follows the web UI texts (`vc.<code>` in `locale_uk.ts`); a code
/// without a Ukrainian text falls back to English, and a test lists every code.
pub fn headline_text(lang: SupportLang, h: &crate::verdict::Headline) -> String {
    if lang == SupportLang::En {
        return h.text.clone();
    }
    let arg = |k: &str| h.args.get(k).map_or("", String::as_str);
    match h.code {
        "all_ok_observer" => format!("Мережа працювала нормально (інцидентів пристрою-спостерігача виключено: {}).", arg("n")),
        "all_ok_earlier" => format!("Зараз шляхи в нормі; раніше в цьому сеансі було інцидентів: {}.", arg("n")),
        "all_ok_recorded" => format!("У цьому сеансі зафіксовано інцидентів: {}; жоден окремий рівень не виділяється.", arg("n")),
        "all_ok_load" => format!("Мережа працювала нормально (обривів під час нашого тесту швидкості виключено: {}).", arg("n")),
        "all_ok_clean" => "Усі шляхи в нормі, обривів не зафіксовано.".into(),
        "inconclusive" => format!("Інцидентів, які не вдалося віднести до причини: {} — див. обмеження у звіті.", arg("n")),
        "degraded" => format!("Обривів не було, але на {} були втрати або затримки {}% часу.", arg("iface"), arg("pct")),
        "wifi_weak" => format!("Кабель працював стабільно, а Wi-Fi обривався: слабкий сигнал (медіана {} dBm).", arg("dbm")),
        "wifi" => "Кабель працював стабільно, а Wi-Fi обривався: збій на бездротовій ділянці.".into(),
        "wired" => "Wi-Fi працював, а кабель обривався: перевірте кабель або порт.".into(),
        "router" => "Усі шляхи обривалися на роутері: він перезапускався, зависав або не відповідав у локальній мережі.".into(),
        "line" => "Усі шляхи доходили до роутера, але обривалися на першому вузлі провайдера: проблема на лінії.".into(),
        "internet" => "Локальна мережа і провайдер відповідали, а цілі в інтернеті ні.".into(),
        "upstream" => {
            "Усі шляхи доходили до роутера, але обривалися за ним. Перший вузол провайдера не було видно, тому не можна сказати, лінія це чи інтернет.".into()
        }
        "dns" => "IP-перевірки працювали, але розпізнавання імен (DNS) ні.".into(),
        "mixed" => "Шляхи одночасно обривалися в різних місцях — дивіться інциденти кожного шляху.".into(),
        "single_clean" => "Вимірюється один шлях, і він чистий. Додайте кабель, щоб відрізнити Wi-Fi від лінії.".into(),
        "single_health" => format!(
            "Єдиний виміряний шлях {} працював {}% часу (усі причини, крім пристрою-спостерігача; інцидентів без визначеної причини: {}); найдовший обрив з вини мережі {} с (інцидентів: {}). Додайте другий шлях, щоб відрізнити Wi-Fi від лінії.",
            arg("iface"),
            arg("pct"),
            arg("inconclusive"),
            arg("longest"),
            arg("n")
        ),
        "single_health_no_link" => format!(
            "Єдиний виміряний шлях {} працював {}% часу (усі причини, крім пристрою-спостерігача; інцидентів без визначеної причини: {}); найдовший обрив з вини мережі {} с (інцидентів: {}). {} жодного разу не мав з'єднання: під'єднайте кабель, щоб відрізнити Wi-Fi від лінії.",
            arg("iface"),
            arg("pct"),
            arg("inconclusive"),
            arg("longest"),
            arg("n"),
            arg("cable")
        ),
        "single_health_no_wifi" => format!(
            "Єдиний виміряний шлях {} працював {}% часу (усі причини, крім пристрою-спостерігача; інцидентів без визначеної причини: {}); найдовший обрив з вини мережі {} с (інцидентів: {}). {} жодного разу не під'єднався до мережі Wi-Fi: під'єднайте його до Wi-Fi, щоб відрізнити Wi-Fi від лінії.",
            arg("iface"),
            arg("pct"),
            arg("inconclusive"),
            arg("longest"),
            arg("n"),
            arg("wifi")
        ),
        "single_incidents" => format!("Єдиний шлях мав інцидентів: {}. Додайте другий шлях, щоб відрізнити Wi-Fi від лінії.", arg("n")),
        "waiting" => "Чекаю на достатньо вимірів, щоб оцінити шляхи.".into(),
        _ => h.text.clone(),
    }
}
