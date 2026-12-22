//! The browser on the measuring computer (task 0567, docs/design/home-mode.md §2, §3, §5). The state
//! tables are in `caller`; the revoke table is tested in `key_tests`.

use super::test_keys::*;
use super::test_util::{AUTH, TOK, json};
use super::*;
use crate::guests::{Guests, hash_hex};
use crate::host_link::{HostLink, Moment};
use lw_config::guests;

const DESK: &str = "hostsecrethostsecrethost23";
const LAPTOP: &str = "fullsecretfullsecretfull23";
const VIEW: &str = "viewsecretviewsecretview23";
const LOOPBACK: &str = "127.0.0.1:8080";

const fn place<'a>(peer: &'a str, local: &'a str, host: &'a str) -> Place<'a> {
    Place { peer, local, host }
}

/// A client on the host: loopback and the own address, also IPv4-mapped (`listen = "[::]"`).
const ON_HOST: [Place<'static>; 5] = [
    place("127.0.0.1", "127.0.0.1", LOOPBACK),
    place("::ffff:127.0.0.1", "::ffff:127.0.0.1", LOOPBACK),
    place("::1", "::1", "[::1]:8080"),
    place(AT_HOST, AT_HOST, HOST),
    place("::ffff:192.0.2.10", "::ffff:192.0.2.10", HOST),
];
/// Another device. The last one says that it is on the host; only the addresses count.
const FROM_LAN: [Place<'static>; 3] =
    [place(FAR, AT_HOST, HOST), place("::ffff:192.0.2.77", "::ffff:192.0.2.10", HOST), place(FAR, AT_HOST, LOOPBACK)];

fn one_of_each() -> GuestList {
    list(vec![key("desk", KeyKind::Host, DESK), key("laptop", KeyKind::Full, LAPTOP), key("tv", KeyKind::View, VIEW)])
}

/// The code of a new link.
async fn new_link(st: &AppState) -> String {
    let got = ask_at(st, ON_HOST[0], ("POST", "/api/host/link"), &[AUTH, NO_ORIGIN], "{}").await;
    assert_eq!(got.code, 200, "{}", got.body);
    let v = json(&got.body);
    assert_eq!(v["life_s"], 60, "{v}");
    v["code"].as_str().unwrap().to_string()
}

async fn open(st: &AppState, at: Place<'_>, code: &str, headers: &[&str]) -> Got {
    ask_at(st, at, ("GET", &format!("/open?code={code}")), headers, "").await
}

/// Tables 1 and 2 of `caller`: each credential at each place. A refused approval gives the waiting
/// browser nothing. The rejected cases of the task are the rows of the full key and of nobody on the
/// host: that is what a client of a proxy on the host looks like.
#[tokio::test]
async fn only_a_host_request_gives_full_access_and_only_the_command_makes_a_link() {
    let token = format!("?token={TOK}");
    // (who, header, query, [full approval, new link, list of the keys] on the host, the same from the LAN)
    let rows = [
        ("the owner token as Bearer", AUTH.to_string(), "", [200, 200, 200], [403, 403, 200]),
        ("a host key", with(DESK), "", [200, 403, 200], [401, 401, 401]),
        ("a full key", with(LAPTOP), "", [403, 403, 200], [403, 403, 200]),
        ("a view key", with(VIEW), "", [403, 403, 403], [403, 403, 403]),
        ("an old cookie", with(TOK), "", [403, 403, 200], [403, 403, 200]),
        ("the owner token in the URL", "X-None: 1".into(), token.as_str(), [403, 403, 200], [403, 403, 200]),
        ("nobody", "X-None: 1".into(), "", [401, 401, 401], [401, 401, 401]),
    ];
    let places = ON_HOST.iter().map(|p| (p, true)).chain(FROM_LAN.iter().map(|p| (p, false)));
    for (at, on_host) in places {
        for (who, header, query, there, far) in &rows {
            for open_view in [false, true] {
                let [approve, link, read] = if on_host { there } else { far };
                let case = format!("{who} at {at:?}, open view {open_view}");
                for (path, body) in [("/pair", "code={code}&kind=full"), ("/api/pair/approve", r#"{"code":"{code}","kind":"full"}"#)] {
                    let dir = tempfile::tempdir().unwrap();
                    write_list(dir.path(), &one_of_each());
                    let st = AppState { open_view, ..state_in(dir.path(), Live::new()) };
                    let (code, wait) = waiting(&st).await;
                    let page = ask_at(&st, *at, ("GET", &format!("/pair?code={code}")), &[header], "").await;
                    if query.is_empty() {
                        assert_eq!(page.body.contains(r#"value="full""#), *approve == 200, "{case}: the page: {}", page.body);
                    }
                    let got = ask_at(&st, *at, ("POST", &format!("{path}{query}")), &[header], &body.replace("{code}", &code)).await;
                    assert_eq!(got.code, *approve, "{case}: {path}: {}", got.body);
                    let claimed = ask(&st, FAR, ("GET", "/signin/pair/done"), &[&wait], "").await;
                    assert_eq!(claimed.cookie.is_some(), *approve == 200, "{case}: {path}");
                    let full = keys_in(dir.path()).entries.iter().filter(|k| k.kind == KeyKind::Full).count();
                    // An old cookie that opens `/pair` gets its own key.
                    let own = usize::from(*who == "an old cookie");
                    assert_eq!(full, 1 + own + usize::from(*approve == 200), "{case}: {path}");

                    let got = ask_at(&st, *at, ("POST", &format!("/api/host/link{query}")), &[header], "{}").await;
                    assert_eq!(got.code, *link, "{case}: a link: {}", got.body);
                    assert_eq!(got.body.contains(r#""code""#), *link == 200, "{case}: {}", got.body);
                    let got = ask_at(&st, *at, ("GET", &format!("/api/credentials{query}")), &[header], "").await;
                    assert_eq!(got.code, *read, "{case}: the list: {}", got.body);
                }
            }
        }
    }
}

/// The link works once, only on the host. What another device, a link preview or a wrong code does
/// leaves it as it is.
#[tokio::test]
async fn a_link_signs_in_one_browser_on_the_host() {
    for at in ON_HOST {
        let dir = tempfile::tempdir().unwrap();
        write_list(dir.path(), &one_of_each());
        let st = state_in(dir.path(), Live::new());
        let code = new_link(&st).await;
        assert!(code.len() == 26 && code.bytes().all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b)), "{code}");

        for far in FROM_LAN {
            for header in ["X-None: 1", AUTH, &with(DESK), &with(LAPTOP)] {
                let got = open(&st, far, &code, &[header]).await;
                assert_eq!((got.code, got.cookie), (403, None), "{far:?}");
                assert!(got.body.contains("only in a browser on the measuring computer"), "{far:?}: {}", got.body);
            }
        }
        let foreign = open(&st, Place { host: "evil.example", ..at }, &code, &[]).await;
        assert_eq!((foreign.code, foreign.cookie), (403, None), "a foreign Host");
        let head = ask_at(&st, at, ("HEAD", &format!("/open?code={code}")), &[], "").await;
        assert_eq!((head.code, head.cookie), (200, None), "HEAD");
        for wrong in ["", "abcdefghijklmnopqrstuvwxyz", &code[..25]] {
            let got = open(&st, at, wrong, &[]).await;
            assert_eq!((got.code, got.cookie), (403, None), "{wrong}");
        }

        let got = open(&st, at, &code, &["User-Agent: Mozilla/5.0 (X11; Linux x86_64) Firefox/140.0"]).await;
        assert_eq!((got.code, got.location.as_str()), (303, "/#access"), "{at:?}: {}", got.body);
        let cookie = with(&got.cookie.unwrap());
        let keys = keys_in(dir.path()).entries;
        assert_eq!((keys.len(), keys[3].kind, keys[3].made_by.as_str()), (4, KeyKind::Host, "open"), "{at:?}");
        assert_eq!(keys[3].label.as_deref(), Some("Firefox, Linux"));

        let again = open(&st, at, &code, &[]).await;
        assert_eq!((again.code, again.cookie), (403, None), "a second browser");
        assert!(again.body.contains("This link no longer works"), "{}", again.body);
        let again = open(&st, at, &code, &[&cookie]).await;
        assert_eq!((again.code, again.location.as_str(), again.cookie), (303, "/#access", None), "the browser loads the link twice");
        assert_eq!(keys_in(dir.path()).entries.len(), 4);
    }
}

/// A new link ends the one before it, and a new link in a signed-in browser replaces its key.
#[tokio::test]
async fn one_link_and_one_key_for_one_browser() {
    let dir = tempfile::tempdir().unwrap();
    let st = state_in(dir.path(), Live::new());
    let (old, new) = (new_link(&st).await, new_link(&st).await);
    assert_eq!(open(&st, ON_HOST[0], &old, &[]).await.code, 403, "the link before");
    let first = with(&open(&st, ON_HOST[0], &new, &[]).await.cookie.unwrap());
    let second = with(&open(&st, ON_HOST[0], &new_link(&st).await, &[&first]).await.cookie.unwrap());
    assert_eq!(keys_in(dir.path()).entries.len(), 1);
    for (cookie, want) in [(first, 401), (second, 200)] {
        assert_eq!(ask_at(&st, ON_HOST[0], ("GET", "/api/credentials"), &[&cookie], "").await.code, want);
    }
}

/// 60 seconds by the clock that says more: the computer slept (only the wall clock went on), or the
/// wall clock was set back. A new owner token ends the link.
#[test]
fn a_link_ends_after_60_seconds_and_with_the_owner_token() {
    let at = |mono: u64, wall: u64| Moment { mono: Duration::from_secs(mono), wall: Duration::from_secs(wall) };
    let rows = [
        ("at once", at(100, 1000), TOK, true),
        ("59 s", at(159, 1059), TOK, true),
        ("60 s", at(160, 1060), TOK, false),
        ("the computer slept", at(101, 5000), TOK, false),
        ("the clock was set back", at(160, 10), TOK, false),
        ("the clock was set back at once", at(110, 10), TOK, true),
        ("a new owner token", at(101, 1001), "another-token", false),
    ];
    for (case, now, owner, works) in rows {
        let link = HostLink::new();
        let code = link.make(at(100, 1000), TOK).unwrap();
        assert!(!link.take(at(100, 1000), TOK, "wrong"), "{case}");
        assert_eq!(link.take(now, owner, &code), works, "{case}");
        assert!(!link.take(at(100, 1000), TOK, &code), "{case}: a second time");
    }
}

/// A 5th `host` key takes the place of the one with the oldest use, also when the list of the other
/// keys is full. It takes no place of a `full` or `view` key.
#[test]
fn a_fifth_host_key_replaces_the_oldest_host_key() {
    assert_eq!(limits::HOST_KEYS_MAX, guests::MAX_HOST_KEYS);
    // (case, the day made and the day of the last use of the keys a, b, c and d, which one goes)
    let rows = [
        ("the oldest use", [("01", Some("20")), ("02", Some("10")), ("03", Some("18")), ("04", Some("19"))], "b"),
        ("never used", [("01", Some("20")), ("02", Some("10")), ("03", None), ("04", Some("19"))], "c"),
        ("all never used", [("02", None), ("03", None), ("01", None), ("04", None)], "c"),
        ("one day, one was never used", [("05", Some("05")), ("05", Some("05")), ("05", Some("05")), ("05", None)], "d"),
    ];
    for (case, hosts, gone) in rows {
        let dir = tempfile::tempdir().unwrap();
        let mut keys: Vec<_> = (0..guests::MAX_OTHER_KEYS)
            .map(|i| key(&format!("g{i}"), if i % 2 == 0 { KeyKind::Full } else { KeyKind::View }, &format!("s{i}")))
            .collect();
        // Older than every host key.
        keys.iter_mut().for_each(|k| k.created = "2026-11-01T10:00:00Z".into());
        for (name, (made, used)) in ["a", "b", "c", "d"].iter().zip(hosts) {
            keys.push(GuestEntry {
                created: format!("2026-12-{made}T10:00:00Z"),
                last_used: used.map(|d| format!("2026-12-{d}")),
                ..key(name, KeyKind::Host, name)
            });
        }
        write_list(dir.path(), &list(keys.clone()));
        let clock = clock_at("2026-12-21T10:00:00Z", true);
        let new = GuestEntry::new("e", KeyKind::Host, hash_hex(DESK), &clock, "open");
        Guests::new(Some(store(dir.path()))).add_host(TOK, new.clone(), None, &clock).unwrap();
        keys.retain(|k| k.name != gone);
        keys.push(new);
        assert_eq!(keys_in(dir.path()).entries, keys, "{case}");
    }
}

/// Table 3 of `caller`, for every route that changes something: a request with a cookie needs the
/// `Origin` of this host with its port.
#[tokio::test]
async fn a_request_with_a_cookie_needs_the_origin_of_this_host() {
    const REFUSED: &str = "cross-origin request refused: a request with a cookie";
    let routes = [
        ("POST", "/api/control/session"),
        ("POST", "/api/control/cancel"),
        ("POST", "/api/mark"),
        ("POST", "/api/level"),
        ("POST", "/api/start-check"),
        ("POST", "/api/credentials/revoke"),
        ("POST", "/api/pair/approve"),
        ("POST", "/api/pair/match"),
        ("POST", "/api/pair/reject"),
        ("POST", "/pair"),
        ("POST", "/signin"),
        ("DELETE", "/api/later"),
    ];
    let same = format!("Origin: http://{HOST}");
    // (`Origin`, another header, goes on)
    let origins = [
        (NO_ORIGIN, "X-None: 1", false),
        (NO_ORIGIN, "Sec-Fetch-Site: same-origin", false),
        ("Origin: http://192.0.2.10:9090", "Sec-Fetch-Site: same-site", false),
        ("Origin: http://192.0.2.10", "X-None: 1", false),
        ("Origin: http://evil.example", "X-None: 1", false),
        ("Origin: null", "X-None: 1", false),
        ("Origin: null", "Sec-Fetch-Site: same-origin", true),
        (&same, "X-None: 1", true),
    ];
    let dir = tempfile::tempdir().unwrap();
    write_list(dir.path(), &one_of_each());
    let st = state_in(dir.path(), Live::new());
    for (method, path) in routes {
        for (origin, other, goes_on) in origins {
            for cookie in [with(DESK), with(LAPTOP), with(TOK)] {
                let got = ask(&st, AT_HOST, (method, path), &[&cookie, origin, other], "{}").await;
                let refused = got.code == 403 && got.body.starts_with(REFUSED);
                assert_eq!(refused, !goes_on, "{method} {path}, {origin}, {other}: {} {}", got.code, got.body);
            }
        }
        let got = ask(&st, AT_HOST, (method, path), &[AUTH, NO_ORIGIN], "{}").await;
        assert!(!got.body.contains("cross-origin"), "{method} {path}: Bearer: {}", got.body);
    }
    assert_eq!(keys_in(dir.path()), one_of_each_as_stored(&keys_in(dir.path())), "a refused request changed a key");
}

/// The keys of [`one_of_each`] with the dates of `now`: only the time of the test differs.
fn one_of_each_as_stored(now: &GuestList) -> GuestList {
    let mut want = one_of_each();
    for (w, n) in want.entries.iter_mut().zip(&now.entries) {
        (w.created, w.expires, w.last_used) = (n.created.clone(), n.expires.clone(), n.last_used.clone());
    }
    want
}

/// Review 0566 f2: a client that keeps no cookie loads the page many times. It gets in each time,
/// makes at most 12 keys, and leaves places for the other ways to sign in.
#[tokio::test]
async fn an_old_cookie_that_stays_cannot_fill_the_key_list() {
    let dir = tempfile::tempdir().unwrap();
    let st = state_in(dir.path(), Live::new());
    for i in 0..2 * guests::MAX_OTHER_KEYS {
        let got = ask(&st, FAR, ("GET", if i % 2 == 0 { "/" } else { "/pair" }), &[&with(TOK)], "").await;
        assert_ne!(got.code, 401, "page load {i}");
    }
    let made = keys_in(dir.path()).entries;
    assert_eq!(made.len(), 12);
    assert!(made.iter().all(|k| k.made_by == "old_cookie"));
    assert_eq!(ask(&st, FAR, ("GET", "/api/status"), &[&with(TOK)], "").await.code, 200, "the old cookie works on");
    // It cannot approve without a key; the page and the API say what gives one, and that works.
    for (path, body) in [("/pair", "code=k7mq2xfp&kind=view"), ("/api/pair/approve", r#"{"code":"k7mq2xfp","kind":"view"}"#)] {
        let got = ask(&st, FAR, ("POST", path), &[&with(TOK)], body).await;
        assert!(got.code == 403 && got.body.contains("sign in again with the token"), "{path}: {} {}", got.code, got.body);
    }
    let form = format!("token={TOK}&next=%2F");
    assert!(ask(&st, FAR, ("POST", "/signin"), &[&with(TOK)], &form).await.cookie.is_some(), "a sign-in with the token");

    // A revoke makes a place again.
    let body = format!(r#"{{"name":"{}"}}"#, made[0].name);
    assert_eq!(ask(&st, AT_HOST, ("POST", "/api/credentials/revoke"), &[AUTH], &body).await.code, 200);
    assert!(ask(&st, FAR, ("GET", "/"), &[&with(TOK)], "").await.cookie.is_some());
}

/// The sign-in page starts with the command only for a browser on the host that uses a loopback
/// name; at `localhost` it also links to the address of the command.
#[tokio::test]
async fn the_sign_in_page_starts_with_the_command_on_the_host() {
    let v4 = "http://127.0.0.1:8080/";
    // (place, the block, the link to the address)
    let rows = [
        (ON_HOST[0], true, None),
        (ON_HOST[1], true, None),
        (ON_HOST[2], true, None),
        (place("127.0.0.1", "127.0.0.1", "localhost:8080"), true, Some(v4)),
        (place("::ffff:127.0.0.1", "::ffff:127.0.0.1", "LOCALHOST:8080"), true, Some(v4)),
        (place("::1", "::1", "localhost:8080"), true, Some("http://[::1]:8080/")),
        (ON_HOST[3], false, None),
        (FROM_LAN[0], false, None),
        (FROM_LAN[2], false, None),
        (place(FAR, AT_HOST, "localhost:8080"), false, None),
        (place("127.0.0.1", "127.0.0.1", "nas.lan"), false, None),
    ];
    let dir = tempfile::tempdir().unwrap();
    for (at, shown, link) in rows {
        for (path, lang, title) in [
            ("/signin", "en", "Sign in on this computer"),
            ("/signin", "uk", "Вхід на цьому комп'ютері"),
            ("/", "en", "Sign in on this computer"),
        ] {
            let st = state_in(dir.path(), Live::new());
            let case = format!("{at:?} {path} {lang}");
            let got = ask_at(&st, at, ("GET", path), &[&format!("Accept-Language: {lang}")], "").await;
            let block = got.body.find(r#"<section id="host">"#);
            assert_eq!(block.is_some(), shown, "{case}: {}", got.body);
            let Some(start) = block else { continue };
            assert!(start < got.body.find(r#"id="pair-code""#).unwrap() && start < got.body.find(r#"name="token""#).unwrap(), "{case}");
            let text = got.body[start..].split("</section>").next().unwrap();
            assert!(text.contains(title) && text.contains("<code>sudo linkwatch web open</code>"), "{case}: {text}");
            assert_eq!(text.split_once("href=\"").map(|(_, l)| l.split('"').next().unwrap()), link, "{case}: {text}");
        }
    }
}
