//! The words of every headline in each language (task 0420): the one catalogue that the support
//! pack, the outage alert and the web report read.
//!
//! English is [`Headline::text`] itself, made by the rule that picks the code. Ukrainian follows
//! the web UI texts (`vc.<code>` in `locale_uk.ts`); a code without a Ukrainian text falls back to
//! English, and a test in the support report lists every code.

use super::Headline;
use super::evidence::EVERY_POINT_BUSY;
use super::single::ADVICE_SECOND_PATH;

/// The language of a headline sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Uk,
}

/// The sentence of `h` in `lang`.
pub fn localized(lang: Lang, h: &Headline) -> String {
    if lang == Lang::En {
        return h.text.clone();
    }
    if let Some(text) = one_path_uk(h).or_else(|| evidence_uk(h)) {
        return text;
    }
    let arg = |k: &str| h.args.get(k).map_or("", String::as_str);
    let health = || single_health_uk(h);
    match h.code {
        "router_resets" => "Телеметрія роутера показує скидання WAN або лічильника часу роботи під час сеансу; жоден окремий обрив не вказує на роутер.".into(),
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
        "dns_router" => "IP-перевірки працювали, але DNS роутера не відповідав, хоча інші DNS-сервери відповідали — перевірте роутер.".into(),
        "dns_router_or_upstream" => {
            "IP-перевірки працювали, але DNS роутера не відповідав, хоча публічні DNS-сервери відповідали, — збій у роутері або в DNS провайдера за ним.".into()
        }
        "dns_provider" => "IP-перевірки працювали, але призначені DNS-сервери (з DHCP) не відповідали, хоча публічні DNS-сервери відповідали.".into(),
        "dns_provider_relay" => {
            "IP-перевірки працювали, але DNS-ретранслятор роутера відповідав SERVFAIL, хоча публічні DNS-сервери відповідали, — збій у DNS провайдера за роутером.".into()
        }
        "dns_all" => "IP-перевірки працювали, але жоден DNS-сервер не відповідав — DNS-запити, можливо, блокуються дорогою.".into(),
        "mixed" => "Шляхи одночасно обривалися в різних місцях — дивіться інциденти кожного шляху.".into(),
        "single_load" => {
            format!("Вимірюється один шлях: обривів не було, крім {} під час нашого тесту швидкості. {}", arg("n"), single_advice_uk(h))
        }
        "single_clean" => format!("Вимірюється один шлях, і він чистий. {}", single_advice_uk(h)),
        "single_health" => format!("{} Додайте другий шлях, щоб відрізнити Wi-Fi від лінії.", health()),
        "single_health_no_link" => format!(
            "{} {} жодного разу не мав з'єднання: під'єднайте кабель, щоб відрізнити Wi-Fi від лінії.",
            health(),
            arg("cable")
        ),
        "single_health_no_wifi" => format!(
            "{} {} жодного разу не під'єднався до мережі Wi-Fi: під'єднайте його до Wi-Fi, щоб відрізнити Wi-Fi від лінії.",
            health(),
            arg("wifi")
        ),
        "single_failing" => "Єдиний виміряний шлях зараз не працює; за одним шляхом не можна визначити, де саме збій. Додайте другий шлях, щоб відрізнити Wi-Fi від лінії.".into(),
        "single_incidents" => format!("Єдиний шлях мав інцидентів: {}. Додайте другий шлях, щоб відрізнити Wi-Fi від лінії.", arg("n")),
        "live_host_stalled" => format!(
            "Вимірювальний пристрій гальмував; його проби могли не дочекатися відповіді через сам пристрій. Шляхи показують «{}», але збій мережі не підтверджено.",
            layer_uk(arg("layer"))
        ),
        "nothing_measured" => "Жодного шляху не виміряно: за весь сеанс жоден інтерфейс не мав з'єднання й адреси.".into(),
        "little_measured" => {
            format!("Майже нічого не виміряно: шляхи мали з'єднання й адресу менш ніж {}% часу цього сеансу.", arg("pct"))
        }
        "all_points_polluted" => {
            "Усі точки вимірювання були перевантажені або несправні, тому жодна не може підтвердити збій мережі.".into()
        }
        "only_polluted_measured" => "Дані дали лише перевантажені або несправні точки; решта точок нічого не виміряла.".into(),
        "waiting" => "Чекаю на достатньо вимірів, щоб оцінити шляхи.".into(),
        _ => h.text.clone(),
    }
}

/// The words of a layer code (`Verdict::as_str`) in a Ukrainian sentence, as `verdict.<code>` in
/// `locale_uk.ts` (task 0437 item 4); a code of a newer version stays as it is.
fn layer_uk(code: &str) -> &str {
    match code {
        "wifi_problem" => "проблема Wi-Fi",
        "wired_problem" => "проблема кабелю",
        "router_problem" => "проблема роутера",
        "line_problem" => "проблема лінії провайдера",
        "internet_problem" => "проблема інтернету",
        "upstream_problem" => "збій за роутером",
        "dns" => "проблема DNS",
        "mixed" => "змішана проблема",
        "single_path" => "один шлях",
        "all_ok" => "усе гаразд",
        "unknown" => "невідомо",
        other => other,
    }
}

/// The sentences of the evidence outside the incidents (`evidence::before_layer`), in Ukrainian,
/// with the same end for a pack in which every point is polluted. `None` for another code.
fn evidence_uk(h: &Headline) -> Option<String> {
    let text = match h.code {
        "other_network" => "Сеанси записано в різних мережах — оцінюйте їх окремо до подачі спільного звернення",
        "dhcp_server_changed" => {
            "Під час сеансу змінився DHCP-сервер локальної мережі — перевірте, чи немає іншого роутера або DHCP-сервера, перш ніж звинувачувати провайдера"
        }
        _ => return None,
    };
    let end = if h.args.contains_key(EVERY_POINT_BUSY) {
        ". Усі точки вимірювання були перевантажені."
    } else {
        "."
    };
    Some(format!("{text}{end}"))
}

/// The advice of a clean single path, in Ukrainian, by its `advice` arg (`single.rs`): a cable
/// only beside a Wi-Fi path or one of unknown role (task 0294).
fn single_advice_uk(h: &Headline) -> &'static str {
    if h.args.get("advice").map(String::as_str) == Some(ADVICE_SECOND_PATH) {
        "Додайте другий шлях, щоб відрізнити несправність цього шляху від лінії."
    } else {
        "Додайте кабель, щоб відрізнити Wi-Fi від лінії."
    }
}

/// The health of the one measured path, in Ukrainian, as `vc.single_health*` in `locale_uk.ts`:
/// the inconclusive incidents are named only when there are some (the term of `inconclusive`).
fn single_health_uk(h: &Headline) -> String {
    let arg = |k: &str| h.args.get(k).map_or("", String::as_str);
    let inc = arg("inconclusive");
    let inc_clause = if inc.is_empty() || inc == "0" {
        String::new()
    } else {
        format!(", зокрема інцидентів, які не вдалося віднести до причини: {inc}")
    };
    format!(
        "Єдиний виміряний шлях {} працював {}% часу (враховано простої з усіх причин, крім пристрою-спостерігача{inc_clause}); найдовший обрив з вини мережі {} с (інцидентів: {}).",
        arg("iface"),
        arg("pct"),
        arg("longest"),
        arg("n")
    )
}

/// [`super::ROUTER_NOT_EXCLUDED`] in Ukrainian, as `hero.one_path` in `locale_uk.ts`.
pub const ROUTER_NOT_EXCLUDED_UK: &str = "За одним шляхом несправність самого роутера не виключено.";

/// The sentence of a layer that one path named, in Ukrainian, as `vc.single_*` in `locale_uk.ts`:
/// what the path saw, then [`ROUTER_NOT_EXCLUDED_UK`] (ADR 0010). `None` for another code: the
/// one list of these codes in the pack.
fn one_path_uk(h: &Headline) -> Option<String> {
    let saw = match h.code {
        "single_line" => "Єдиний шлях доходив до роутера, але обривався на першому вузлі провайдера: імовірно, проблема на лінії.",
        "single_internet" => "На єдиному шляху роутер і провайдер відповідали, а цілі в інтернеті ні.",
        "single_upstream" => {
            "Єдиний шлях доходив до роутера, але обривався за ним. Перший вузол провайдера не було видно, тому не можна сказати, лінія це чи інтернет."
        }
        "single_dns" => "На єдиному шляху IP-перевірки працювали, але розпізнавання імен (DNS) ні.",
        _ => return None,
    };
    Some(format!("{saw} {ROUTER_NOT_EXCLUDED_UK}"))
}
