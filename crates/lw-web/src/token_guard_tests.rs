//! The wrong-token limit (release security review should 1, task 0493): the count per peer, and
//! the 429 of the server for `POST /signin`, `?token=` and `Authorization: Bearer`.

use super::test_keys::{AT_HOST, FAR, NO_ORIGIN, ask, key, list, set_synced, state_in, with, write_list};
use super::test_util::{AUTH, TOK, raw, status_and_body};
use super::token_guard::TokenGuard;
use super::*;
use crate::limits::{WRONG_TOKEN_MAX, WRONG_TOKEN_PEERS, WRONG_TOKEN_WINDOW_S};
use std::net::{IpAddr, Ipv4Addr};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const T0: Duration = Duration::from_secs(5);
/// Another peer on the same host.
const OTHER: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

/// `n` different wrong values of `ip` at `now`; the count of `true` (log moments).
fn wrong_n(g: &TokenGuard, ip: IpAddr, n: u32, tag: &str, now: Duration) -> usize {
    (0..n).filter(|i| g.check_at(ip, Some(format!("{tag}-{i}").as_bytes()), now) == Ok(true)).count()
}

/// The seconds that `ip` waits: what a right token of it gets.
fn wait(g: &TokenGuard, ip: IpAddr, now: Duration) -> Option<u64> {
    g.check_at(ip, None, now).err()
}

// ---------- the count ----------

#[test]
fn the_limit_is_per_peer_and_ends_with_its_window() {
    let g = TokenGuard::new();
    let (a, b) = (ip("192.0.2.7"), ip("192.0.2.8"));
    assert_eq!(wrong_n(&g, a, WRONG_TOKEN_MAX - 1, "x", T0), 0);
    assert_eq!(wait(&g, a, T0), None, "below the limit");
    assert_eq!(wrong_n(&g, a, 1, "y", T0), 1, "the try that reaches the limit is the log moment");
    let later = T0 + Duration::from_secs(20);
    assert_eq!(wait(&g, a, later), Some(WRONG_TOKEN_WINDOW_S - 20));
    assert_eq!(wait(&g, b, later), None, "another peer is not slowed");
    // More wrong tries in the window give no second log line and do not extend the wait.
    assert_eq!(wrong_n(&g, a, 5, "z", later), 0);
    assert_eq!(wait(&g, a, later), Some(WRONG_TOKEN_WINDOW_S - 20));
    // Window rollover: the peer may try again, and the count starts at zero.
    let next = T0 + Duration::from_secs(WRONG_TOKEN_WINDOW_S);
    assert_eq!(wait(&g, a, next), None, "the wait ends with the window");
    assert_eq!(wrong_n(&g, a, WRONG_TOKEN_MAX - 1, "n", next), 0);
    assert_eq!(wait(&g, a, next), None, "the new window counts from zero");
    assert_eq!(wrong_n(&g, a, 1, "m", next), 1, "one log line in the new window");
}

#[test]
fn the_same_wrong_value_again_counts_once() {
    // An old cookie of the owner goes with each request of the UI: it must never lock them out.
    let g = TokenGuard::new();
    let a = ip("192.0.2.7");
    for _ in 0..50 {
        let _ = g.check_at(a, Some(b"old-cookie-value-1234"), T0);
    }
    assert_eq!(wait(&g, a, T0), None);
}

#[test]
fn ipv4_mapped_counts_as_its_ipv4_and_ipv6_counts_per_address() {
    let g = TokenGuard::new();
    wrong_n(&g, ip("192.0.2.7"), 5, "v4", T0);
    wrong_n(&g, ip("::ffff:192.0.2.7"), 5, "mapped", T0);
    assert!(wait(&g, ip("192.0.2.7"), T0).is_some(), "the IPv4-mapped form is the same peer");
    assert!(wait(&g, ip("::ffff:192.0.2.7"), T0).is_some());
    assert_eq!(wait(&g, ip("192.0.2.8"), T0), None);
    // Task 0493 r1 f2: a home LAN is one /64, so a count per /64 lets one device lock out every
    // other. 10 wrong tokens of one address; the owner's phone in the same /64 is not slowed.
    wrong_n(&g, ip("2001:db8:5:1::66"), WRONG_TOKEN_MAX, "lan", T0);
    assert!(wait(&g, ip("2001:db8:5:1::66"), T0).is_some());
    assert_eq!(wait(&g, ip("2001:db8:5:1::9"), T0), None, "another address of the same /64");
}

#[test]
fn the_table_stays_bounded_and_keeps_a_waiting_peer() {
    let g = TokenGuard::new();
    let a = ip("198.51.100.1");
    wrong_n(&g, a, WRONG_TOKEN_MAX, "a", T0);
    for i in 0..4 * WRONG_TOKEN_PEERS {
        let other = IpAddr::from([10, (i >> 16) as u8, (i >> 8) as u8, i as u8]);
        let _ = g.check_at(other, Some(b"one-guess-only"), T0);
    }
    assert!(g.peers() <= WRONG_TOKEN_PEERS, "{} peers", g.peers());
    assert!(wait(&g, a, T0).is_some(), "many other peers pushed a waiting peer out");
}

/// Review 0568 r2 N6: the server compares many requests at the same time, and each one is answered as
/// this count says. No look at the limit comes before it, so no request keeps an older "may go on".
#[test]
fn parallel_requests_get_ten_answers() {
    let g = TokenGuard::new();
    let a = ip("192.0.2.7");
    wrong_n(&g, a, WRONG_TOKEN_MAX - 1, "x", T0);
    let start = std::sync::Barrier::new(16);
    let answers: usize = std::thread::scope(|s| {
        let tries: Vec<_> = (0..16)
            .map(|i| {
                let (g, start) = (&g, &start);
                s.spawn(move || {
                    start.wait();
                    g.check_at(a, Some(format!("parallel-{i}").as_bytes()), T0).is_ok()
                })
            })
            .collect();
        tries.into_iter().map(|t| usize::from(t.join().unwrap())).sum()
    });
    assert_eq!(answers, 1, "one try was left");
    assert_eq!(g.check_at(a, None, T0), Err(WRONG_TOKEN_WINDOW_S), "a right token after the tenth wrong one");
}

// ---------- the server ----------

/// A server with the token [`TOK`].
async fn start_tok() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let d = PathBuf::from("/nonexistent");
    tokio::spawn(serve_on_with_opts(
        listener,
        Live::new(),
        d,
        None,
        Some(TOK.into()),
        None,
        WebRouterOpts::default(),
        std::future::pending(),
    ));
    addr
}

/// One way to give a token.
#[derive(Clone, Copy, Debug)]
enum Way {
    Form,
    Query,
    Bearer,
    /// A cookie on an API path.
    Cookie,
    /// A cookie on `GET /pair`: its answer depends on the role, so the cookie counts.
    PairCookie,
    /// A cookie on `POST /signin.css`: a guest gets 403, so the cookie counts.
    CookiePostCss,
    /// `?token=` on the sign-in page.
    QueryOnSignin,
    /// A Bearer token on the style of the sign-in page.
    BearerOnCss,
    /// A cookie on a sign-in path whose answer is the same for each role: it never counts.
    CookieOn(&'static str),
}

impl Way {
    /// The answer to a wrong `value` before the limit; None when the test does not check it.
    fn normal(self) -> Option<u16> {
        match self {
            Self::Form | Self::Query | Self::Bearer | Self::Cookie => Some(401),
            Self::QueryOnSignin => Some(303),
            Self::BearerOnCss | Self::CookieOn(_) => Some(200),
            Self::PairCookie | Self::CookiePostCss => None,
        }
    }
}

/// `GET path` with one more header line `line`.
fn get_with(addr: SocketAddr, path: &str, line: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\n{line}\r\nConnection: close\r\n\r\n")
}

/// The request that gives `value` the way `way`.
fn request(addr: SocketAddr, way: Way, value: &str) -> String {
    let cookie = format!("Cookie: linkwatch_token={value}");
    match way {
        Way::Cookie => get_with(addr, "/api/status", &cookie),
        Way::PairCookie => get_with(addr, "/pair", &cookie),
        Way::CookiePostCss => get_with(addr, "/signin.css", &format!("{cookie}\r\nContent-Length: 0")).replacen("GET", "POST", 1),
        Way::CookieOn(path) => get_with(addr, path, &cookie),
        Way::QueryOnSignin => format!("GET /signin?token={value} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
        Way::BearerOnCss => get_with(addr, "/signin.css", &format!("Authorization: Bearer {value}")),
        Way::Form => {
            let body = format!("token={value}");
            format!(
                "POST /signin HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nConnection: close\r\n\
                 Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
        }
        Way::Query => format!("GET /api/status?token={value} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
        Way::Bearer => format!("GET /api/status HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {value}\r\nConnection: close\r\n\r\n"),
    }
}

/// Status, lower-case head and body of `way` with `value` from 127.0.0.1.
async fn give(addr: SocketAddr, way: Way, value: &str) -> (u16, String, String) {
    let text = raw(addr, &request(addr, way, value)).await;
    let head = text.split_once("\r\n\r\n").map_or(text.as_str(), |(h, _)| h).to_ascii_lowercase();
    let (code, body) = status_and_body(&text);
    (code, head, body)
}

/// The status of `req` sent from the source address `src` (another peer on the same host).
async fn status_from(addr: SocketAddr, src: Ipv4Addr, req: &str) -> u16 {
    let sock = tokio::net::TcpSocket::new_v4().unwrap();
    sock.bind(SocketAddr::from((src, 0))).unwrap();
    let mut s = sock.connect(addr).await.unwrap();
    s.write_all(req.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut buf)).await.unwrap().unwrap();
    status_and_body(&String::from_utf8_lossy(&buf)).0
}

fn guess(i: usize) -> String {
    format!("wrongguess{i:02}abcdefgh")
}

/// The 429 of the limit: `Retry-After` within the window, and no guess in the answer.
fn assert_limited(code: u16, head: &str, body: &str, what: &str) {
    assert_eq!(code, 429, "{what}: {body}");
    let wait: u64 = head
        .lines()
        .find_map(|l| l.strip_prefix("retry-after:"))
        .unwrap_or_else(|| panic!("{what}: no Retry-After"))
        .trim()
        .parse()
        .unwrap();
    assert!((1..=WRONG_TOKEN_WINDOW_S).contains(&wait), "{what}: Retry-After {wait}");
    assert!(!body.contains("wrongguess") && !head.contains("wrongguess"), "{what}: the answer shows a guess");
}

/// Rejects of should 1: the 11th wrong token of one peer in a minute gets 429, for each way alone
/// and for the three ways together; the 10 before it get the normal answer. Task 0494: a Bearer
/// or `?token=` counts on the sign-in paths too, and a cookie still counts on an API path and on
/// `/pair`, and on any method but GET of a sign-in path.
#[tokio::test]
async fn the_eleventh_wrong_token_of_a_peer_gets_429() {
    let max = WRONG_TOKEN_MAX as usize;
    let mixed: Vec<Way> = (0..max).map(|i| [Way::Form, Way::Query, Way::Bearer][i % 3]).collect();
    let rows: [(&str, Vec<Way>, Way); 9] = [
        ("form", vec![Way::Form; max], Way::Form),
        ("query", vec![Way::Query; max], Way::Query),
        ("bearer", vec![Way::Bearer; max], Way::Bearer),
        ("three ways", mixed, Way::Form),
        ("cookie on an API path", vec![Way::Cookie; max], Way::Cookie),
        ("cookie on /pair", vec![Way::PairCookie; max], Way::PairCookie),
        ("cookie on POST /signin.css", vec![Way::CookiePostCss; max], Way::CookiePostCss),
        ("?token= on /signin", vec![Way::QueryOnSignin; max], Way::QueryOnSignin),
        ("bearer on /signin.css", vec![Way::BearerOnCss; max], Way::BearerOnCss),
    ];
    for (what, ways, last) in rows {
        let addr = start_tok().await;
        for (i, way) in ways.into_iter().enumerate() {
            let (code, _, body) = give(addr, way, &guess(i)).await;
            if let Some(want) = way.normal() {
                assert_eq!(code, want, "{what}: try {} ({way:?}): {body}", i + 1);
            }
            assert_ne!(code, 429, "{what}: try {} ({way:?})", i + 1);
        }
        let (code, head, body) = give(addr, last, &guess(99)).await;
        assert_limited(code, &head, &body, what);
    }
}

/// A peer that waits cannot try the right token either (else the limit would not stop a guess
/// loop), but another peer is not slowed: a stranger cannot lock the owner out.
#[tokio::test]
async fn a_waiting_peer_does_not_slow_another_peer() {
    let addr = start_tok().await;
    for i in 0..WRONG_TOKEN_MAX as usize {
        give(addr, Way::Bearer, &guess(i)).await;
    }
    let (code, head, body) = give(addr, Way::Bearer, TOK).await;
    assert_limited(code, &head, &body, "the right token of the waiting peer");
    for way in [Way::Bearer, Way::Query] {
        assert_eq!(status_from(addr, OTHER, &request(addr, way, TOK)).await, 200, "{way:?} from another peer");
    }
    assert_eq!(status_from(addr, OTHER, &request(addr, Way::Form, TOK)).await, 303, "the form from another peer");
}

/// Task 0493 r1 f4: a table full of waiting peers drops none of them, so a peer with many
/// addresses cannot reset its own count: a new address with a wrong token waits too. A right token
/// from a new address is never refused because the table is full.
#[tokio::test]
async fn a_full_table_of_waiting_peers_keeps_them_and_lets_the_right_token_in() {
    let addr = start_tok().await;
    let src = |i: usize| Ipv4Addr::new(127, 1, (i >> 8) as u8, i as u8);
    let max = WRONG_TOKEN_MAX as usize;
    for i in 1..=WRONG_TOKEN_PEERS {
        for t in 0..max {
            assert_eq!(status_from(addr, src(i), &request(addr, Way::Bearer, &guess(t))).await, 401, "address {i} try {t}");
        }
    }
    let new = WRONG_TOKEN_PEERS + 1;
    assert_eq!(status_from(addr, src(new), &request(addr, Way::Bearer, &guess(0))).await, 429, "a new address with a wrong token");
    for t in 1..max {
        status_from(addr, src(new), &request(addr, Way::Bearer, &guess(t))).await;
    }
    assert_eq!(status_from(addr, src(1), &request(addr, Way::Bearer, &guess(50))).await, 429, "address 1 no longer waits");
    // Task 0494 (0493 r2 f2): a device with a stale cookie on a new address still gets the
    // sign-in form; every counted wrong token from a new address still waits.
    let with_stale = |r: String| r.replacen("Connection: close\r\n", &format!("Connection: close\r\nCookie: linkwatch_token={OLD}\r\n"), 1);
    let rows: [(&str, String, u16); 8] = [
        ("stale cookie, GET /signin", request(addr, Way::CookieOn("/signin"), OLD), 200),
        ("stale cookie, GET /signin.css", request(addr, Way::CookieOn("/signin.css"), OLD), 200),
        ("stale cookie, POST /signin, right token", with_stale(request(addr, Way::Form, TOK)), 303),
        ("stale cookie, POST /signin, wrong token", with_stale(request(addr, Way::Form, &guess(60))), 429),
        ("stale cookie, GET /api/status", request(addr, Way::Cookie, OLD), 429),
        ("wrong ?token= on /signin", request(addr, Way::QueryOnSignin, &guess(61)), 429),
        ("wrong Bearer on /signin.css", request(addr, Way::BearerOnCss, &guess(62)), 429),
        ("right Bearer", request(addr, Way::Bearer, TOK), 200),
    ];
    for (k, (what, req, want)) in rows.into_iter().enumerate() {
        assert_eq!(status_from(addr, src(new + 1 + k), &req).await, want, "a new address: {what}");
    }
}

/// Task 0494 (0493 r2 f2, f3): a cookie on a sign-in path whose answer is the same for each role
/// never counts: a browser with a stale cookie loads the form and its style as often as it needs.
#[tokio::test]
async fn a_cookie_on_the_sign_in_paths_never_counts() {
    for path in ["/signin", "/signin.css", "/signin.js", "/signin/pair/status"] {
        let addr = start_tok().await;
        let way = Way::CookieOn(path);
        for i in 0..3 * WRONG_TOKEN_MAX as usize {
            let (code, _, body) = give(addr, way, &guess(i)).await;
            assert_eq!(Some(code), way.normal(), "{path}: cookie {}: {body}", i + 1);
        }
        assert_eq!(give(addr, Way::Bearer, TOK).await.0, 200, "{path}: the cookies were counted");
    }
}

/// An old cookie of the owner: a token that is no longer the configured one.
const OLD: &str = "an-old-token-0123456789";

/// One wrong typed try `i` in a browser with the old cookie: `POST /signin` gives the 401 page,
/// and the page loads its style with the same cookie.
async fn typed_in_browser(addr: SocketAddr, i: usize) {
    let cookie = format!("Connection: close\r\nCookie: linkwatch_token={OLD}\r\n");
    let typed = request(addr, Way::Form, &guess(i)).replacen("Connection: close\r\n", &cookie, 1);
    assert_eq!(status_and_body(&raw(addr, &typed).await).0, 401, "typed try {}", i + 1);
    assert_eq!(give(addr, Way::CookieOn("/signin.css"), OLD).await.0, 200, "the style after typed try {}", i + 1);
}

/// Task 0493 r1 f7, task 0494 (0493 r2 f3): an owner with an old cookie who types wrong tokens in
/// a browser: each typed try counts once. The old cookie does not count too, neither on
/// `POST /signin` nor on the `GET /signin.css` of each 401 page.
#[tokio::test]
async fn an_old_cookie_on_the_sign_in_form_does_not_count_twice() {
    let addr = start_tok().await;
    let half = WRONG_TOKEN_MAX as usize / 2;
    for i in 0..half {
        typed_in_browser(addr, i).await;
    }
    assert_eq!(give(addr, Way::Bearer, TOK).await.0, 200, "{half} typed tries counted as more");
    for i in half..2 * half {
        typed_in_browser(addr, i).await;
    }
    let (code, head, body) = give(addr, Way::Form, &guess(99)).await;
    assert_limited(code, &head, &body, "the typed tries still count");
}

/// The owner sees no change when no limit is hit: many right tokens, and an old cookie that goes
/// with each request of the UI, never give 429.
#[tokio::test]
async fn right_tokens_and_an_old_cookie_never_reach_the_limit() {
    let addr = start_tok().await;
    for _ in 0..3 * WRONG_TOKEN_MAX {
        let text = raw(addr, &format!("GET /api/status HTTP/1.1\r\nHost: {addr}\r\n{AUTH}\r\nConnection: close\r\n\r\n")).await;
        assert_eq!(status_and_body(&text).0, 200);
    }
    for _ in 0..3 * WRONG_TOKEN_MAX {
        let r = format!("GET / HTTP/1.1\r\nHost: {addr}\r\nCookie: linkwatch_token=an-old-token-0123456789\r\nConnection: close\r\n\r\n");
        let (code, body) = status_and_body(&raw(addr, &r).await);
        assert_eq!(code, 401, "{body}");
    }
    assert_eq!(give(addr, Way::Bearer, TOK).await.0, 200);
}

// ---------- a right credential during the wait (task 0596) ----------

const HOST_KEY: &str = "hostsecrethostsecrethost23";
const FULL_KEY: &str = "fullsecretfullsecretfull23";
const VIEW_KEY: &str = "viewsecretviewsecretview23";
/// A `full` key after its end date.
const ENDED_KEY: &str = "endedsecretendedsecreten23";

/// The state of a server with one key of each kind, and one that ended.
fn with_keys(dir: &std::path::Path) -> AppState {
    let keys = [("desk", KeyKind::Host, HOST_KEY), ("laptop", KeyKind::Full, FULL_KEY), ("tv", KeyKind::View, VIEW_KEY)];
    let mut keys: Vec<_> = keys.map(|(name, kind, secret)| key(name, kind, secret)).into();
    let (created, expires) = ("2026-01-01T00:00:00Z".into(), "2026-04-01T00:00:00Z".into());
    keys.push(GuestEntry { created, expires, ..key("old-phone", KeyKind::Full, ENDED_KEY) });
    write_list(dir, &list(keys));
    let live = Live::new();
    set_synced(&live, Some(true)); // An end date counts only with a synced clock.
    state_in(dir, live)
}

/// [`WRONG_TOKEN_MAX`] wrong Bearer tokens from `peer`.
async fn reach_the_limit(st: &AppState, peer: &str) {
    for i in 0..WRONG_TOKEN_MAX as usize {
        let got = ask(st, peer, ("GET", "/api/status"), &[&format!("Authorization: Bearer {}", guess(i))], "").await;
        assert_eq!(got.code, 401, "try {}", i + 1);
    }
}

/// The rule of the module doc of `token_guard`: what an address gets that waits, and a new address.
#[tokio::test]
async fn a_key_goes_on_in_the_wait_and_the_owner_token_does_not() {
    let status = ("GET", "/api/status");
    let (right, wrong) = (AUTH.to_string(), format!("Authorization: Bearer {}", guess(70)));
    let form = |v: &str| format!("token={v}&next=%2F");
    let (query, bad_query) = (format!("/api/status?token={TOK}"), format!("/api/status?token={}", guess(71)));
    // (what, request, headers, body, in the wait, from a new address)
    let rows = [
        ("a host key", status, vec![with(HOST_KEY)], String::new(), 200, 200),
        ("a full key", status, vec![with(FULL_KEY)], String::new(), 200, 200),
        ("a view key", status, vec![with(VIEW_KEY)], String::new(), 200, 200),
        ("a full key that changes something", ("POST", "/api/pair/match"), vec![with(FULL_KEY)], r#"{"code":"abcd"}"#.into(), 404, 404),
        ("an old cookie with the right token", status, vec![with(TOK)], String::new(), 429, 200),
        ("a wrong cookie", status, vec![with(&guess(72))], String::new(), 429, 401),
        ("the right Bearer", status, vec![right.clone()], String::new(), 429, 200),
        ("a wrong Bearer", status, vec![wrong.clone()], String::new(), 429, 401),
        ("the right ?token=", ("GET", query.as_str()), vec![], String::new(), 429, 200),
        ("a wrong ?token=", ("GET", bad_query.as_str()), vec![], String::new(), 429, 401),
        ("the right token in the form", ("POST", "/signin"), vec![], form(TOK), 429, 303),
        ("a wrong token in the form", ("POST", "/signin"), vec![], form(&guess(73)), 429, 401),
        ("a full key and the right Bearer", status, vec![with(FULL_KEY), right.clone()], String::new(), 200, 200),
        ("a full key and a wrong Bearer", status, vec![with(FULL_KEY), wrong.clone()], String::new(), 200, 200),
        ("a full key and the right ?token=", ("GET", query.as_str()), vec![with(FULL_KEY)], String::new(), 200, 200),
        ("a full key and a wrong ?token=", ("GET", bad_query.as_str()), vec![with(FULL_KEY)], String::new(), 200, 200),
        ("a full key and both", ("GET", bad_query.as_str()), vec![with(FULL_KEY), right.clone()], String::new(), 200, 200),
        ("a host key and the right Bearer", status, vec![with(HOST_KEY), right.clone()], String::new(), 200, 200),
        ("a host key and a wrong Bearer", status, vec![with(HOST_KEY), wrong.clone()], String::new(), 200, 200),
        ("a view key and the right Bearer", status, vec![with(VIEW_KEY), right.clone()], String::new(), 429, 200),
        ("a view key and a wrong Bearer", status, vec![with(VIEW_KEY), wrong.clone()], String::new(), 429, 200),
        ("an ended key", status, vec![with(ENDED_KEY)], String::new(), 429, 401),
        ("an ended key and the right Bearer", status, vec![with(ENDED_KEY), right], String::new(), 429, 200),
        ("an ended key and a wrong Bearer", status, vec![with(ENDED_KEY), wrong], String::new(), 429, 401),
        ("a full key and the right token in the form", ("POST", "/signin"), vec![with(FULL_KEY)], form(TOK), 429, 303),
        ("no credential", status, vec![], String::new(), 401, 401),
        ("no credential on the sign-in page", ("GET", "/signin"), vec![], String::new(), 200, 200),
    ];
    for (what, req, headers, body, waits, new) in rows {
        let dir = tempfile::tempdir().unwrap();
        let st = with_keys(dir.path());
        reach_the_limit(&st, AT_HOST).await;
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        // Loopback is another host peer, so a `host` key counts there too.
        for (peer, want) in [(AT_HOST, waits), ("127.0.0.1", new)] {
            let got = ask(&st, peer, req, &headers, &body).await;
            assert_eq!(got.code, want, "{what} from {peer}: {}", got.body);
        }
    }
}

/// The shape of a request with several owner tokens: its URL and its header lines.
type Shape = (&'static str, fn(&[&str]) -> (String, Vec<String>));

/// Every way to put many tokens in one request, over all the places together (review 0568 r1 S1).
const BATCHES: [Shape; 9] = [
    ("?token= again and again", |v| (format!("/api/status?{}", joined(v, "token=", "&")), vec![])),
    ("?token= again and again on a page", |v| (format!("/?{}", joined(v, "token=", "&")), vec![])),
    ("many cookies in one header", |v| (API.into(), vec![format!("Cookie: {}", joined(v, "linkwatch_token=", "; "))])),
    ("many cookie headers", |v| (API.into(), v.iter().map(|t| with(t)).collect())),
    ("many cookies on /pair", |v| ("/pair".into(), v.iter().map(|t| with(t)).collect())),
    ("many Authorization headers", |v| (API.into(), v.iter().map(|t| format!("Authorization: Bearer {t}")).collect())),
    ("?token= and Bearer", |v| (format!("{API}?token={}", v[0]), vec![format!("Authorization: Bearer {}", v[1])])),
    ("Bearer and a cookie", |v| (API.into(), vec![format!("Authorization: Bearer {}", v[0]), with(v[1])])),
    ("?token= and a cookie", |v| (format!("{API}?token={}", v[0]), vec![with(v[1])])),
];
const API: &str = "/api/status";

/// Each value after `before`, with `between` between them.
fn joined(values: &[&str], before: &str, between: &str) -> String {
    values.iter().map(|v| format!("{before}{v}")).collect::<Vec<_>>().join(between)
}

/// The page before its pairing code and QR, which are new for each browser.
fn before_code(got: &super::test_keys::Got) -> String {
    got.body.split(r#"<section id="pair""#).next().unwrap_or("").into()
}

/// Reject of task 0596: a client gets an answer to more than 10 owner tokens in one minute, or sees
/// which one is right. Also the holder of a `view` key, or of a key that ended. A `full` or a `host` key:
/// [`a_token_beside_an_own_key_tells_nothing`].
#[tokio::test]
async fn a_guess_loop_without_an_own_key_gets_ten_answers() {
    for secret in [None, Some(VIEW_KEY), Some(ENDED_KEY)] {
        for path in ["/api/status", "/signin"] {
            let dir = tempfile::tempdir().unwrap();
            let st = with_keys(dir.path());
            let cookie = secret.map_or("X-None: 1".into(), with);
            let mut answers = 0;
            for i in 0..3 * WRONG_TOKEN_MAX as usize {
                let bearer = format!("Authorization: Bearer {}", guess(i));
                let query = format!("{path}?token={}", guess(i));
                let (uri, headers) =
                    if i % 2 == 0 { (path, vec![cookie.as_str(), &bearer]) } else { (query.as_str(), vec![cookie.as_str()]) };
                answers += u32::from(ask(&st, FAR, ("GET", uri), &headers, "").await.code != 429);
            }
            assert_eq!(answers, WRONG_TOKEN_MAX, "{secret:?} {path}");
            let got = ask(&st, FAR, ("GET", path), &[&cookie, AUTH], "").await;
            assert_eq!(got.code, 429, "{secret:?} {path}: the right token shows");
        }
    }
    for (what, shape) in BATCHES {
        a_batch_counts_as_one_wrong_token(what, shape).await;
    }
}

/// A request with many tokens gets no more than one with one wrong token, and it counts. `Bearer and
/// a cookie`, `?token= and a cookie`: the first value is the one that is compared, so the right token
/// is at the second place there.
async fn a_batch_counts_as_one_wrong_token(what: &str, shape: fn(&[&str]) -> (String, Vec<String>)) {
    let dir = tempfile::tempdir().unwrap();
    let st = with_keys(dir.path());
    let batch = async |peer: &str, values: &[&str]| {
        let (uri, headers) = shape(values);
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        ask(&st, peer, ("GET", &uri), &headers, "").await
    };
    let mut answers = 0;
    for i in 0..3 * WRONG_TOKEN_MAX as usize {
        let got = batch(FAR, &[&guess(2 * i), TOK, &guess(2 * i + 1)]).await;
        assert_eq!(got.cookie, None, "{what}: the right token in the batch signs in");
        answers += u32::from(got.code != 429);
    }
    assert_eq!(answers, WRONG_TOKEN_MAX, "{what}");
    // The answer does not tell the batch with the right token from another one.
    let of = |got: super::test_keys::Got| (got.code, before_code(&got), got.location);
    let (hit, miss) =
        (batch("192.0.2.78", &[&guess(90), TOK, &guess(91)]).await, batch("192.0.2.79", &[&guess(90), &guess(92), &guess(91)]).await);
    assert_eq!(of(hit), of(miss), "{what}");
}

/// Reject of task 0603: a request with an own key learns if an owner token beside it is right. The answer
/// is the same for a right and a wrong one, with the rights of the key only, and a page never keeps
/// the token in its URL. Nothing is counted, so any number of requests goes on.
#[tokio::test]
async fn a_token_beside_an_own_key_tells_nothing() {
    let bearer = |v: &str| format!("Authorization: Bearer {v}");
    // (request with `{t}` in the place of the token, the token is a Bearer too, status, location)
    let rows = [
        (("GET", "/api/status"), true, 200, ""),
        (("GET", "/api/status?token={t}"), false, 200, ""),
        (("GET", "/api/status?token={t}&token={t}"), true, 200, ""),
        (("GET", "/?token={t}"), false, 303, "/"),
        (("GET", "/sessions?a=1&token={t}&b=2"), true, 303, "/sessions?a=1&b=2"),
        (("GET", "/signin?token={t}&next=%2Fsessions"), false, 303, "/sessions"),
        (("GET", "/pair?code=aBc&token={t}"), false, 303, "/pair?code=aBc"),
        (("POST", "/api/pair/match?token={t}"), true, 404, ""),
        // Only the commands may make a link, and they send no cookie.
        (("POST", "/api/host/link"), true, 403, ""),
    ];
    let dir = tempfile::tempdir().unwrap();
    let st = with_keys(dir.path());
    for ((method, uri), as_bearer, code, location) in rows {
        for (peer, secret) in [(FAR, FULL_KEY), (AT_HOST, FULL_KEY), (AT_HOST, HOST_KEY)] {
            let mut answers = Vec::new();
            for value in [TOK.to_string(), guess(0), guess(1)] {
                let mut headers = vec![with(secret)];
                headers.extend(as_bearer.then(|| bearer(&value)));
                let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
                let body = if method == "POST" { r#"{"code":"abcd"}"# } else { "" };
                let got = ask(&st, peer, (method, &uri.replace("{t}", &value)), &headers, body).await;
                assert_eq!((got.code, got.location.as_str()), (code, location), "{secret} at {peer}: {method} {uri}: {}", got.body);
                assert_eq!(got.cookie, None, "{secret} at {peer}: {method} {uri}: a new key");
                answers.push(if uri.starts_with("/api/status") { String::new() } else { got.body });
            }
            assert!(answers.iter().all(|a| *a == answers[0]), "{secret} at {peer}: {method} {uri}: {answers:?}");
        }
    }
    let host_right = ask(&st, AT_HOST, ("POST", "/api/host/link"), &[AUTH, NO_ORIGIN], "{}").await;
    assert_eq!(host_right.code, 200, "the Bearer of a command, after all these: {}", host_right.body);
}

/// Task 0603: a proxy adds its own Bearer to the requests of all its clients, so they have one address.
/// Its browsers go on, in turn: full keys, view keys, and a person who opens the sign-in page.
/// The guess loop of another client still ends after 10 tries.
#[tokio::test]
async fn a_proxy_with_its_own_bearer_locks_no_browser_out() {
    const PHONE_KEY: &str = "phonesecretphonesecretph23";
    const RADIO_KEY: &str = "radiosecretradiosecretra23";
    let dir = tempfile::tempdir().unwrap();
    let new = |name, kind, secret| key(name, kind, secret);
    write_list(
        dir.path(),
        &list(vec![
            new("laptop", KeyKind::Full, FULL_KEY),
            new("phone", KeyKind::Full, PHONE_KEY),
            new("tv", KeyKind::View, VIEW_KEY),
            new("radio", KeyKind::View, RADIO_KEY),
        ]),
    );
    let proxy = "Authorization: Bearer the-token-of-the-proxy";
    for browsers in [[FULL_KEY, PHONE_KEY], [VIEW_KEY, RADIO_KEY], [FULL_KEY, VIEW_KEY]] {
        let st = state_in(dir.path(), Live::new());
        for i in 0..2 * WRONG_TOKEN_MAX as usize {
            let got = ask(&st, FAR, ("GET", "/api/status"), &[&with(browsers[i % 2]), proxy], "").await;
            assert_eq!(got.code, 200, "{browsers:?}: request {}: {}", i + 1, got.body);
        }
        assert_eq!(ask(&st, FAR, ("GET", "/signin"), &[&with(OLD), proxy], "").await.code, 200, "{browsers:?}: the sign-in page");
        let form = ask(&st, FAR, ("POST", "/signin"), &[proxy], &format!("token={TOK}&next=%2F")).await;
        assert_eq!(form.code, 303, "{browsers:?}: a sign-in through the proxy: {}", form.body);
    }
    let st = state_in(dir.path(), Live::new());
    reach_the_limit(&st, FAR).await;
    let waits = async |secret: &str| ask(&st, FAR, ("GET", "/api/status"), &[&with(secret), proxy], "").await.code;
    assert_eq!((waits(FULL_KEY).await, waits(PHONE_KEY).await), (200, 200), "a full key in the wait of the proxy");
    assert_eq!(waits(VIEW_KEY).await, 429, "a view key with a Bearer in the wait");
    assert_eq!(ask(&st, FAR, ("GET", "/api/status"), &[proxy], "").await.code, 429, "no key");
}

/// Review 0568 r2 N7: the same value two times in one request is one value, right or wrong.
#[tokio::test]
async fn the_same_token_two_times_is_one_token() {
    let shapes: [Shape; 5] = [
        ("?token= two times", |v| (format!("{API}?token={0}&token={0}", v[0]), vec![])),
        ("two Authorization headers", |v| (API.into(), vec![format!("Authorization: Bearer {}", v[0]); 2])),
        ("?token= and Bearer", |v| (format!("{API}?token={}", v[0]), vec![format!("Authorization: Bearer {}", v[0])])),
        ("two cookies", |v| (API.into(), vec![format!("Cookie: linkwatch_token={0}; linkwatch_token={0}", v[0])])),
        ("a view key, ?token= and Bearer", |v| {
            (format!("{API}?token={}", v[0]), vec![with(VIEW_KEY), format!("Authorization: Bearer {}", v[0])])
        }),
    ];
    for (what, shape) in shapes {
        let dir = tempfile::tempdir().unwrap();
        let st = with_keys(dir.path());
        let send = async |value: &str| {
            let (uri, headers) = shape(&[value]);
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            ask(&st, FAR, ("GET", &uri), &headers, "").await.code
        };
        for i in 0..=WRONG_TOKEN_MAX {
            assert_eq!(send(TOK).await, 200, "{what}: the right token, request {i}");
        }
        let mut answers = 0;
        for i in 0..2 * WRONG_TOKEN_MAX as usize {
            answers += u32::from(send(&guess(i)).await != 429);
        }
        assert_eq!(answers, WRONG_TOKEN_MAX, "{what}: wrong tokens");
        assert_eq!(send(TOK).await, 429, "{what}: the right token in the wait");
    }
}

/// What a normal browser sends still works: one value of the owner token, also beside a stale cookie,
/// and a key beside any cookie.
#[tokio::test]
async fn one_right_token_and_a_key_work_beside_a_stale_cookie() {
    let query = format!("/api/status?token={TOK}");
    let rows = [
        ("an old cookie", API, vec![with(TOK)]),
        ("?token= and a stale cookie", query.as_str(), vec![with(OLD)]),
        ("Bearer and a stale cookie", API, vec![AUTH.into(), with(OLD)]),
        ("an old cookie, then a key", API, vec![format!("Cookie: linkwatch_token={TOK}; linkwatch_token={FULL_KEY}")]),
        ("a key, then an old cookie", API, vec![with(FULL_KEY), with(TOK)]),
        ("a stale cookie, then a key", API, vec![with(OLD), with(FULL_KEY)]),
    ];
    let dir = tempfile::tempdir().unwrap();
    let st = with_keys(dir.path());
    for (what, uri, headers) in rows {
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        for i in 0..=WRONG_TOKEN_MAX {
            assert_eq!(ask(&st, FAR, ("GET", uri), &headers, "").await.code, 200, "{what}, request {i}");
        }
    }
}

/// A cookie that does not count is not compared: the answer is the same for the right owner token. So
/// it tells nothing, also when the form is not complete and no try is counted.
#[tokio::test]
async fn a_cookie_that_does_not_count_tells_nothing() {
    let (same, wrong_form) = (format!("Origin: http://{}", super::test_keys::HOST), format!("token={}", guess(80)));
    let paths = ["/signin", "/signin.css", "/signin.js", "/signin/pair/status", "/signin/pair/done", "/open?code=x"];
    let gets = paths.map(|p| (("GET", p), same.as_str(), ""));
    let posts =
        [NO_ORIGIN, "Origin: http://evil.example", &same].map(|o| [(("POST", "/signin"), o, ""), (("POST", "/signin"), o, &wrong_form)]);
    for (req, origin, body) in gets.into_iter().chain(posts.into_iter().flatten()) {
        let mut answers = Vec::new();
        for value in [TOK, OLD] {
            let dir = tempfile::tempdir().unwrap();
            let got = ask(&with_keys(dir.path()), AT_HOST, req, &[&with(value), origin], body).await;
            answers.push((got.code, before_code(&got), got.location, got.cookie));
        }
        assert_eq!(answers[0], answers[1], "{req:?} {origin} {body}");
    }
}

/// Reject of review 0568 r1 S1, the form: requests that the guard let in before their bodies came give
/// no more tries. `100 Continue` comes when the handler asks for the body, so after the guard.
#[tokio::test]
async fn open_form_requests_bring_no_more_tries() {
    let addr = start_tok().await;
    let mut open = Vec::new();
    for i in 0..=WRONG_TOKEN_MAX as usize {
        let value = if i == WRONG_TOKEN_MAX as usize { TOK.into() } else { guess(i) };
        let text = request(addr, Way::Form, &value).replacen("Connection: close\r\n", "Connection: close\r\nExpect: 100-continue\r\n", 1);
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
        s.write_all(format!("{head}\r\n\r\n").as_bytes()).await.unwrap();
        let mut go = [0u8; 25];
        tokio::time::timeout(Duration::from_secs(5), s.read_exact(&mut go)).await.unwrap().unwrap();
        assert_eq!(&go, b"HTTP/1.1 100 Continue\r\n\r\n");
        open.push((s, body.to_string()));
    }
    let mut codes = Vec::new();
    for (mut s, body) in open {
        s.write_all(body.as_bytes()).await.unwrap();
        let mut buf = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut buf)).await.unwrap().unwrap();
        codes.push(status_and_body(&String::from_utf8_lossy(&buf)).0);
    }
    let right = codes.pop();
    assert_eq!((codes, right), (vec![401; WRONG_TOKEN_MAX as usize], Some(429)));
}
