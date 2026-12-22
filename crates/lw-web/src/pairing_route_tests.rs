//! Pairing through the router (task 0443 step 2, docs/design/web-pairing.md §12 rows 1, 4-15;
//! state table: ADR 0016): the sign-in page makes a code, the owner approves, the waiting browser
//! claims a key of its own.

use super::test_keys::{serve_keys, signed_in};
use super::test_util::{AUTH, JSON, TOK, raw, status_and_body};
use super::*;
use lw_config::credentials::{self, FileToken};
use std::path::Path;

const UA: &str = "User-Agent: Firefox on Android";
async fn start(token: Option<&str>, file: Option<TokenFile>) -> SocketAddr {
    serve_keys(Live::new(), token, WebRouterOpts { token_file: file, ..Default::default() }).await
}

/// One response: status, lower-case head, body.
pub(super) async fn req(addr: SocketAddr, method: &str, target: &str, extra: &[&str], body: &str) -> (u16, String, String) {
    let mut r = format!("{method} {target} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
    if !extra.iter().any(|h| h.to_ascii_lowercase().starts_with("host:")) {
        r.push_str(&format!("Host: {addr}\r\n"));
    }
    for h in extra {
        r.push_str(h);
        r.push_str("\r\n");
    }
    r.push_str("\r\n");
    r.push_str(body);
    let text = raw(addr, &r).await;
    let head = text.split_once("\r\n\r\n").map_or(text.as_str(), |(h, _)| h).to_ascii_lowercase();
    let (code, body) = status_and_body(&text);
    (code, head, body)
}

pub(super) fn cookie<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().filter_map(|l| l.strip_prefix("set-cookie: ")).find_map(|c| c.strip_prefix(name)?.strip_prefix('='))
}

pub(super) fn cookie_value<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    cookie(head, name).map(|c| c.split(';').next().unwrap_or(""))
}

fn shown_code(body: &str) -> Option<String> {
    let rest = body.split_once(r#"id="pair-code">"#)?.1;
    Some(rest.split('<').next()?.to_string())
}

/// A new waiting browser: its code (`xxxx-xxxx`) and its wait secret.
pub(super) async fn new_code(addr: SocketAddr, target: &str, extra: &[&str]) -> (String, String) {
    let own_ua = extra.iter().any(|h| h.to_ascii_lowercase().starts_with("user-agent:"));
    let mut h = if own_ua { Vec::new() } else { vec![UA] };
    h.extend_from_slice(extra);
    let (code, head, body) = req(addr, "GET", target, &h, "").await;
    assert!(code == 200 || code == 401, "{code} {head}");
    let wait = cookie_value(&head, "linkwatch_pair").unwrap_or_else(|| panic!("no pair cookie: {head}")).to_string();
    (shown_code(&body).unwrap_or_else(|| panic!("no code: {body}")), wait)
}

pub(super) fn pair(wait: &str) -> String {
    format!("Cookie: linkwatch_pair={wait}")
}

/// An approval by JSON: full access for the owner token as Bearer (the command), view only for a
/// browser, which has a `full` key at most (task 0567).
async fn api_approve(addr: SocketAddr, code: &str, extra: &[&str]) -> (u16, String) {
    let kind = if extra.iter().any(|h| h.starts_with("Authorization:")) { "full" } else { "view" };
    let body = format!(r#"{{"code":"{code}","kind":"{kind}"}}"#);
    let (c, _, b) = req(addr, "POST", "/api/pair/approve", extra, &body).await;
    (c, b)
}

async fn form_approve(addr: SocketAddr, code: &str, extra: &[&str]) -> (u16, String) {
    let body = format!("code={code}&kind=view");
    let mut h = vec!["Content-Type: application/x-www-form-urlencoded"];
    h.extend_from_slice(extra);
    let (c, _, b) = req(addr, "POST", "/pair", &h, &body).await;
    (c, b)
}

pub(super) async fn state(addr: SocketAddr, wait: &str) -> String {
    let (code, head, body) = req(addr, "GET", "/signin/pair/status", &[&pair(wait)], "").await;
    assert_eq!(code, 200, "{body}");
    assert!(head.contains("cache-control: no-store"), "{head}");
    assert!(!body.contains(TOK), "the status holds the token: {body}");
    test_util::json(&body)["state"].as_str().unwrap_or("").to_string()
}

async fn done(addr: SocketAddr, extra: &[&str]) -> (u16, String) {
    let (c, h, _) = req(addr, "GET", "/signin/pair/done", extra, "").await;
    (c, h)
}

/// Rows 1, 7, 15: a Bearer approve (the command) gives the waiting browser a key of its own
/// for full access as an HttpOnly cookie, once.
#[tokio::test]
async fn the_approved_browser_gets_its_own_key_once() {
    let addr = start(Some(TOK), None).await;
    let (code, wait) = new_code(addr, "/signin?next=%2Fsessions", &[]).await;
    assert_eq!(state(addr, &wait).await, "waiting");
    let (c, body) = api_approve(addr, &code, &[AUTH, JSON]).await;
    assert_eq!(c, 200, "{body}");
    assert!(!body.contains(TOK), "{body}");
    assert_eq!(state(addr, &wait).await, "approved");

    let (c, head) = done(addr, &[&pair(&wait)]).await;
    assert_eq!(c, 303, "{head}");
    assert!(head.contains("location: /sessions"), "{head}");
    let tok = cookie(&head, "linkwatch_token").unwrap_or_else(|| panic!("no token cookie: {head}"));
    assert!(!head.contains(TOK), "the answer holds the owner token: {head}");
    let key = format!("Cookie: linkwatch_token={}", tok.split(';').next().unwrap());
    let (c, _, b) = req(addr, "GET", "/api/control", &[&key], "").await;
    assert_eq!((c, test_util::json(&b)["access"].as_str()), (200, Some("owner")), "{b}");
    assert!(tok.contains("httponly"), "{tok}");
    assert_eq!(cookie_value(&head, "linkwatch_pair"), Some(""), "the pair cookie is cleared: {head}");

    let (c, head) = done(addr, &[&pair(&wait)]).await;
    assert_ne!(c, 303);
    assert_eq!(cookie(&head, "linkwatch_token"), None, "{head}");
    assert_eq!(state(addr, &wait).await, "gone");
}

/// Row 4: the claim goes by the pair cookie of the browser that made the code.
#[tokio::test]
async fn another_browser_cannot_claim_the_approval() {
    let addr = start(Some(TOK), None).await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let (_, other) = new_code(addr, "/signin", &[]).await;
    assert_eq!(api_approve(addr, &code, &[AUTH, JSON]).await.0, 200);
    for extra in [vec![pair(&other)], vec![], vec![format!("Cookie: linkwatch_pair={}", code.replace('-', ""))]] {
        let refs: Vec<&str> = extra.iter().map(String::as_str).collect();
        let (_, head) = done(addr, &refs).await;
        assert_eq!(cookie(&head, "linkwatch_token"), None, "{extra:?}: {head}");
    }
    assert_eq!(done(addr, &[&pair(&wait)]).await.0, 303);
}

/// Row 5: a browser that is not signed in cannot approve.
#[tokio::test]
async fn only_the_owner_approves() {
    let addr = start(Some(TOK), None).await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let origin = format!("Origin: http://{addr}");
    for extra in [vec![origin.as_str()], vec![origin.as_str(), "Cookie: linkwatch_token=wrong"]] {
        let (c, body) = form_approve(addr, &code, &extra).await;
        assert!(c == 401 || c == 403, "{c} {body}");
    }
    for extra in [vec![JSON], vec![JSON, "Authorization: Bearer wrong"], vec![JSON, "Cookie: linkwatch_token=wrong"]] {
        let (c, body) = api_approve(addr, &code, &extra).await;
        assert!(c == 401 || c == 403, "{c} {body}");
    }
    // The pair cookie is not an owner credential.
    assert!(matches!(form_approve(addr, &code, &[origin.as_str(), &pair(&wait)]).await.0, 401 | 403));
    assert_eq!(state(addr, &wait).await, "waiting");
    let (c, body) = form_approve(addr, &code, &[origin.as_str(), &signed_in(addr).await]).await;
    assert_eq!(c, 200, "{body}");
    assert!(body.contains("Allowed"), "{body}");
    assert_eq!(state(addr, &wait).await, "approved");
}

/// Row 6: the owner cookie with a cross-site request cannot approve.
#[tokio::test]
async fn a_cross_site_approval_is_refused() {
    let addr = start(Some(TOK), None).await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let same = format!("Origin: http://{addr}");
    let owner = signed_in(addr).await;
    let owner = owner.as_str();
    // The same host on another port is another origin (task 0477).
    let other_port = "Origin: http://127.0.0.1:1";
    let cases: Vec<Vec<&str>> = vec![
        vec![owner, "Origin: http://evil.example"],
        vec![owner, &same, "Sec-Fetch-Site: cross-site"],
        vec![owner],
        vec![owner, other_port],
        vec![owner, other_port, "Sec-Fetch-Site: same-origin"],
    ];
    for extra in &cases {
        let (c, body) = form_approve(addr, &code, extra).await;
        assert_eq!(c, 403, "{extra:?}: {body}");
    }
    for origin in ["Origin: http://evil.example", other_port] {
        let (c, body) = api_approve(addr, &code, &[owner, JSON, origin]).await;
        assert_eq!(c, 403, "{origin}: {body}");
    }
    assert_eq!(state(addr, &wait).await, "waiting");
}

/// Task 0468: a form POST under `no-referrer` carries `Origin: null` (pages now send `same-origin`,
/// task 0475). `POST /pair` and the JSON approve take `null` only with `Sec-Fetch-Site:
/// same-origin` (the one rule is `same_origin`).
#[tokio::test]
async fn origin_null_approves_only_when_same_origin() {
    let addr = start(Some(TOK), None).await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let owner = signed_in(addr).await;
    let owner = owner.as_str();
    let refused: Vec<Vec<&str>> = vec![
        vec!["Origin: null", "Sec-Fetch-Site: cross-site"],
        vec!["Origin: null", "Sec-Fetch-Site: same-site"],
        vec!["Origin: null", "Sec-Fetch-Site: none"],
        vec!["Origin: null"],
        vec!["Origin: NULL", "Sec-Fetch-Site: same-origin"],
    ];
    for extra in &refused {
        let mut with_owner = vec![owner];
        with_owner.extend_from_slice(extra);
        let (c, body) = form_approve(addr, &code, &with_owner).await;
        assert_eq!(c, 403, "form {extra:?}: {body}");
        with_owner.push(JSON);
        let (c, body) = api_approve(addr, &code, &with_owner).await;
        assert_eq!(c, 403, "json {extra:?}: {body}");
    }
    assert_eq!(state(addr, &wait).await, "waiting");
    // The form needs an `Origin` header; none (curl) stays refused.
    let (c, body) = form_approve(addr, &code, &[owner, "Sec-Fetch-Site: same-origin"]).await;
    assert_eq!(c, 403, "{body}");
    let (c, body) = form_approve(addr, &code, &[owner, "Origin: null", "Sec-Fetch-Site: same-origin"]).await;
    assert_eq!(c, 200, "{body}");
    assert_eq!(state(addr, &wait).await, "approved");
    // The JSON path takes the same headers (a second code: the first is used).
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let (c, body) = api_approve(addr, &code, &[owner, JSON, "Origin: null", "Sec-Fetch-Site: same-origin"]).await;
    assert_eq!(c, 200, "{body}");
    assert_eq!(state(addr, &wait).await, "approved");
}

/// Task 0475: on plain HTTP a browser sends no `Sec-Fetch-*`; the pairing page sends
/// `Referrer-Policy: same-origin`, so the form and the JSON approve carry the real `Origin`.
#[tokio::test]
async fn a_plain_http_approval_with_the_real_origin_is_accepted() {
    let addr = start(Some(TOK), None).await;
    let owner = signed_in(addr).await;
    let host_origin = format!("Origin: http://{addr}");
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let (c, head, body) = req(addr, "GET", &format!("/pair?code={code}"), &[&owner], "").await;
    assert_eq!(c, 200, "{body}");
    assert!(head.lines().any(|l| l == "referrer-policy: same-origin"), "{head}");
    assert!(body.contains(r#"<meta name="referrer" content="same-origin">"#), "{body}");
    let (c, body) = form_approve(addr, &code, &[&owner, &host_origin]).await;
    assert_eq!(c, 200, "{body}");
    assert_eq!(state(addr, &wait).await, "approved");
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let (c, body) = api_approve(addr, &code, &[&owner, JSON, &host_origin]).await;
    assert_eq!(c, 200, "{body}");
    assert_eq!(state(addr, &wait).await, "approved");
}

/// Rows 8, 9: a reload keeps the code; a typed code matches in other forms; a short one is 400.
#[tokio::test]
async fn a_reload_keeps_the_code_and_a_typed_code_matches() {
    let addr = start(Some(TOK), None).await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let (c, head, body) = req(addr, "GET", "/", &[UA, &pair(&wait)], "").await;
    assert_eq!(c, 401);
    assert_eq!(shown_code(&body), Some(code.clone()), "a reload shows the same code");
    assert_eq!(cookie(&head, "linkwatch_pair"), None, "{head}");
    let (c, body) = api_approve(addr, &code[..7], &[AUTH, JSON]).await;
    assert_eq!(c, 400, "{body}");
    let typed = format!(" {} ", code.to_ascii_uppercase().replace('-', " "));
    let (c, body) = api_approve(addr, &typed, &[AUTH, JSON]).await;
    assert_eq!(c, 200, "{body}");
    assert_eq!(api_approve(addr, &code, &[AUTH, JSON]).await.0, 409);
}

/// Row 8: the 3rd code of one address drops its 1st.
#[tokio::test]
async fn one_address_holds_two_codes() {
    let addr = start(Some(TOK), None).await;
    let (_, first) = new_code(addr, "/signin", &[]).await;
    let (_, second) = new_code(addr, "/signin", &[]).await;
    let (_, third) = new_code(addr, "/signin", &[]).await;
    assert_eq!(state(addr, &first).await, "gone");
    assert_eq!(state(addr, &second).await, "waiting");
    assert_eq!(state(addr, &third).await, "waiting");
}

/// Row 10: a restart forgets every waiting entry.
#[tokio::test]
async fn a_restart_forgets_the_codes() {
    let before = start(Some(TOK), None).await;
    let (code, wait) = new_code(before, "/signin", &[]).await;
    let after = start(Some(TOK), None).await;
    assert_eq!(state(after, &wait).await, "gone");
    assert_eq!(api_approve(after, &code, &[AUTH, JSON]).await.0, 404);
}

fn read_file(path: &Path) -> TokenRead {
    match credentials::read(path) {
        FileToken::Missing => TokenRead::Missing,
        FileToken::Good(s) => TokenRead::Good(s.expose().to_string()),
        FileToken::Bad(m) | FileToken::NoAccess(m) => TokenRead::Bad(m),
    }
}

// The test switch of the owner rule exists only with debug assertions (task 0512).
#[cfg(debug_assertions)]
fn write_file(path: &Path, secret: &str) {
    credentials::write_atomic(path, &credentials::render(&credentials::Secret::new(secret.into()), "2026-12-08T10:00:00Z"), None).unwrap();
}

fn token_file(path: &Path, open_if_missing: bool) -> TokenFile {
    TokenFile { path: path.to_path_buf(), recheck: Duration::ZERO, read: read_file, open_if_missing }
}

/// Row 11: an approval made before a token change cannot claim.
#[cfg(debug_assertions)]
#[tokio::test]
async fn an_approval_before_a_token_change_cannot_claim() {
    const OLD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa";
    let dir = tempfile::tempdir().unwrap();
    credentials::trust_test_dir(dir.path());
    let path = dir.path().join("web-credentials.toml");
    write_file(&path, OLD);
    let addr = start(None, Some(token_file(&path, true))).await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let (c, body) = api_approve(addr, &code, &[&format!("Authorization: Bearer {OLD}"), JSON]).await;
    assert_eq!(c, 200, "{body}");
    write_file(&path, "bbbbbbbbbbbbbbbbbbbbbbbbbb");
    let (c, head) = done(addr, &[&pair(&wait)]).await;
    assert_ne!(c, 303, "{head}");
    assert_eq!(cookie(&head, "linkwatch_token"), None, "{head}");
    assert_eq!(state(addr, &wait).await, "gone");
}

/// Row 12: with no token to give, there is no code and no approval.
#[tokio::test]
async fn no_code_without_a_token_to_give() {
    let open = start(None, None).await;
    let (c, head, _) = req(open, "GET", "/signin", &[UA], "").await;
    assert_eq!(c, 303, "{head}");
    let (_, body) = test_util::get(open, "/").await;
    assert_eq!(shown_code(&body), None);
    let (c, body) = api_approve(open, "k7mq-2xfp", &[JSON]).await;
    assert_eq!(c, 403, "{body}");
    assert!(body.contains("set [web] token"), "{body}");

    let dir = tempfile::tempdir().unwrap();
    let locked = start(None, Some(token_file(&dir.path().join("missing.toml"), false))).await;
    let (c, head, body) = req(locked, "GET", "/", &[UA], "").await;
    assert_eq!(c, 401);
    assert_eq!(shown_code(&body), None, "{body}");
    assert_eq!(cookie(&head, "linkwatch_pair"), None, "{head}");
    let (c, body) = form_approve(locked, "k7mq-2xfp", &[&format!("Origin: http://{locked}")]).await;
    assert_eq!(c, 403, "{body}");
    assert!(body.contains("token file"), "{body}");
    // Review f4: the command's approve stops at the guard (no token can be right, ADR 0016), and
    // the claim shows the bad-file sign-in page, without a code or a token cookie.
    let (c, body) = api_approve(locked, "k7mq-2xfp", &[AUTH, JSON]).await;
    assert_eq!(c, 401, "{body}");
    let (c, head, body) = req(locked, "GET", "/signin/pair/done", &[UA, &pair("abcdefghijklmnopqrstuvwxyz")], "").await;
    assert_eq!(c, 200, "{head}");
    assert!(body.contains("token file"), "{body}");
    assert_eq!(shown_code(&body), None, "{body}");
    assert_eq!(cookie(&head, "linkwatch_token"), None, "{head}");
    assert_eq!(cookie(&head, "linkwatch_pair"), None, "{head}");
}

/// Row 13: the Allow page shows the waiting browser, escaped, and cannot be framed.
#[tokio::test]
async fn the_allow_page_escapes_the_user_agent() {
    let addr = start(Some(TOK), None).await;
    let (code, _) = new_code(addr, "/signin", &["User-Agent: <script>x</script>"]).await;
    let (c, head, body) = req(addr, "GET", &format!("/pair?code={}", code.replace('-', "")), &[&signed_in(addr).await], "").await;
    assert_eq!(c, 200, "{body}");
    assert!(body.contains("&lt;script&gt;x&lt;/script&gt;"), "{body}");
    assert!(!body.contains("<script>x"), "{body}");
    assert!(body.contains(&code) && body.contains("127.0.0.1"), "{body}");
    assert!(head.contains("frame-ancestors 'none'"), "{head}");
    // Not the owner: no address and no user agent.
    let (c, _, body) = req(addr, "GET", &format!("/pair?code={code}"), &[], "").await;
    assert_eq!(c, 200);
    assert!(!body.contains("127.0.0.1") && !body.contains("script"), "{body}");
    assert!(body.contains("sudo linkwatch web approve"), "{body}");
}

/// Row 14: the page has a QR only for an address that a phone can open, and shows it only after its
/// button (task 0569). The text before the code says where to type it.
#[tokio::test]
async fn the_page_shows_a_qr_for_a_lan_address_only() {
    let addr = start(Some(TOK), None).await;
    let rows = [
        ("en", "<details><summary>Show the QR code</summary>", "measuring computer and type this code there:"),
        ("uk", "<details><summary>Показати QR-код</summary>", "вимірювальному комп'ютері та введіть там цей код:"),
    ];
    for (lang, button, how) in rows {
        let lang = format!("Accept-Language: {lang}");
        let (_, _, body) = req(addr, "GET", "/signin", &[UA, &lang, "Host: 192.0.2.10:8080"], "").await;
        let (before, closed) = body.split_once(button).unwrap_or_else(|| panic!("no closed QR: {body}"));
        assert!(!before.contains("<svg") && closed.split("</details>").next().unwrap().contains("<svg"), "{body}");
        assert!(before.split(r#"id="pair-code""#).next().unwrap().contains(how), "{body}");
    }
    let (_, _, body) = req(addr, "GET", "/signin", &[UA, "Host: localhost:8080"], "").await;
    assert!(!body.contains("<svg") && shown_code(&body).is_some(), "{body}");
}

/// Row 15: no answer of the pairing holds the owner token.
#[tokio::test]
async fn the_token_is_never_in_a_json_answer() {
    let addr = start(Some(TOK), None).await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let (c, _, list) = req(addr, "GET", "/api/pair", &[AUTH], "").await;
    assert_eq!(c, 200, "{list}");
    assert!(list.contains(&code) && !list.contains(TOK) && !list.contains(&wait), "{list}");
    let (_, body) = api_approve(addr, &code, &[AUTH, JSON]).await;
    assert!(!body.contains(TOK) && !body.contains(&wait), "{body}");
    assert_eq!(state(addr, &wait).await, "approved");
    let (c, _, body) = req(addr, "GET", "/signin/pair/done", &[&pair(&wait)], "").await;
    assert_eq!(c, 303);
    assert!(!body.contains(TOK), "{body}");
}

/// Row 14 (review f1): a Host that `host_allowed` refuses (DNS rebinding) gets no code, no QR and
/// no pair cookie, and cannot claim an approval made for this device.
#[tokio::test]
async fn a_foreign_host_gets_no_code() {
    const EVIL: &str = "Host: evil.example";
    let addr = start(Some(TOK), None).await;
    for target in ["/signin", "/"] {
        let (c, head, body) = req(addr, "GET", target, &[UA, EVIL], "").await;
        assert!(c == 200 || c == 401, "{c} {head}");
        assert_eq!(shown_code(&body), None, "{body}");
        assert!(!body.contains("<svg"), "{body}");
        assert_eq!(cookie(&head, "linkwatch_pair"), None, "{head}");
        assert!(body.contains(r#"name="token""#), "no token field: {body}");
    }
    let (c, _, list) = req(addr, "GET", "/api/pair", &[AUTH], "").await;
    assert_eq!((c, list.as_str()), (200, "[]"));
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    assert_eq!(api_approve(addr, &code, &[AUTH, JSON]).await.0, 200);
    let (c, head) = done(addr, &[&pair(&wait), EVIL]).await;
    assert_ne!(c, 303, "{head}");
    assert_eq!(cookie(&head, "linkwatch_token"), None, "{head}");
    assert_eq!(state(addr, &wait).await, "approved");
}
