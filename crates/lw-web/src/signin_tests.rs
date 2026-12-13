//! The sign-in page, the cookie lifetime and the redirect that takes the token out of the URL
//! (task 0439; the state table is in `tasks/0439-*.md`).

use super::test_util::{TOK, meta_at, raw, status_and_body};
use super::*;

/// A server with the token [`TOK`], a running session and Wi-Fi data that must never leak.
async fn start_tok(open_view: bool) -> SocketAddr {
    let live = Live::new();
    live.update(|s| {
        s.session = Some(meta_at("secret-session", Some("B9/F9/R9"), chrono::Utc::now()));
        let station = crate::model::WifiStation { iface: "wlan0".into(), ssid: Some("HomeNetSecret".into()), ..Default::default() };
        s.ifaces.insert("wlan0".into(), crate::live::IfaceLive { name: "wlan0".into(), wifi: Some(station), ..Default::default() });
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let opts = WebRouterOpts { open_view, ..Default::default() };
    let d = PathBuf::from("/nonexistent");
    tokio::spawn(serve_on_with_opts(listener, live, d, None, Some(TOK.into()), None, opts, std::future::pending()));
    addr
}

/// One response: status, lower-case head, body.
async fn req(addr: SocketAddr, method: &str, target: &str, extra: &[&str]) -> (u16, String, String) {
    let (code, head, body) = req_raw(addr, method, target, extra).await;
    (code, head.to_ascii_lowercase(), body)
}

/// One response: status, head as sent (the letter case of each value stays), body.
async fn req_raw(addr: SocketAddr, method: &str, target: &str, extra: &[&str]) -> (u16, String, String) {
    let mut r = format!("{method} {target} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
    for h in extra {
        r.push_str(h);
        r.push_str("\r\n");
    }
    r.push_str("\r\n");
    let text = raw(addr, &r).await;
    let head = text.split_once("\r\n\r\n").map_or(text.as_str(), |(h, _)| h).to_string();
    let (code, body) = status_and_body(&text);
    (code, head, body)
}

async fn post_form(addr: SocketAddr, body: &str, extra: &[&str]) -> (u16, String, String) {
    let mut h = vec!["Content-Type: application/x-www-form-urlencoded".to_string(), format!("Content-Length: {}", body.len())];
    h.extend(extra.iter().map(|s| s.to_string()));
    let mut r = format!("POST /signin HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
    for x in &h {
        r.push_str(x);
        r.push_str("\r\n");
    }
    r.push_str("\r\n");
    r.push_str(body);
    let text = raw(addr, &r).await;
    let head = text.split_once("\r\n\r\n").map_or(text.as_str(), |(h, _)| h).to_ascii_lowercase();
    let (code, body) = status_and_body(&text);
    (code, head, body)
}

/// `application/x-www-form-urlencoded` value: every byte that is not alphanumeric is `%XX`.
fn form_encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The `Location` value of `head`, in its own letter case; the header name may have any case.
fn location(head: &str) -> &str {
    head.lines().find_map(|l| l.split_once(": ").filter(|(k, _)| k.eq_ignore_ascii_case("location")).map(|(_, v)| v)).unwrap_or("")
}

fn assert_cookie_with_lifetime(head: &str) {
    let c = head.lines().find_map(|l| l.strip_prefix("set-cookie: ")).unwrap_or_else(|| panic!("no cookie: {head}"));
    assert!(c.starts_with(&format!("linkwatch_token={}", TOK.to_ascii_lowercase())), "{c}");
    for part in ["max-age=7776000", "httponly", "samesite=lax", "path=/"] {
        assert!(c.contains(part), "{part} missing: {c}");
    }
}

/// A page without a token: HTML with a password field and nothing of the measurement.
fn assert_sign_in_page(code: u16, head: &str, body: &str) {
    assert_eq!(code, 401, "{head}");
    assert!(head.contains("content-type: text/html"), "{head}");
    assert!(body.contains(r#"type="password""#), "{body}");
    for leak in ["HomeNetSecret", "secret-session", "B9/F9/R9", "/js/main.js", TOK] {
        assert!(!body.contains(leak), "the page shows {leak}");
    }
    // The page may set the pair cookie of its pairing code (task 0443), never the token cookie.
    assert!(!head.contains("set-cookie: linkwatch_token"), "{head}");
}

#[tokio::test]
async fn without_token_a_page_gets_the_sign_in_page_and_the_api_gets_401() {
    let addr = start_tok(false).await;
    for path in ["/", "/index.html", "/sessions"] {
        let (c, h, b) = req(addr, "GET", path, &[]).await;
        assert_sign_in_page(c, &h, &b);
        assert!(b.contains("sudo"), "the page tells how to get the token: {b}");
    }
    let (c, h, b) = req(addr, "GET", "/api/status", &[]).await;
    assert_eq!(c, 401);
    assert!(!h.contains("text/html") && !b.contains("<html"), "{h}");
    // The app script and style stay behind the token; the sign-in style does not.
    assert_eq!(req(addr, "GET", "/js/main.js", &[]).await.0, 401);
    assert_eq!(req(addr, "GET", "/style.css", &[]).await.0, 401);
    let (c, h, _) = req(addr, "GET", "/signin.css", &[]).await;
    assert_eq!(c, 200);
    assert!(h.contains("content-type: text/css"), "{h}");
    let (c, h, b) = req(addr, "GET", "/signin", &[]).await;
    assert_eq!(c, 200, "{h}");
    assert!(b.contains(r#"type="password""#));
    // HEAD: the same answer without a body.
    let (c, _, b) = req(addr, "HEAD", "/", &[]).await;
    assert_eq!((c, b.as_str()), (401, ""));
}

#[tokio::test]
async fn a_right_token_in_the_url_redirects_to_the_same_url_without_it() {
    let addr = start_tok(false).await;
    let (c, h, _) = req(addr, "GET", &format!("/x?a=1&token={TOK}&b=2"), &[]).await;
    assert_eq!(c, 303, "{h}");
    assert_eq!(location(&h), "/x?a=1&b=2");
    assert_cookie_with_lifetime(&h);
    let (c, h, _) = req(addr, "GET", &format!("/?token={TOK}"), &[]).await;
    assert_eq!((c, location(&h)), (303, "/"));
    // A path that a browser reads as another host never goes into Location.
    let (c, h, _) = req(addr, "GET", &format!("//evil.example/?token={TOK}"), &[]).await;
    assert_eq!((c, location(&h)), (303, "/evil.example/"));
    let (c, h, _) = req(addr, "GET", &format!("/%2F%2Fevil.example?token={TOK}"), &[]).await;
    assert_eq!(c, 303);
    assert!(!location(&h).starts_with("//"), "{h}");
    // A wrong cookie does not stop a sign-in with the right token: the new cookie replaces it.
    let (c, h, _) = req(addr, "GET", &format!("/?token={TOK}"), &["Cookie: linkwatch_token=wrongwrongwrongwrong"]).await;
    assert_eq!(c, 303);
    assert_cookie_with_lifetime(&h);
    let (c, h, b) = req(addr, "HEAD", &format!("/?token={TOK}"), &[]).await;
    assert_eq!((c, location(&h), b.as_str()), (303, "/", ""));
    // The cookie opens the app.
    let (c, _, b) = req(addr, "GET", "/", &[&format!("Cookie: linkwatch_token={TOK}")]).await;
    assert_eq!(c, 200);
    assert!(b.contains("/js/main.js"));
    // On an API path the token in the URL keeps working for scripts: data, no redirect.
    let (c, h, _) = req(addr, "GET", &format!("/api/status?token={TOK}"), &[]).await;
    assert_eq!(c, 200, "{h}");
}

#[tokio::test]
async fn a_wrong_token_sets_no_cookie_and_is_not_shown() {
    let addr = start_tok(false).await;
    let (c, h, b) = req(addr, "GET", "/?token=wrongwrongwrongwrong", &[]).await;
    assert_sign_in_page(c, &h, &b);
    assert!(!b.contains("wrongwrongwrongwrong"), "{b}");
    assert!(b.contains("wrong"), "the page says the token is wrong: {b}");
    let (c, h, b) = post_form(addr, "token=wrongwrongwrongwrong&next=%2F", &[]).await;
    assert_sign_in_page(c, &h, &b);
    // A saved cookie with an old token (the token was changed): the page says so.
    let (c, h, b) = req(addr, "GET", "/", &["Cookie: linkwatch_token=oldoldoldoldoldoldold"]).await;
    assert_sign_in_page(c, &h, &b);
    assert!(b.contains("no longer"), "{b}");
    assert_eq!(req(addr, "GET", "/api/status", &["Cookie: linkwatch_token=oldoldoldoldoldoldold"]).await.0, 401);
}

#[tokio::test]
async fn the_sign_in_form_sets_the_cookie_and_goes_back() {
    let addr = start_tok(false).await;
    let (c, h, _) = post_form(addr, &format!("token={TOK}&next=%2Fsessions%3Fa%3D1"), &[]).await;
    assert_eq!((c, location(&h)), (303, "/sessions?a=1"), "{h}");
    assert_cookie_with_lifetime(&h);
    // The line that `sudo grep` prints is accepted as it is.
    let (c, h, _) = post_form(addr, &format!("token=+token+%3D+%22{TOK}%22+&next=%2F"), &[]).await;
    assert_eq!(c, 303, "{h}");
    // All the lines of an older `sudo grep token` on the packaged file: the comment lines name
    // other values in quotes ("0.0.0.0:8080"); only the line that starts with `token =` counts.
    let pasted = format!(
        "# Local only. To open the UI from other devices use \"0.0.0.0:8080\" AND set a token\n\
         # (16+ characters of A-Z a-z 0-9 _ -), then open http://<device>:8080/?token=<token> once.\n\
         # token = \"change-me-to-a-long-random-string\"\n\
         token = \"{TOK}\"\n"
    );
    let (c, h, _) = post_form(addr, &format!("token={}&next=%2F", form_encode(&pasted)), &[]).await;
    assert_eq!(c, 303, "{h}");
    assert_cookie_with_lifetime(&h);
    // The first line that `sudo linkwatch web token` prints is accepted as it is (task 0440).
    let (c, h, _) =
        post_form(addr, &format!("token={}&next=%2F", form_encode(&format!("Token: {TOK}\nOpen one of these addresses"))), &[]).await;
    assert_eq!(c, 303, "{h}");
    // The page shows the device command in both languages, never a grep of a file.
    for lang in ["en", "uk"] {
        let (_, _, b) = req(addr, "GET", &format!("/?lang={lang}"), &[]).await;
        // "sudo grep", not "grep": a random pairing code word can be "grep" (CI 2026-12-13).
        assert!(b.contains("sudo linkwatch web token") && !b.contains("sudo grep"), "{lang}: {b}");
    }
    // A body larger than the control limit is refused before it is read.
    let big = format!("token={}&next=%2F", "a".repeat(crate::api::CONTROL_BODY_LIMIT + 1));
    assert_eq!(post_form(addr, &big, &[]).await.0, 413);
    // `next` cannot send the browser to another host.
    for next in ["%2F%2Fevil.example", "https%3A%2F%2Fevil.example", "%2F%5Cevil.example", "evil"] {
        let (c, h, _) = post_form(addr, &format!("token={TOK}&next={next}"), &[]).await;
        assert_eq!(c, 303);
        let l = location(&h);
        assert!(l.starts_with('/') && !l.starts_with("//") && !l.starts_with("/\\"), "{next}: {l}");
    }
    // A cross-site form cannot sign the browser in.
    let (c, h, _) = post_form(addr, &format!("token={TOK}&next=%2F"), &["Origin: http://evil.example"]).await;
    assert_eq!(c, 403);
    assert!(!h.contains("set-cookie"), "{h}");
    let (c, _, _) = post_form(addr, &format!("token={TOK}&next=%2F"), &["Sec-Fetch-Site: cross-site"]).await;
    assert_eq!(c, 403);
}

#[tokio::test]
async fn the_page_speaks_the_language_of_the_browser() {
    let addr = start_tok(false).await;
    let (_, _, b) = req(addr, "GET", "/", &["Accept-Language: uk-UA,uk;q=0.9,en-US;q=0.8,en;q=0.7"]).await;
    assert!(b.contains(r#"<html lang="uk">"#), "{b}");
    assert!(b.contains("Увійти"), "{b}");
    let (_, _, b) = req(addr, "GET", "/", &["Accept-Language: en-US,en;q=0.9,uk;q=0.8"]).await;
    assert!(b.contains(r#"<html lang="en">"#), "{b}");
    let (_, _, b) = req(addr, "GET", "/?lang=uk", &["Accept-Language: en"]).await;
    assert!(b.contains(r#"<html lang="uk">"#), "{b}");
    // Only the sign-in page may send a form; the app page keeps `form-action 'none'`.
    let (_, h, _) = req(addr, "GET", "/", &[]).await;
    assert!(h.contains("form-action 'self'"), "{h}");
    let (_, h, _) = req(addr, "GET", "/", &[&format!("Cookie: linkwatch_token={TOK}")]).await;
    assert!(h.contains("form-action 'none'"), "{h}");
}

#[tokio::test]
async fn open_view_and_no_token_behave_as_before() {
    let addr = start_tok(true).await;
    let (c, _, b) = req(addr, "GET", "/", &[]).await;
    assert_eq!(c, 200);
    assert!(b.contains("/js/main.js"), "open view serves the app");
    let (c, _, b) = req(addr, "GET", "/signin", &[]).await;
    assert_eq!(c, 200);
    assert!(b.contains(r#"type="password""#), "open view can still sign in for control");

    let (addr, _stop) = super::test_util::start(Live::new(), PathBuf::from("/nonexistent"), None).await;
    let (c, _, b) = req(addr, "GET", "/", &[]).await;
    assert_eq!(c, 200);
    assert!(b.contains("/js/main.js"));
    let (c, h, _) = req(addr, "GET", "/signin", &[]).await;
    assert_eq!((c, location(&h)), (303, "/"));
}

#[tokio::test]
async fn get_signin_keeps_a_local_next_and_never_another_host() {
    let addr = start_tok(false).await;
    // The UI sends a signed-out tab to /signin?next=<page> (task 0440 round 2a); the form and the
    // language link keep it, and the sign-in opens that page.
    for target in ["/signin?next=%2Fsessions", "/signin?next=/sessions", "/signin?lang=uk&next=%2Fsessions"] {
        let (c, _, page) = req(addr, "GET", target, &[]).await;
        assert_eq!(c, 200, "{target}");
        assert!(page.contains(r#"name="next" value="/sessions""#), "{target}: {page}");
        assert!(page.contains("next=%2Fsessions"), "{target}: the language link keeps next: {page}");
    }
    let (c, h, _) = post_form(addr, &format!("token={TOK}&next=%2Fsessions"), &[]).await;
    assert_eq!((c, location(&h)), (303, "/sessions"));
    // Another host, also written in ways that browsers read as one, gives `/`.
    // `/%5Cevil` is `/\evil` after one decode; a browser drops tab, CR and LF, so `/<tab>/evil` is `//evil`.
    for next in ["//evil", "%2F%2Fevil", "%2F%5Cevil", "/%5Cevil", "%2F%09%2Fevil", "%2F%0D%0A%2Fevil", "http%3A%2F%2Fevil", "evil"] {
        let (c, _, page) = req(addr, "GET", &format!("/signin?next={next}"), &[]).await;
        assert_eq!(c, 200, "{next}");
        assert!(page.contains(r#"name="next" value="/""#), "{next}: {page}");
        assert!(!page.contains("evil"), "{next}: {page}");
        let (c, h, _) = post_form(addr, &format!("token={TOK}&next={next}"), &[]).await;
        assert_eq!((c, location(&h)), (303, "/"), "{next}");
    }
}

/// The `referrer-policy` value of a response head (lower case), or "" when it has none.
fn referrer_policy(head: &str) -> &str {
    head.lines().find_map(|l| l.strip_prefix("referrer-policy: ")).unwrap_or("")
}

/// Task 0475: every page sends `Referrer-Policy: same-origin`. A browser on plain HTTP sends no
/// `Sec-Fetch-*`; under this policy it puts the real `Origin` on the form POST, and `same_origin`
/// accepts it by the host. `same-origin` sends no `Referer` to another origin, so the token never
/// leaves this host. `Origin: null` keeps the 0468 rule (only with `Sec-Fetch-Site: same-origin`).
#[tokio::test]
async fn a_browser_form_on_plain_http_signs_in_by_its_real_origin() {
    let addr = start_tok(false).await;
    let cookie = format!("Cookie: linkwatch_token={TOK}");
    // The sign-in page, the 401 sign-in page (also at a URL with a wrong token: its asset requests
    // send `Referer` to this host only) and an app page (default `secured`).
    let pages = [("/signin", None, 200), ("/", None, 401), ("/?token=wrong", None, 401), ("/", Some(cookie.as_str()), 200)];
    for (target, extra, status) in pages {
        let (c, h, b) = req(addr, "GET", target, extra.as_slice()).await;
        assert_eq!(c, status, "{target} {extra:?}: {h}");
        assert_eq!(referrer_policy(&h), "same-origin", "{target} {extra:?}: {h}");
        if extra.is_none() {
            assert!(b.contains(r#"<meta name="referrer" content="same-origin">"#), "{target}: {b}");
        }
    }
    // A right `?token=` on a page: 303 to the URL without it, so no later `Referer` holds it.
    let (c, h, _) = req(addr, "GET", &format!("/sessions?token={TOK}"), &[]).await;
    assert_eq!((c, location(&h), referrer_policy(&h)), (303, "/sessions", "same-origin"), "{h}");

    let form = format!("token={TOK}&next=%2F");
    let host_origin = format!("Origin: http://{addr}");
    // Plain HTTP: the real `Origin` and no `Sec-Fetch-*` (step 0 of the task).
    let signed_in: Vec<Vec<&str>> = vec![
        vec![host_origin.as_str()],
        vec!["Origin: null", "Sec-Fetch-Site: same-origin"],
        vec![host_origin.as_str(), "Sec-Fetch-Site: same-origin"],
        vec![],
    ];
    for extra in &signed_in {
        let (c, h, _) = post_form(addr, &form, extra).await;
        assert_eq!(c, 303, "{extra:?}: {h}");
        assert_cookie_with_lifetime(&h);
    }
    let refused: Vec<Vec<&str>> = vec![
        vec!["Origin: null", "Sec-Fetch-Site: cross-site"],
        vec!["Origin: null", "Sec-Fetch-Site: same-site"],
        vec!["Origin: null", "Sec-Fetch-Site: none"],
        vec!["Origin: null"],
        vec!["Origin: NULL", "Sec-Fetch-Site: same-origin"],
        vec!["Origin: http://evil.example", "Sec-Fetch-Site: same-origin"],
        vec!["Origin: http://evil.example"],
        // The same host on another port is another origin (task 0477).
        vec!["Origin: http://127.0.0.1:1"],
        vec!["Origin: http://127.0.0.1:1", "Sec-Fetch-Site: same-origin"],
    ];
    for extra in &refused {
        let (c, h, _) = post_form(addr, &form, extra).await;
        assert_eq!(c, 403, "{extra:?}: {h}");
        assert!(!h.contains("set-cookie"), "{extra:?}: {h}");
    }
    // A wrong token with the right headers is still a wrong token, not a refusal.
    let (c, h, _) = post_form(addr, "token=wrong&next=%2F", &["Origin: null", "Sec-Fetch-Site: same-origin"]).await;
    assert_eq!(c, 401, "{h}");
    assert!(!h.contains("set-cookie: linkwatch_token"), "{h}");
}

/// Task 0477: a `token` in the URL of a public page (`/signin`, `/pair`) never stays in the URL of
/// the page, so the 2 s poll of signin.js never sends it in `Referer`. A right token signs in.
#[tokio::test]
async fn a_token_in_the_signin_url_never_stays_in_the_url() {
    let addr = start_tok(false).await;
    // (method, target, Location). `req_raw` keeps the letter case, so `Location` is compared exactly.
    let right = [
        ("GET", format!("/signin?token={TOK}&next=/sessions"), "/sessions"),
        ("GET", format!("/signin?token={TOK}&next=%2Fsessions"), "/sessions"),
        ("GET", format!("/signin?token={TOK}&next=%2F%2Fevil"), "/"),
        ("GET", format!("/signin?lang=uk&token={TOK}"), "/"),
        ("HEAD", format!("/signin?token={TOK}"), "/"),
        ("GET", format!("/pair?code=aBc&token={TOK}"), "/pair?code=aBc"),
        ("GET", format!("/pair?lang=uk&code=aBc&token={TOK}"), "/pair?lang=uk&code=aBc"),
    ];
    for (method, target, want) in &right {
        let (c, h, b) = req_raw(addr, method, target, &[]).await;
        assert_eq!((c, location(&h), b.as_str()), (303, *want, ""), "{target}: {h}");
        assert_cookie_with_lifetime(&h.to_ascii_lowercase());
    }
    let wrong = [
        ("/signin?token=wrongwrongwrongwrong", "/signin"),
        ("/signin?token=", "/signin"),
        ("/signin?lang=uk&token=wrongwrongwrongwrong", "/signin?lang=uk"),
        ("/signin?lang=uk&token=wrong&next=%2Fsessions", "/signin?lang=uk&next=%2Fsessions"),
        ("/pair?code=aBc&token=wrong", "/pair?code=aBc"),
        ("/pair?lang=uk&code=aBc&token=wrong", "/pair?lang=uk&code=aBc"),
    ];
    for (target, want) in wrong {
        let (c, h, _) = req_raw(addr, "GET", target, &[]).await;
        assert_eq!((c, location(&h)), (303, want), "{target}: {h}");
        assert!(!h.to_ascii_lowercase().contains("set-cookie: linkwatch_token"), "{target}: {h}");
    }
    // `/pair` with no token: no redirect, the page is in the language of `lang`.
    let (c, h, b) = req(addr, "GET", "/pair?lang=uk&code=abc", &[]).await;
    assert_eq!((c, location(&h)), (200, ""), "{h}");
    assert!(b.contains(r#"<html lang="uk">"#), "{b}");
    // The page at the new URL keeps the language and `next`, and shows no token.
    let (c, _, b) = req(addr, "GET", "/signin?lang=uk&next=%2Fsessions", &[]).await;
    assert_eq!(c, 200);
    assert!(b.contains(r#"<html lang="uk">"#) && b.contains(r#"name="next" value="/sessions""#), "{b}");
    assert!(!b.contains("token=") && !b.contains(TOK), "{b}");
}
