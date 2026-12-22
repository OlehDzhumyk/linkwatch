//! The HTML of pairing (task 0443 step 2, docs/design/web-pairing.md §2, §10, §11): the code block
//! of the sign-in page with its QR, the Allow page of the owner and the short answer pages. They
//! hold texts and markup only; the rules are in `pairing` and `pairing_routes`.

use crate::pairing::{Code, Entry};
use crate::signin::{Lang, escape};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use qrcodegen::{QrCode, QrCodeEcc};
use std::time::Duration;

/// The pairing pages load only their own style, send forms only here and cannot be framed (no
/// clickjacking of "Allow").
const PAIR_CSP: &str = "default-src 'none'; style-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// The device command that approves a code (§6).
const APPROVE_COMMAND: &str = "sudo linkwatch web approve";
/// The first device signs in with the terminal QR (§10).
const FIRST_COMMAND: &str = "sudo linkwatch web token --qr";

/// Light modules around the QR: the standard asks for 4.
const QR_BORDER: i32 = 4;

/// The texts of pairing in one language (§11).
pub(crate) struct PairTexts {
    pub(crate) code: &'static str,
    approve_title: &'static str,
    /// Before the code: where a person types it (the access page, task 0569).
    approve_type: &'static str,
    show_qr: &'static str,
    approve_scan: &'static str,
    approve_cmd: &'static str,
    first_device: &'static str,
    waiting: &'static str,
    pub(crate) rejected: &'static str,
    pub(crate) blocked: &'static str,
    pub(crate) expired: &'static str,
    pub(crate) gone: &'static str,
    new_code: &'static str,
    cont: &'static str,
    pub(crate) too_many: &'static str,
    pub(crate) token_fallback: &'static str,
    allow_title: &'static str,
    allow_q: &'static str,
    allow_warn: &'static str,
    allow: &'static str,
    allowed: &'static str,
    not_owner: &'static str,
    not_found: &'static str,
    already: &'static str,
    bad_code: &'static str,
    load_again: &'static str,
    labels: [&'static str; 4],
    open_ui: &'static str,
    view_only: &'static str,
    full: &'static str,
    only_host: &'static str,
    not_home: &'static str,
    /// After `only_host` and `not_home`: the command.
    run_there: &'static str,
    name: &'static str,
    pub(crate) guest_failed: &'static str,
    guest_refused: &'static str,
}

const EN: PairTexts = PairTexts {
    code: "en",
    approve_title: "Approve this browser",
    approve_type: "Open linkwatch on the measuring computer. In its menu ⋯ choose Access, then type this code:",
    show_qr: "Show the QR code",
    approve_scan: "Scan the code with a phone that is signed in to linkwatch. A phone gives view-only access.",
    approve_cmd: "Or run on the measuring computer:",
    first_device: "First device:",
    waiting: "Waiting for approval… The code works for {min} more minutes.",
    rejected: "The owner refused this browser.",
    blocked: "The owner refused a sign-in from this address. It gets a new code in 10 minutes at the latest. \
              You can sign in with the token now.",
    expired: "The code expired.",
    gone: "The device restarted or the code was used.",
    new_code: "Get a new code",
    cont: "Continue",
    too_many: "Too many waiting sign-ins. Try again in a few minutes, or sign in with the token.",
    token_fallback: "Sign in with the token",
    allow_title: "Approve a browser",
    allow_q: "Allow this browser to open linkwatch?",
    allow_warn: "Allow only a browser that you see in front of you.",
    allow: "Allow",
    allowed: "Allowed. The other browser opens the UI within 2 s.",
    not_owner: "Open this page on a browser that is signed in as the owner.",
    not_found: "No waiting sign-in with this code. Codes live 5 minutes: reload the sign-in page for a new code.",
    already: "This code is already approved.",
    bad_code: "This is not a pairing code: a code has 8 letters and digits.",
    load_again: "Nothing was allowed: load the page again, then allow the browser. If you see this again, \
                 <a href=\"/signin\">sign in again with the token</a>.",
    labels: ["Code", "Browser", "Address", "Waiting for"],
    open_ui: "Open linkwatch",
    view_only: "View only",
    full: "Full access",
    only_host: "Only the measuring computer gives full access.",
    not_home: "linkwatch does not see this device in your home network now. Then only the measuring computer lets a device in. \
               If this browser is on that computer, open linkwatch with <code>sudo linkwatch web open</code>.",
    run_there: "Run there:",
    name: "Name of this device",
    guest_failed: "The owner allowed this browser, but its access could not be saved. Ask the owner to try again.",
    guest_refused: "Cannot allow this browser:",
};

const UK: PairTexts = PairTexts {
    code: "uk",
    approve_title: "Підтвердьте цей браузер",
    approve_type: "Відкрийте linkwatch на вимірювальному комп'ютері. У меню ⋯ виберіть «Доступ» і введіть цей код:",
    show_qr: "Показати QR-код",
    approve_scan: "Відскануйте код телефоном, на якому вже виконано вхід у linkwatch. Телефон дає доступ лише для перегляду.",
    approve_cmd: "Або виконайте на вимірювальному комп'ютері:",
    first_device: "Перший пристрій:",
    waiting: "Чекаємо на підтвердження… Код діє ще {min} хв.",
    rejected: "Власник відхилив запит цього браузера.",
    blocked: "Власник відхилив запит із цієї адреси. Новий код з'явиться не пізніше ніж за 10 хвилин. \
              Увійти з токеном можна вже зараз.",
    expired: "Код більше не діє.",
    gone: "Пристрій перезапустився, або код уже використано.",
    new_code: "Отримати новий код",
    cont: "Продовжити",
    too_many: "Забагато входів чекають на підтвердження. Спробуйте ще раз за кілька хвилин або увійдіть з токеном.",
    token_fallback: "Увійти з токеном",
    allow_title: "Підтвердження браузера",
    allow_q: "Дозволити цьому браузеру відкрити linkwatch?",
    allow_warn: "Дозволяйте лише браузер, який ви бачите перед собою.",
    allow: "Дозволити",
    allowed: "Дозволено. Інший браузер відкриє інтерфейс за 2 с.",
    not_owner: "Відкрийте цю сторінку в браузері, де виконано вхід власника.",
    not_found: "Немає входу, що чекає з цим кодом. Код діє 5 хвилин: оновіть сторінку входу, щоб отримати новий код.",
    already: "Цей код уже підтверджено.",
    bad_code: "Це не код входу: код має 8 літер і цифр.",
    load_again: "Нічого не дозволено: оновіть сторінку, а потім дозвольте браузер. Якщо це повідомлення з'явиться знову, \
                 <a href=\"/signin\">увійдіть ще раз із токеном</a>.",
    labels: ["Код", "Браузер", "Адреса", "Чекає"],
    open_ui: "Відкрити linkwatch",
    view_only: "Тільки перегляд",
    full: "Повний доступ",
    only_host: "Повний доступ дають лише на вимірювальному комп'ютері.",
    not_home: "linkwatch зараз не бачить цей пристрій у вашій домашній мережі. Тоді пристрої впускають лише на вимірювальному комп'ютері. \
               Якщо цей браузер працює саме на ньому, відкрийте linkwatch командою <code>sudo linkwatch web open</code>.",
    run_there: "Виконайте там:",
    name: "Назва цього пристрою",
    guest_failed: "Власник дозволив цей браузер, але його доступ не вдалося зберегти. Попросіть власника спробувати ще раз.",
    guest_refused: "Не вдалося дозволити цей браузер:",
};

pub(crate) fn texts(lang: Lang) -> &'static PairTexts {
    if lang == Lang::Uk { &UK } else { &EN }
}

/// The address in the QR: `http://<Host>/pair?code=<code>`. None for a host that a phone cannot
/// open (`localhost`, loopback) or that is not a plain host name.
pub(crate) fn qr_target(host: &str, code: &Code) -> Option<String> {
    let plain = !host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b));
    if !plain {
        return None;
    }
    (!crate::host_block::loopback_name(host)).then(|| format!("http://{host}/pair?code={}", code.as_str()))
}

/// The QR of `text` as inline SVG (no script, no image request). None when it does not fit.
fn qr_svg(text: &str) -> Option<String> {
    let qr = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
    let mut path = String::new();
    for y in 0..qr.size() {
        for x in (0..qr.size()).filter(|x| qr.get_module(*x, y)) {
            path.push_str(&format!("M{},{}h1v1h-1z", x + QR_BORDER, y + QR_BORDER));
        }
    }
    let side = qr.size() + 2 * QR_BORDER;
    Some(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {side} {side}" width="220" height="220" role="img" aria-label="QR"><rect width="{side}" height="{side}" fill="#fff"/><path d="{path}" fill="#000"/></svg>"##
    ))
}

/// The code block of the sign-in page. `host`: the `Host` of the request (for the QR). The QR is
/// closed until a person asks for it (home-mode.md §5): most people type the code.
pub(crate) fn code_block(t: &PairTexts, code: &Code, host: &str, left_s: u64) -> String {
    let shown = code.shown();
    let qr = qr_target(host, code).and_then(|u| qr_svg(&u)).map_or(String::new(), |svg| {
        format!(r#"<details><summary>{}</summary><p>{}</p><div class="qr">{svg}</div></details>"#, t.show_qr, t.approve_scan)
    });
    format!(
        r#"<section id="pair" data-poll-ms="{poll_ms}" data-waiting="{waiting}" data-rejected="{rejected}" data-expired="{expired}" data-gone="{gone}">
<h2>{title}</h2>
<p>{how}</p>
<p class="code" id="pair-code">{shown}</p>
<p>{cmd}</p>
<pre><code>{APPROVE_COMMAND} {shown}</code></pre>
{qr}
<p class="small">{first} <code>{FIRST_COMMAND}</code></p>
<p id="pair-state" role="status">{now}</p>
<p><a id="pair-next" href="/signin/pair/done?lang={lang}">{cont}</a></p>
</section>
<script src="/signin.js"></script>"#,
        poll_ms = crate::limits::PAIR_POLL_S * 1000,
        waiting = escape(t.waiting),
        rejected = escape(t.rejected),
        expired = escape(t.expired),
        gone = escape(t.gone),
        title = t.approve_title,
        how = t.approve_type,
        cmd = t.approve_cmd,
        first = t.first_device,
        now = waiting_text(t, left_s),
        lang = t.code,
        cont = t.cont,
    )
}

fn waiting_text(t: &PairTexts, left_s: u64) -> String {
    t.waiting.replace("{min}", &left_s.div_ceil(60).to_string())
}

/// The line above the code when the waiting browser is not let in; `new_code`: with the link to a new code.
pub(crate) fn state_alert(t: &PairTexts, text: &str, new_code: bool) -> String {
    let link = if new_code { format!(r#" <a href="/signin?lang={}">{}</a>"#, t.code, t.new_code) } else { String::new() };
    format!(r#"<p class="alert" role="alert">{text}{link}</p>"#)
}

/// A small page of the pairing flow with its own CSP.
fn small_page(t: &PairTexts, title: &str, body: &str, status: StatusCode) -> Response {
    let html = format!(
        r#"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="referrer" content="same-origin">
<title>{title}</title>
<link rel="stylesheet" href="/signin.css">
</head>
<body>
<main>
<h1>{title}</h1>
{body}
</main>
</body>
</html>
"#,
        lang = t.code,
    );
    let mut r = (status, html).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(PAIR_CSP));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::VARY, HeaderValue::from_static("Accept-Language"));
    r
}

/// The Allow page of the owner: the code, the user agent, the address and the age of the waiting
/// browser, and the "Allow" form: view only (checked, access-model.md §11 Q1) or, for a host request
/// (`host`), full access, and the name of a view-only device.
pub(crate) fn allow_page(t: &PairTexts, e: &Entry, now: Duration, host: bool) -> Response {
    let [l_code, l_browser, l_address, l_age] = t.labels;
    let body = format!(
        r#"<p>{q}</p>
<dl>
<dt>{l_code}</dt><dd class="code">{code}</dd>
<dt>{l_browser}</dt><dd>{ua}</dd>
<dt>{l_address}</dt><dd>{ip}</dd>
<dt>{l_age}</dt><dd>{age} s</dd>
</dl>
<p class="alert">{warn}</p>
<form method="post" action="/pair?lang={lang}">
<input type="hidden" name="code" value="{plain}">
<p><label><input type="radio" name="kind" value="view" checked> {view_only}</label><br>
{full}</p>
<label for="name">{name_label}</label>
<input id="name" name="name" value="{name}" maxlength="32" pattern="[a-z0-9-]{{1,32}}" autocapitalize="off" spellcheck="false">
<button type="submit">{allow}</button>
</form>"#,
        q = t.allow_q,
        code = e.code.shown(),
        ua = escape(&e.ua),
        ip = e.from.ip,
        age = e.age(now).as_secs(),
        warn = t.allow_warn,
        lang = t.code,
        plain = e.code.as_str(),
        allow = t.allow,
        view_only = t.view_only,
        full =
            if host { format!(r#"<label><input type="radio" name="kind" value="full"> {}</label>"#, t.full) } else { t.only_host.into() },
        name_label = t.name,
        name = crate::pairing_routes::guest_name(None, &e.code),
    );
    small_page(t, t.allow_title, &body, StatusCode::OK)
}

/// What the Allow page says instead of the form.
#[derive(Clone, Copy)]
pub(crate) enum AllowAnswer {
    Allowed,
    NotOwner,
    NotFound,
    Already,
    BadCode,
    /// Full access without a host request (home-mode.md §3).
    OnlyHost,
    /// Home mode is on and this device is not at home (home-mode.md §10, decision 1).
    NotHome,
    /// The page was loaded with an old cookie (home-mode.md §4).
    LoadAgain,
}

/// An answer page of `/pair`. `code` is shown only in the device command of `NotOwner`, `OnlyHost` and
/// `NotHome`.
pub(crate) fn answer_page(t: &PairTexts, answer: AllowAnswer, code: Option<&Code>) -> Response {
    let (text, status) = match answer {
        AllowAnswer::Allowed => (t.allowed, StatusCode::OK),
        AllowAnswer::NotOwner => (t.not_owner, StatusCode::OK),
        AllowAnswer::NotFound => (t.not_found, StatusCode::NOT_FOUND),
        AllowAnswer::Already => (t.already, StatusCode::CONFLICT),
        AllowAnswer::BadCode => (t.bad_code, StatusCode::BAD_REQUEST),
        AllowAnswer::OnlyHost => (t.only_host, StatusCode::FORBIDDEN),
        AllowAnswer::NotHome => (t.not_home, StatusCode::FORBIDDEN),
        AllowAnswer::LoadAgain => (t.load_again, StatusCode::FORBIDDEN),
    };
    let mut body = format!("<p>{text}</p>");
    match answer {
        AllowAnswer::NotOwner | AllowAnswer::OnlyHost | AllowAnswer::NotHome => {
            let run = if matches!(answer, AllowAnswer::NotOwner) { t.approve_cmd } else { t.run_there };
            // Without `--view` the command gives full access: this person wanted to give view access.
            let view = if matches!(answer, AllowAnswer::NotHome) { " --view" } else { "" };
            let shown = code.map_or_else(|| "<code>".into(), Code::shown);
            body.push_str(&format!("<p>{run}</p>\n<pre><code>{APPROVE_COMMAND} {}{view}</code></pre>", escape(&shown)));
        }
        AllowAnswer::Allowed => body.push_str(&format!(r#"<p><a href="/">{}</a></p>"#, t.open_ui)),
        _ => {}
    }
    small_page(t, t.allow_title, &body, status)
}

/// The answer of `POST /pair` when the key cannot be added (a full list, a used name, a bad
/// guests file): 409 with the reason.
pub(crate) fn guest_refused_page(t: &PairTexts, why: &str) -> Response {
    let body = format!("<p>{} {}</p>", t.guest_refused, escape(why));
    small_page(t, t.allow_title, &body, StatusCode::CONFLICT)
}
