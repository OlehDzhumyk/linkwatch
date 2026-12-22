//! The sign-in page for a person without the token (task 0439): plain words in English and
//! Ukrainian, how to read the token with sudo on the device, and a field to paste it.
//! The page holds no measurement data and never shows a token.

use crate::access::{COOKIE_MAX_AGE_S, Given, eq_const, key_cookie};
use crate::caller::Caller;
use crate::guests::GuestError;
use crate::host_block::LinkProblem;
use crate::pairing_routes::{View, signin_page};
use crate::token::Access;
use crate::{AppState, Peer, Role, keys};
use axum::Extension;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

const SIGNIN_CSS: &str = include_str!("signin.css");

/// The page may load only its own style and poll script, ask only this server and send its form
/// only here (docs/design/web-pairing.md §2).
const SIGNIN_CSP: &str = "default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; img-src 'self'; \
                          frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// The device command that shows the token and the sign-in addresses (task 0440,
/// docs/design/web-token.md §5). It shows the config token too, so it is right for every install.
const TOKEN_COMMAND: &str = "sudo linkwatch web token";

/// Why the person sees the page again.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Problem {
    None,
    /// The token in the URL or the form is wrong.
    WrongToken,
    /// The cookie of the browser no longer counts: revoked, too old, or from another owner token.
    OldCookie,
    /// The token file on the device is not valid (locked server): no token can be right, so the
    /// page never blames the token of the person (review f2).
    BadFile,
    /// The token was right, but this browser got no key.
    NoKey(NoKey),
    /// The link of `web open` signed nobody in.
    Link(LinkProblem),
}

/// Why a right token gave no key. The owner is not locked out: the commands on the device work.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoKey {
    ListFull,
    BadKeyFile,
    NotSaved,
}

impl NoKey {
    const ALL: [Self; 3] = [Self::ListFull, Self::BadKeyFile, Self::NotSaved];

    pub(crate) fn of(e: &GuestError) -> Self {
        match e {
            GuestError::Refused(_) => Self::ListFull,
            GuestError::BadFile => Self::BadKeyFile,
            _ => Self::NotSaved,
        }
    }

    /// The value of `no_key` in the URL of the sign-in page.
    fn word(self) -> &'static str {
        match self {
            Self::ListFull => "full",
            Self::BadKeyFile => "file",
            Self::NotSaved => "save",
        }
    }

    fn from_query(query: Option<&str>) -> Option<Self> {
        let word = query_value(query, "no_key")?;
        Self::ALL.into_iter().find(|n| n.word() == word)
    }

    /// 303 to the sign-in page with this reason: the token must not stay in the URL (task 0477).
    pub(crate) fn page(self, headers: &HeaderMap, next: &str) -> Response {
        let lang = if lang(headers, None) == Lang::Uk { "uk" } else { "en" };
        see_other(&format!("/signin?lang={lang}&no_key={}&next={}", self.word(), encode_query(next)))
    }
}

impl Problem {
    pub(crate) fn from_given(query: Given, cookie: Given) -> Self {
        if query == Given::Wrong {
            Self::WrongToken
        } else if cookie != Given::Absent {
            Self::OldCookie
        } else {
            Self::None
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lang {
    En,
    Uk,
}

/// The texts of the page in one language.
struct Texts {
    code: &'static str,
    title: &'static str,
    intro: &'static str,
    /// After the intro, when the token is the first way in.
    paste: &'static str,
    where_title: &'static str,
    where_text: &'static str,
    copy: &'static str,
    label: &'static str,
    button: &'static str,
    keep: &'static str,
    wrong: &'static str,
    old: &'static str,
    bad_file: &'static str,
    /// In the order of [`NoKey`]: list full, key file not valid, not saved.
    no_key: [&'static str; 3],
    other: (&'static str, &'static str),
}

const EN: Texts = Texts {
    code: "en",
    title: "Sign in to linkwatch",
    intro: "This page shows the measurements of your home network.",
    paste: "To see them, paste the access token.",
    where_title: "Where to get the token",
    where_text: "The token is on the device that runs linkwatch. \
                 A person who can run sudo on that device can show it with this command:",
    copy: "Copy the text after \"Token:\". If you cannot run sudo on the device, ask the person who can.",
    label: "Access token",
    button: "Sign in",
    keep: "This browser keeps the sign-in for {days} days. To sign out one device: sudo linkwatch web revoke NAME \
           (names: sudo linkwatch web devices). To sign out all devices: sudo linkwatch web revoke --all",
    wrong: "This token is wrong. Check it and try again.",
    old: "The saved sign-in no longer works: it was ended on another device, it is too old, or the token was changed. \
          Sign in again.",
    bad_file: "The token file on the device is not valid, so no token works now. A person who can run sudo \
               on the device can see why with this command: sudo linkwatch check",
    no_key: [
        "This browser could not sign in: the list of devices is full. End one that you do not use, on the device: \
         sudo linkwatch web devices, then sudo linkwatch web revoke NAME",
        "This browser could not sign in: the list of devices on the device is not valid. Write a new one, then sign in \
         again: sudo linkwatch web revoke --all",
        "This browser could not sign in: the device could not save it. A person who can run sudo on the device can \
         see why with this command: sudo linkwatch check",
    ],
    other: ("uk", "Українською"),
};

const UK: Texts = Texts {
    code: "uk",
    title: "Вхід до linkwatch",
    intro: "Ця сторінка показує заміри вашої домашньої мережі.",
    paste: "Щоб побачити їх, вставте токен доступу.",
    where_title: "Де взяти токен",
    where_text: "Токен зберігається на пристрої, де працює linkwatch. \
                 Людина, яка може виконати sudo на цьому пристрої, покаже його цією командою:",
    copy: "Скопіюйте текст після «Token:». Якщо ви не можете виконати sudo на пристрої, попросіть людину, яка може.",
    label: "Токен доступу",
    button: "Увійти",
    keep: "Цей браузер пам'ятає вхід {days} днів. Щоб завершити вхід одного пристрою: sudo linkwatch web revoke НАЗВА \
           (назви: sudo linkwatch web devices). Щоб завершити всі входи: sudo linkwatch web revoke --all",
    wrong: "Цей токен неправильний. Перевірте його і спробуйте ще раз.",
    old: "Збережений вхід більше не діє: його завершили на іншому пристрої, він застарий або токен змінили. \
          Увійдіть ще раз.",
    bad_file: "Файл токена на пристрої недійсний, тому зараз жоден токен не діє. Людина, яка може виконати \
               sudo на пристрої, побачить причину цією командою: sudo linkwatch check",
    no_key: [
        "Цей браузер не зміг увійти: список пристроїв заповнений. Завершіть вхід пристрою, яким не користуєтеся, командами \
         sudo linkwatch web devices, а потім sudo linkwatch web revoke НАЗВА",
        "Цей браузер не зміг увійти: список пристроїв на пристрої з linkwatch недійсний. Створіть новий список \
         і увійдіть ще раз: sudo linkwatch web revoke --all",
        "Цей браузер не зміг увійти: пристрій з linkwatch не зміг зберегти вхід. Людина, яка може виконати sudo \
         на цьому пристрої, побачить причину цією командою: sudo linkwatch check",
    ],
    other: ("en", "In English"),
};

/// `?lang=` first, then the first of `uk` and `en` by `Accept-Language` weight; English by default.
pub(crate) fn lang(headers: &HeaderMap, query: Option<&str>) -> Lang {
    let pick = |tag: &str| match tag.split('-').next().unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "uk" => Some(Lang::Uk),
        "en" => Some(Lang::En),
        _ => None,
    };
    if let Some(l) = query.unwrap_or("").split('&').find_map(|kv| kv.strip_prefix("lang=")).and_then(pick) {
        return l;
    }
    let accept = headers.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).unwrap_or("");
    let weighted = accept.split(',').enumerate().filter_map(|(i, item)| {
        let mut parts = item.split(';');
        let l = pick(parts.next()?)?;
        let q = parts.find_map(|p| p.trim().strip_prefix("q=")).map_or(Some(1.0), |q| q.trim().parse::<f32>().ok())?;
        Some((q, std::cmp::Reverse(i), l))
    });
    weighted.filter(|(q, ..)| *q > 0.0).max_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).map_or(Lang::En, |(.., l)| l)
}

pub(crate) fn escape(s: &str) -> String {
    s.chars().fold(String::with_capacity(s.len()), |mut out, c| {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
        out
    })
}

/// A path on this server for a redirect: one leading `/` (so never `//host`), no `token` or
/// `lang` parameter, only visible ASCII; `/` when that is not possible.
pub(crate) fn local_target(path: &str, query: Option<&str>) -> String {
    target_without(path, query, &["token", "lang"])
}

/// [`local_target`] that drops only the parameters `drop`.
fn target_without(path: &str, query: Option<&str>, drop: &[&str]) -> String {
    let path = format!("/{}", path.trim_start_matches(['/', '\\']));
    let kept: Vec<&str> =
        query.unwrap_or("").split('&').filter(|kv| !kv.is_empty() && !drop.contains(&kv.split_once('=').map_or(*kv, |(k, _)| k))).collect();
    let target = if kept.is_empty() { path } else { format!("{path}?{}", kept.join("&")) };
    if target.bytes().all(|b| b.is_ascii_graphic()) { target } else { "/".into() }
}

/// The `next` field of the form or the query: a path on this server, else `/`. A second `/` or
/// `\\` at the start is another host for a browser, so it gives `/` too.
fn safe_next(next: &str) -> String {
    if !next.starts_with('/') || next[1..].starts_with(['/', '\\']) {
        return "/".into();
    }
    let (p, q) = next.split_once('?').map_or((next, None), |(p, q)| (p, Some(q)));
    local_target(p, q)
}

/// The `next` of a query through [`safe_next`]; `/` when it has none.
fn query_next(query: Option<&str>) -> String {
    query_value(query, "next").map_or_else(|| "/".to_string(), |n| safe_next(&n))
}

/// The token in a pasted text: the token itself, the output of `sudo linkwatch web token` (the
/// value of the line that starts with `Token:`), the `token = "…"` line of a settings file, or
/// several lines of that file (the value of the line that starts with `token =`).
fn pasted_token(text: &str) -> &str {
    if let Some(t) = text.lines().map(str::trim).find_map(|l| l.strip_prefix("Token:")) {
        return t.trim();
    }
    let is_token_line = |l: &&str| l.strip_prefix("token").is_some_and(|r| r.trim_start().starts_with('='));
    let t = text.lines().map(str::trim).find(is_token_line).unwrap_or(text.trim());
    match t.split_once(['"', '\'']) {
        Some((_, rest)) => rest.split(['"', '\'']).next().unwrap_or("").trim(),
        None => t,
    }
}

/// The decoded value of `key` in a query string (`%XX` and `+`), or None.
pub(crate) fn query_value(query: Option<&str>, key: &str) -> Option<String> {
    let raw = query?.split('&').find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))?;
    let mut out = Vec::with_capacity(raw.len());
    let mut bytes = raw.bytes();
    while let Some(b) = bytes.next() {
        match b {
            b'+' => out.push(b' '),
            b'%' => {
                let hex: Vec<u8> = bytes.by_ref().take(2).collect();
                let v = std::str::from_utf8(&hex).ok().and_then(|h| u8::from_str_radix(h, 16).ok())?;
                out.push(v);
            }
            _ => out.push(b),
        }
    }
    String::from_utf8(out).ok()
}

/// `next` for a URL query: every byte outside `A-Z a-z 0-9 - . _ ~` is `%XX`.
fn encode_query(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn no_store(r: &mut Response) {
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
}

/// 303 to `target` with the cookie of the new key `secret`. `target` comes from [`local_target`] or [`target_without`]
/// with `token` dropped, so it never holds the token.
pub(crate) fn signed_in(target: &str, secret: &str) -> Response {
    let mut r = see_other(target);
    if let Some(v) = key_cookie(secret) {
        r.headers_mut().insert(header::SET_COOKIE, v);
    }
    r
}

/// A `GET` or `HEAD` of a public page with `token=` in the URL (task 0477): 303, so the page is
/// never shown at a URL with the token and the 2 s poll of signin.js never sends it in `Referer`.
/// A right token signs in: `/signin` goes to its `next`, another path (`/pair`) to itself without
/// the token; its `lang` stays, because the pairing page reads it (0477 r1 f1).
/// A wrong or empty one goes to the same URL without it (the language and `next` stay), no cookie.
/// `tok`: the owner token when the URL holds the right one.
pub(crate) fn token_left_url(st: &AppState, req: &Request, who: (Role, &Caller), tok: Option<&str>) -> Response {
    let (path, query) = (req.uri().path(), req.uri().query());
    let clean = target_without(path, query, &["token"]);
    let Some(tok) = tok else { return see_other(&clean) };
    let target = if path == "/signin" { query_next(query) } else { clean };
    keys::sign_in(st, tok, req.headers(), who, &target)
}

pub(crate) fn see_other(target: &str) -> Response {
    let loc = HeaderValue::from_str(target).unwrap_or(HeaderValue::from_static("/"));
    let mut r = (StatusCode::SEE_OTHER, [(header::LOCATION, loc)]).into_response();
    no_store(&mut r);
    r
}

/// The pairing part of the sign-in page (`pairing_routes`): the code block, and whether the token
/// field is open. Without a code the token field is the only way in, so it is open.
pub(crate) struct Pair {
    pub(crate) html: String,
    pub(crate) token_open: bool,
    /// The page starts with the command for this computer (`host_block`).
    pub(crate) host: bool,
}

impl Default for Pair {
    fn default() -> Self {
        Self { html: String::new(), token_open: true, host: false }
    }
}

/// The sign-in page. `query` may choose the language (`lang=`); `next` (from [`local_target`]) is
/// the page to open after the sign-in.
pub(crate) fn page(headers: &HeaderMap, query: Option<&str>, next: &str, problem: Problem, status: StatusCode, pair: &Pair) -> Response {
    let lang = lang(headers, query);
    let t = if lang == Lang::Uk { &UK } else { &EN };
    let alert = match problem {
        Problem::None => "",
        Problem::WrongToken => t.wrong,
        Problem::OldCookie => t.old,
        Problem::BadFile => t.bad_file,
        Problem::NoKey(n) => t.no_key[n as usize],
        Problem::Link(l) => l.text(lang),
    };
    let alert = if alert.is_empty() { String::new() } else { format!(r#"<p class="alert" role="alert">{alert}</p>"#) };
    // The language link keeps the page to open after the sign-in.
    let next_q = if next == "/" { String::new() } else { format!("&amp;next={}", encode_query(next)) };
    let body = format!(
        r#"<!doctype html>
<html lang="{code}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="referrer" content="same-origin">
<title>{title}</title>
<link rel="stylesheet" href="/signin.css">
</head>
<body>
<main>
<p class="lang"><a href="/signin?lang={other_code}{next_q}">{other_name}</a></p>
<h1>{title}</h1>
<p>{intro}{paste}</p>
{alert}
{pair}
<details{open}>
<summary>{fallback}</summary>
<form method="post" action="/signin?lang={code}">
<input type="hidden" name="next" value="{next}">
<label for="token">{label}</label>
<input id="token" name="token" type="password" autocomplete="current-password" autocapitalize="off" spellcheck="false" required autofocus>
<button type="submit">{button}</button>
</form>
<h2>{where_title}</h2>
<p>{where_text}</p>
<pre><code>{command}</code></pre>
<p>{copy}</p>
<p class="small">{keep}</p>
</details>
</main>
</body>
</html>
"#,
        code = t.code,
        title = t.title,
        other_code = t.other.0,
        other_name = t.other.1,
        intro = t.intro,
        paste = if pair.host { String::new() } else { format!(" {}", t.paste) },
        next = escape(next),
        label = t.label,
        button = t.button,
        where_title = t.where_title,
        where_text = t.where_text,
        command = TOKEN_COMMAND,
        next_q = next_q,
        copy = t.copy,
        keep = t.keep.replace("{days}", &(COOKIE_MAX_AGE_S / 86_400).to_string()),
        pair = pair.html,
        open = if pair.token_open { " open" } else { "" },
        fallback = crate::pairing_pages::texts(lang).token_fallback,
    );
    let mut r = (status, body).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(SIGNIN_CSP));
    h.insert(header::VARY, HeaderValue::from_static("Accept-Language"));
    no_store(&mut r);
    r
}

/// `GET /signin`: the page (also in `view = "open"`, to sign in for control). `?next=` (from the
/// UI after a 401) is the page to open after the sign-in, when it is a path on this server.
pub(crate) async fn show(State(st): State<AppState>, Extension(peer): Extension<Peer>, headers: HeaderMap, uri: Uri) -> Response {
    let next = query_next(uri.query());
    let problem = match st.tokens.access() {
        Access::Open => return see_other("/"),
        Access::Token(_) => NoKey::from_query(uri.query()).map_or(Problem::None, Problem::NoKey),
        Access::Locked => Problem::BadFile,
    };
    signin_page(&st, &headers, peer, &View { query: uri.query(), next: &next, problem, alert: None, status: StatusCode::OK })
}

/// `GET /signin.css`: the style of the page (no data, no token needed).
pub(crate) async fn style() -> Response {
    crate::asset("text/css; charset=utf-8", SIGNIN_CSS)
}

#[derive(serde::Deserialize)]
pub(crate) struct Form {
    token: String,
    #[serde(default)]
    next: String,
}

/// `POST /signin`: a right token gives a new key and a 303 to `next`; a wrong one gives the page
/// again with no cookie; a cross-site form is refused.
pub(crate) async fn submit(
    State(st): State<AppState>,
    Extension(peer): Extension<Peer>,
    Extension(role): Extension<Role>,
    Extension(caller): Extension<Caller>,
    headers: HeaderMap,
    uri: Uri,
    axum::Form(f): axum::Form<Form>,
) -> Response {
    let tok = match st.tokens.access() {
        Access::Open => return see_other("/"),
        Access::Token(t) => Some(t),
        // Locked: no token can be right; the page says it is wrong.
        Access::Locked => None,
    };
    if !crate::api::same_origin(&headers) {
        return (StatusCode::FORBIDDEN, "cross-origin request refused").into_response();
    }
    let next = safe_next(&f.next);
    let problem = if tok.is_none() { Problem::BadFile } else { Problem::WrongToken };
    let pasted = pasted_token(&f.token);
    if let Some(tok) = tok.as_deref() {
        // The guard looked before the body came: many open requests could each bring one more try.
        if let Some(wait) = st.wrong_tokens.wait_at(peer.ip, st.wrong_tokens.now()) {
            return crate::token_guard::too_many(wait);
        }
        if eq_const(pasted.as_bytes(), tok.as_bytes()) {
            return keys::sign_in(&st, tok, &headers, (role, &caller), &next);
        }
        // Should 1: the guard answers 429 to this peer after too many, or now when its table is
        // full of waiting peers.
        if let Some(wait) = st.wrong_tokens.wrong(peer.ip, pasted.as_bytes()) {
            return crate::token_guard::too_many(wait);
        }
    }
    signin_page(&st, &headers, peer, &View { query: uri.query(), next: &next, problem, alert: None, status: StatusCode::UNAUTHORIZED })
}
