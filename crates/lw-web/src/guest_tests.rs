//! Guest (view-only) access through the router (task 0443 step 3, docs/design/web-pairing.md §12
//! rows G1-G9; role table: ADR 0017): the owner approves a code as view only, the browser gets a
//! guest cookie that reads and never changes state.

use super::pairing_route_tests::{cookie_value, new_code, pair, req, state};
use super::test_util::{AUTH, Counter, JSON, TOK, meta_at, switches};
use super::*;
use lw_config::credentials::{self, FileToken};
use lw_config::guests;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

// ---------- the guests file of the binary (`src/cli/wire.rs`) in short ----------

fn to_web(f: guests::GuestsFile) -> GuestList {
    let entry = |g: guests::Guest| GuestEntry {
        name: g.name,
        kind: match g.kind {
            guests::Kind::Host => KeyKind::Host,
            guests::Kind::Full => KeyKind::Full,
            guests::Kind::View => KeyKind::View,
        },
        secret_sha256: g.secret_sha256,
        created: g.created,
        expires: g.expires,
        last_used: g.last_used,
        made_by: g.made_by,
        label: g.label,
        approved_by: g.approved_by,
    };
    GuestList {
        owner: f.owner,
        old_cookie_until: f.old_cookie_until,
        old_cookies_ended: f.old_cookies_ended,
        entries: f.guests.into_iter().map(entry).collect(),
    }
}

fn from_web(l: &GuestList) -> guests::GuestsFile {
    let entry = |e: GuestEntry| guests::Guest {
        name: e.name,
        kind: match e.kind {
            KeyKind::Host => guests::Kind::Host,
            KeyKind::Full => guests::Kind::Full,
            KeyKind::View => guests::Kind::View,
        },
        secret_sha256: e.secret_sha256,
        created: e.created,
        expires: e.expires,
        last_used: e.last_used,
        made_by: e.made_by,
        label: e.label,
        approved_by: e.approved_by,
    };
    let l = l.clone();
    guests::GuestsFile {
        owner: l.owner,
        old_cookie_until: l.old_cookie_until,
        old_cookies_ended: l.old_cookies_ended,
        guests: l.entries.into_iter().map(entry).collect(),
    }
}

fn read_guests(path: &Path) -> GuestsRead {
    match guests::read(path) {
        guests::GuestsRead::Missing => GuestsRead::Missing,
        guests::GuestsRead::Good(f) => GuestsRead::Good(to_web(f)),
        guests::GuestsRead::Bad(m) | guests::GuestsRead::NoAccess(m) => GuestsRead::Bad(m),
    }
}

fn store(dir: &Path) -> GuestsStore {
    GuestsStore {
        path: guests::path(dir),
        recheck: Duration::ZERO,
        read: read_guests,
        write: |p, l| guests::write(p, &from_web(l)),
        check: |l| guests::validate(&from_web(l)),
    }
}

fn read_token(path: &Path) -> TokenRead {
    match credentials::read(path) {
        FileToken::Missing => TokenRead::Missing,
        FileToken::Good(s) => TokenRead::Good(s.expose().to_string()),
        FileToken::Bad(m) | FileToken::NoAccess(m) => TokenRead::Bad(m),
    }
}

// The test switch of the owner rule exists only with debug assertions (task 0512).
#[cfg(debug_assertions)]
fn write_token(path: &Path, secret: &str) {
    credentials::write_atomic(path, &credentials::render(&credentials::Secret::new(secret.into()), "2026-12-20T18:00:00Z"), None).unwrap();
}

// ---------- the server ----------

/// A server with the guests file in `dir`, a running session and a fake run loop that counts
/// switches. `token_file`: the owner token from a file in `dir` (re-read on every request), else
/// the config token [`TOK`].
pub(super) async fn start(dir: &Path, token_file: bool) -> (SocketAddr, Counter) {
    start_with(dir, token_file, Live::new()).await
}

/// [`start`] with the live state `live` (the caller keeps a clone to feed it).
pub(super) async fn start_with(dir: &Path, token_file: bool, live: Live) -> (SocketAddr, Counter) {
    live.update(|s| s.session = Some(meta_at("cur", Some("B1/F2/R3"), chrono::Utc::now())));
    let (ctl, mut rx) = crate::control::channel();
    let count: Counter = Arc::default();
    let c2 = count.clone();
    tokio::spawn(async move {
        while let Some(crate::control::Command::StartSession { reply, .. }) = rx.recv().await {
            c2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let _ = reply.send(Ok("new".into()));
        }
    });
    let file = token_file.then(|| TokenFile {
        path: dir.join("web-credentials.toml"),
        recheck: Duration::ZERO,
        read: read_token,
        open_if_missing: false,
    });
    let opts = WebRouterOpts { guests: Some(store(dir)), token_file: file, ..Default::default() };
    let token = (!token_file).then(|| TOK.to_string());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(serve_on_with_opts(listener, live, dir.to_path_buf(), None, token, Some(ctl), opts, std::future::pending()));
    (addr, count)
}

/// A server with the token and the guests file, and its state: a test can set the cached router
/// audit (review 0491 r1 f8).
#[cfg(feature = "router-audit")]
pub(super) async fn start_with_state(dir: &Path, live: Live) -> (SocketAddr, AppState) {
    let opts = WebRouterOpts { guests: Some(store(dir)), ..Default::default() };
    let (stop, stop_rx) = tokio::sync::watch::channel(false);
    std::mem::forget(stop); // The server never stops in a test.
    let state = AppState::new(live, dir.to_path_buf(), None, Some(TOK.to_string()), None, opts, stop_rx);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = router(state.clone()).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, app).await });
    (addr, state)
}

// Only the owner-switch test uses it (task 0512).
#[cfg(debug_assertions)]
fn bearer(tok: &str) -> String {
    format!("Authorization: Bearer {tok}")
}

pub(super) fn cookie(secret: &str) -> String {
    format!("Cookie: linkwatch_token={secret}")
}

/// A browser that the owner (`owner_auth`) approved as view only: its guest cookie value.
pub(super) async fn guest_as(addr: SocketAddr, owner_auth: &str, name: &str) -> String {
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let body = format!(r#"{{"code":"{code}","kind":"view","name":"{name}"}}"#);
    let (c, _, b) = req(addr, "POST", "/api/pair/approve", &[owner_auth, JSON], &body).await;
    assert_eq!(c, 200, "a view approval: {b}");
    assert!(test_util::json(&b)["kind"] == "view", "{b}");
    let (c, head, _) = req(addr, "GET", "/signin/pair/done", &[&pair(&wait)], "").await;
    assert_eq!(c, 303, "{head}");
    cookie_value(&head, "linkwatch_token").unwrap_or_else(|| panic!("no guest cookie: {head}")).to_string()
}

pub(super) async fn guest(addr: SocketAddr, name: &str) -> String {
    guest_as(addr, AUTH, name).await
}

pub(super) async fn get(addr: SocketAddr, target: &str, extra: &str) -> (u16, String) {
    let (c, _, b) = req(addr, "GET", target, &[extra], "").await;
    (c, b)
}

/// G1, G3, G4: a guest reads what the owner reads, but never the owner-only routes, and the UI
/// gets `access: "view"` with control off.
#[tokio::test]
async fn a_guest_reads_but_not_the_owner_only_routes() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, _) = start(dir.path(), false).await;
    let g = guest(addr, "guest-k7mq").await;
    assert_ne!(g, TOK, "a view approval gave the owner token");
    let gc = cookie(&g);
    for target in ["/api/status", "/api/report", "/api/sessions", "/api/limits", "/"] {
        let (owner, guest) = (get(addr, target, AUTH).await.0, get(addr, target, &gc).await.0);
        assert_eq!((owner, guest), (200, 200), "{target}");
    }
    for target in ["/api/pair", "/api/credentials"] {
        let (c, b) = get(addr, target, &gc).await;
        assert_eq!(c, 403, "{target}: {b}");
        assert!(b.contains("view-only access"), "{target}: {b}");
        assert_eq!(get(addr, target, AUTH).await.0, 200, "{target}");
    }
    let (c, b) = get(addr, "/api/control", &gc).await;
    assert_eq!(c, 200, "{b}");
    let v = test_util::json(&b);
    assert_eq!((v["enabled"].as_bool(), v["access"].as_str(), v["off"].as_str()), (Some(false), Some("view"), Some("view_only")), "{b}");
    let v = test_util::json(&get(addr, "/api/control", AUTH).await.1);
    assert_eq!((v["enabled"].as_bool(), v["access"].as_str()), (Some(true), Some("owner")));
    // The Allow page is for the owner only.
    let (code, _) = new_code(addr, "/signin", &[]).await;
    let (c, b) = get(addr, &format!("/pair?code={code}"), &gc).await;
    assert_eq!(c, 200);
    assert!(b.contains("signed in as the owner") && !b.contains("127.0.0.1"), "{b}");
}

/// G2: every POST of a guest gets 403 before its handler: no switch is sent, no code is approved,
/// no guest is revoked.
#[tokio::test]
async fn a_guest_post_is_refused_before_the_handler() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, switches_sent) = start(dir.path(), false).await;
    let g = guest(addr, "guest-k7mq").await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let gc = cookie(&g);
    let origin = format!("Origin: http://{addr}");
    let form = "Content-Type: application/x-www-form-urlencoded";
    let rows: [(&str, &str, &str); 7] = [
        ("/api/control/session", JSON, r#"{"point":"B1/F2/R4"}"#),
        ("/api/router/probe", JSON, "{}"),
        ("/api/router/cve", JSON, "{}"),
        ("/api/start-check", JSON, "{}"),
        ("/pair", form, &format!("code={code}&kind=full")),
        ("/api/pair/approve", JSON, &format!(r#"{{"code":"{code}","kind":"full"}}"#)),
        ("/api/credentials/revoke", JSON, r#"{"all":true}"#),
    ];
    for (target, ctype, body) in rows {
        let (c, _, b) = req(addr, "POST", target, &[&gc, ctype, &origin], body).await;
        assert_eq!(c, 403, "{target}: {b}");
        assert!(b.contains("view-only access"), "{target}: {b}");
    }
    assert_eq!(switches(&switches_sent), 0, "a guest POST reached the run loop");
    assert_eq!(state(addr, &wait).await, "waiting", "a guest approved a browser");
    assert_eq!(get(addr, "/api/status", &gc).await.0, 200, "a guest revoked itself");
    // The owner still can.
    let (c, _, b) = req(addr, "POST", "/api/control/session", &[AUTH, JSON], r#"{"point":"B1/F2/R4"}"#).await;
    assert_eq!(c, 200, "{b}");
    assert_eq!(switches(&switches_sent), 1);
}

/// G5: a revoked guest gets the sign-in page "no longer works", and its open live stream ends.
#[tokio::test]
async fn a_revoked_guest_is_signed_out_and_its_live_stream_ends() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, _) = start(dir.path(), false).await;
    let g = guest(addr, "guest-k7mq").await;
    let other = guest(addr, "phone").await;
    let mut sse = tokio::net::TcpStream::connect(addr).await.unwrap();
    let r = format!("GET /api/live HTTP/1.1\r\nHost: {addr}\r\n{}\r\nConnection: close\r\n\r\n", cookie(&g));
    sse.write_all(r.as_bytes()).await.unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut b = [0u8; 1];
        assert_eq!(tokio::time::timeout(Duration::from_secs(5), sse.read(&mut b)).await.unwrap().unwrap(), 1);
        head.push(b[0]);
    }
    let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
    assert!(head.starts_with("http/1.1 200") && head.contains("text/event-stream"), "{head}");

    let (c, _, b) = req(addr, "POST", "/api/credentials/revoke", &[AUTH, JSON], r#"{"name":"guest-k7mq"}"#).await;
    assert_eq!(c, 200, "{b}");
    let mut rest = Vec::new();
    let ended = tokio::time::timeout(Duration::from_secs(5), sse.read_to_end(&mut rest)).await;
    assert!(ended.is_ok(), "the live stream of a revoked guest is still open");

    let (c, page) = get(addr, "/", &cookie(&g)).await;
    assert_eq!(c, 401);
    assert!(page.contains("no longer works"), "{page}");
    assert_eq!(get(addr, "/api/status", &cookie(&g)).await.0, 401);
    assert_eq!(get(addr, "/api/status", &cookie(&other)).await.0, 200, "revoke by name ended another guest");
    let (c, _, _) = req(addr, "POST", "/api/credentials/revoke", &[AUTH, JSON], r#"{"name":"guest-k7mq"}"#).await;
    assert_eq!(c, 404);
}

/// G6: a new owner token ends every guest, in the running service and after a stop; the next
/// write keeps none of the old entries.
#[cfg(debug_assertions)]
#[tokio::test]
async fn a_new_owner_token_ends_every_guest_also_across_a_stop() {
    let dir = tempfile::tempdir().unwrap();
    credentials::trust_test_dir(dir.path());
    let (old, new) = ("aaaaaaaaaaaaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbbbbbbbbbbbb");
    write_token(&dir.path().join("web-credentials.toml"), old);
    let (addr, _) = start(dir.path(), true).await;
    let g = guest_as(addr, &bearer(old), "guest-k7mq").await;
    assert_eq!(get(addr, "/api/status", &cookie(&g)).await.0, 200);

    write_token(&dir.path().join("web-credentials.toml"), new);
    let (c, page) = get(addr, "/", &cookie(&g)).await;
    assert_eq!(c, 401);
    assert!(page.contains("Sign in"), "{page}");
    // A stop: a new process with the same files.
    let (addr2, _) = start(dir.path(), true).await;
    assert_eq!(get(addr2, "/api/status", &cookie(&g)).await.0, 401);
    // The next write starts from an empty list.
    let g2 = guest_as(addr2, &bearer(new), "guest-k7mq").await;
    let text = std::fs::read_to_string(guests::path(dir.path())).unwrap();
    assert_eq!(text.matches("[[credential]]").count(), 1, "{text}");
    assert!(!text.contains(&crate::guests::hash_hex(&g)), "{text}");
    assert_eq!(get(addr2, "/api/status", &cookie(&g2)).await.0, 200);
}

/// G7: a guests file that could widen access gives no guest any access; the owner keeps access.
/// The same file with `kind = "view"` lets the cookie in, so the refusal is the file rule.
#[tokio::test]
async fn a_guests_file_that_could_widen_access_lets_no_guest_in() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, _) = start(dir.path(), false).await;
    let secret = "guestsecretguestsecret2345";
    let file = |version: &str, kind: &str, extra: &str| {
        format!(
            "version = {version}\nowner = \"{}\"\n{extra}[[credential]]\nname = \"g\"\nkind = \"{kind}\"\nsecret_sha256 = \"{}\"\ncreated = \"2026-12-20T18:00:00Z\"\nmade_by = \"scan\"\n",
            crate::guests::owner_fingerprint(TOK),
            crate::guests::hash_hex(secret)
        )
    };
    let path = guests::path(dir.path());
    std::fs::write(&path, file("1", "view", "")).unwrap();
    assert_eq!(get(addr, "/api/status", &cookie(secret)).await.0, 200, "the good file");
    for (case, text) in [
        ("kind owner", file("1", "owner", "")),
        ("unknown key", file("1", "view", "role = \"owner\"\n")),
        ("kind full in version 1", file("1", "full", "")),
        ("version 2 with an unknown key", file("2", "view", "old_cookies_ended = false\nrole = \"owner\"\n")),
        ("version 3", file("3", "view", "")),
    ] {
        std::fs::write(&path, &text).unwrap();
        assert_eq!(get(addr, "/api/status", &cookie(secret)).await.0, 401, "{case}");
        assert_eq!(get(addr, "/api/control", &cookie(secret)).await.0, 401, "{case}");
        assert_eq!(get(addr, "/api/status", AUTH).await.0, 200, "{case}: the owner lost access");
    }
    // `web revoke --all` repairs it.
    let (c, _, b) = req(addr, "POST", "/api/credentials/revoke", &[AUTH, JSON], r#"{"all":true}"#).await;
    assert_eq!(c, 200, "{b}");
    assert!(matches!(guests::read(&path), guests::GuestsRead::Good(f) if f.guests.is_empty()));
}

/// G8: the guests file and every answer hold the hash of the guest secret, never the secret.
#[tokio::test]
async fn the_guest_secret_is_stored_only_as_a_hash() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, _) = start(dir.path(), false).await;
    let g = guest(addr, "guest-k7mq").await;
    let text = std::fs::read_to_string(guests::path(dir.path())).unwrap();
    assert!(text.contains(&format!("secret_sha256 = \"{}\"", crate::guests::hash_hex(&g))), "{text}");
    assert!(!text.contains(&g), "the guest secret is in the file: {text}");
    assert!(!text.contains(TOK), "{text}");
    let (c, list) = get(addr, "/api/credentials", AUTH).await;
    assert_eq!(c, 200);
    let v = test_util::json(&list);
    assert_eq!((v[0]["name"].as_str(), v[0]["kind"].as_str()), (Some("guest-k7mq"), Some("view")), "{list}");
    assert!(!list.contains(&g) && !list.contains(&crate::guests::hash_hex(&g)), "{list}");
}

/// G9: a guest above the limit and a used name are refused at the approval with 409; the code stays open.
#[tokio::test]
async fn a_37th_guest_and_a_used_name_get_409() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, _) = start(dir.path(), false).await;
    let first = guest(addr, "phone").await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let body = format!(r#"{{"code":"{code}","kind":"view","name":"phone"}}"#);
    let (c, _, b) = req(addr, "POST", "/api/pair/approve", &[AUTH, JSON], &body).await;
    assert_eq!(c, 409, "a used name: {b}");
    assert_eq!(state(addr, &wait).await, "waiting");

    let list = (0..guests::MAX_OTHER_KEYS).map(|i| key(&format!("g{i}"), KeyKind::View, &format!("s{i}"))).collect();
    write_keys(dir.path(), list);
    let body = format!(r#"{{"code":"{code}","kind":"view","name":"one-more"}}"#);
    let (c, _, b) = req(addr, "POST", "/api/pair/approve", &[AUTH, JSON], &body).await;
    assert_eq!(c, 409, "a 37th guest: {b}");
    assert_eq!(state(addr, &wait).await, "waiting");
    assert_eq!(get(addr, "/api/status", &cookie(&first)).await.0, 401, "the rewritten list keeps only its entries");
}

/// A key of the file for the browser secret `secret`.
fn key(name: &str, kind: KeyKind, secret: &str) -> GuestEntry {
    GuestEntry { kind, ..GuestEntry::view(name, crate::guests::hash_hex(secret), chrono::Utc::now(), "command") }
}

/// Writes the key file for the owner [`TOK`]; the two fields about old cookies are set.
fn write_keys(dir: &Path, entries: Vec<GuestEntry>) {
    let owner = crate::guests::owner_fingerprint(TOK);
    let list = GuestList { owner, old_cookie_until: Some("2027-03-21T10:00:00Z".into()), old_cookies_ended: true, entries };
    guests::write(&guests::path(dir), &from_web(&list)).unwrap();
}

/// Task 0565: until task 0566 a `host` or `full` key of the file lets nobody in, no list shows it
/// and no revoke finds it. Each write (an approval, a revoke of one guest, a revoke of all) keeps
/// it, and the fields about old cookies, as they are.
#[tokio::test]
async fn host_and_full_keys_let_nobody_in_and_every_write_keeps_them() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, _) = start(dir.path(), false).await;
    let full = GuestEntry {
        last_used: Some("2026-12-22".into()),
        label: Some("Chrome, Android".into()),
        ..key("laptop", KeyKind::Full, "fullsecretfullsecretfull23")
    };
    let kept = vec![key("desk", KeyKind::Host, "hostsecrethostsecrethost23"), full];
    let view = GuestEntry { approved_by: Some("laptop".into()), ..key("tablet", KeyKind::View, "viewsecretviewsecretview23") };
    write_keys(dir.path(), [kept.clone(), vec![view]].concat());

    for secret in ["hostsecrethostsecrethost23", "fullsecretfullsecretfull23"] {
        assert_eq!(get(addr, "/api/status", &cookie(secret)).await.0, 401, "{secret}");
    }
    assert_eq!(get(addr, "/api/status", &cookie("viewsecretviewsecretview23")).await.0, 200);
    let (c, _, _) =
        req(addr, "POST", "/api/control/session", &[&cookie("viewsecretviewsecretview23"), JSON], r#"{"point":"B1/F2/R4"}"#).await;
    assert_eq!(c, 403, "a view key is view only");
    let (_, listed) = get(addr, "/api/credentials", AUTH).await;
    assert!(listed.contains("tablet") && !listed.contains("laptop") && !listed.contains("desk"), "{listed}");

    let in_file = || {
        let guests::GuestsRead::Good(f) = guests::read(&guests::path(dir.path())) else { panic!("not a good file") };
        assert_eq!((f.old_cookie_until.as_deref(), f.old_cookies_ended), (Some("2027-03-21T10:00:00Z"), true));
        let (views, others): (Vec<_>, Vec<_>) = to_web(f).entries.into_iter().partition(|e| e.kind == KeyKind::View);
        (others, views.into_iter().map(|e| e.name).collect::<Vec<_>>())
    };
    guest(addr, "phone").await;
    assert_eq!(in_file(), (kept.clone(), vec!["tablet".into(), "phone".into()]), "after an approval");
    for (body, want, views) in [
        (r#"{"name":"tablet"}"#, 200, vec!["phone".to_string()]),
        (r#"{"name":"laptop"}"#, 404, vec!["phone".to_string()]),
        (r#"{"all":true}"#, 200, vec![]),
    ] {
        let (c, _, b) = req(addr, "POST", "/api/credentials/revoke", &[AUTH, JSON], body).await;
        assert_eq!(c, want, "{body}: {b}");
        assert_eq!(in_file(), (kept.clone(), views), "after {body}");
    }
}

/// The Allow page offers view only (checked) and full access; a form approval as view gives a
/// guest cookie, not the owner token.
#[tokio::test]
async fn the_allow_page_approves_view_only_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, _) = start(dir.path(), false).await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let owner = format!("Cookie: linkwatch_token={TOK}");
    let (c, page) = get(addr, &format!("/pair?code={code}"), &owner).await;
    assert_eq!(c, 200);
    assert!(page.contains(r#"value="view" checked"#) && page.contains(r#"value="full""#), "{page}");
    let origin = format!("Origin: http://{addr}");
    let form = "Content-Type: application/x-www-form-urlencoded";
    let (c, _, b) = req(addr, "POST", "/pair", &[&owner, form, &origin], &format!("code={code}&kind=view&name=tablet")).await;
    assert_eq!(c, 200, "{b}");
    let (c, head, _) = req(addr, "GET", "/signin/pair/done", &[&pair(&wait)], "").await;
    assert_eq!(c, 303, "{head}");
    let g = cookie_value(&head, "linkwatch_token").unwrap().to_string();
    assert_ne!(g, TOK);
    let v = test_util::json(&get(addr, "/api/control", &cookie(&g)).await.1);
    assert_eq!(v["access"].as_str(), Some("view"));
    assert!(get(addr, "/api/credentials", AUTH).await.1.contains("\"tablet\""));
}

/// Review 0494 r1 f1: the public sign-in paths answer the same for the owner cookie, a guest cookie
/// and a stale cookie. A cookie there never counts as a token try (task 0494), so an answer that
/// changed with the role would let a stranger test cookie guesses with no limit.
#[tokio::test]
async fn the_sign_in_paths_answer_the_same_for_owner_guest_and_stale_cookies() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, _) = start(dir.path(), false).await;
    let g = guest(addr, "guest-k7mq").await;
    // One waiting browser: each answer shows its code, not a new one. The seconds left can change
    // between two answers, so digits are not compared.
    let (_, wait) = new_code(addr, "/signin", &[]).await;
    let shape = |s: &str| s.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>();
    let kept = |h: &str| ["location:", "set-cookie:", "content-type:"].iter().any(|k| h.starts_with(k));
    for path in ["/signin", "/signin.css", "/signin.js", "/signin/pair/status", "/signin/pair/done"] {
        let mut answers = Vec::new();
        for value in [TOK, g.as_str(), "an-old-token-0123456789"] {
            let c = format!("Cookie: linkwatch_pair={wait}; linkwatch_token={value}");
            let (code, head, body) = req(addr, "GET", path, &[&c], "").await;
            let head: Vec<&str> = head.lines().filter(|h| kept(h)).collect();
            answers.push((code, head.join("\n"), shape(&body)));
        }
        assert_eq!(answers[1], answers[0], "{path}: a guest cookie and the owner cookie get other answers");
        assert_eq!(answers[2], answers[0], "{path}: a stale cookie and the owner cookie get other answers");
    }
}
