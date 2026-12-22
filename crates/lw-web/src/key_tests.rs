//! Each browser has its own key (task 0566, docs/design/home-mode.md §3, §4). The state tables are
//! in `caller` and `guests`; each test here is one of them.

use super::pairing_route_tests::{new_code, pair, req};
use super::test_keys::*;
use super::test_util::{AUTH, JSON, TOK};
use super::*;
use crate::caller::Caller;
use crate::guests::{Clock, Guests, GuestsStore, Which, hash_hex};
use lw_config::guests;

const PAST: &str = "2020-01-01T00:00:00Z";
const FUTURE: &str = "2099-01-01T00:00:00Z";
const DESK: &str = "hostsecrethostsecrethost23";
const LAPTOP: &str = "fullsecretfullsecretfull23";
const OTHER: &str = "othersecretothersecretot23";
const VIEW: &str = "viewsecretviewsecretview23";

/// Every way to sign in gives a new `full` key with its own way in `made_by`, and no answer and no
/// file holds the owner token. The QR of `web token --qr` is the `/?token=` row.
#[tokio::test]
async fn every_sign_in_way_gives_a_new_full_key_and_never_the_owner_token() {
    let (form, open) = (format!("token={TOK}&next=%2Fsessions"), |path: &str| format!("{path}token={TOK}"));
    // (method, target, body, made_by)
    let rows = [
        ("POST", "/signin".to_string(), form, "token"),
        ("GET", open("/?"), String::new(), "token"),
        ("GET", open("/sessions?"), String::new(), "token"),
        ("GET", open("/signin?"), String::new(), "token"),
        ("GET", open("/pair?code=k7mq2xfp&"), String::new(), "token"),
        // The approvals on the host (task 0567): the claim of the waiting browser gives the key.
        ("POST", "/pair".into(), "code={code}&kind=full".into(), "scan"),
        ("POST", "/api/pair/approve".into(), r#"{"code":"{code}","kind":"full"}"#.into(), "access"),
        ("BEARER", "/api/pair/approve".into(), r#"{"code":"{code}","kind":"full"}"#.into(), "command"),
    ];
    for (method, target, body, made_by) in rows {
        let dir = tempfile::tempdir().unwrap();
        write_list(dir.path(), &list(vec![key("desk", KeyKind::Host, DESK)]));
        let st = state_in(dir.path(), Live::new());
        let case = format!("{method} {} ({made_by})", target.replace(TOK, "<token>"));
        let got = if made_by == "token" {
            ask(&st, FAR, (method, &target), &[PHONE], &body).await
        } else {
            let (code, wait) = waiting(&st).await;
            let (peer, who) = if method == "BEARER" { ("127.0.0.1", AUTH.to_string()) } else { (AT_HOST, with(DESK)) };
            let approved = ask(&st, peer, ("POST", &target), &[&who], &body.replace("{code}", &code)).await;
            assert_eq!(approved.code, 200, "{case}: {}", approved.body);
            ask(&st, FAR, ("GET", "/signin/pair/done"), &[PHONE, &wait], "").await
        };
        assert_eq!(got.code, 303, "{case}: {}", got.body);
        assert!(!got.location.contains(TOK), "{case}: the token stays in the URL");
        let secret = got.cookie.unwrap_or_else(|| panic!("{case}: no key"));
        assert_ne!(secret, TOK, "{case}");
        let keys = keys_in(dir.path()).entries;
        assert_eq!(keys.len(), 2, "{case}");
        let k = &keys[1];
        assert_eq!((k.kind, k.made_by.as_str(), k.label.as_deref()), (KeyKind::Full, made_by, Some("Chrome, Android")), "{case}");
        assert_eq!((k.secret_sha256.clone(), k.approved_by.as_ref()), (hash_hex(&secret), None), "{case}");
        assert!(k.name.starts_with("chrome-android-"), "{case}: {}", k.name);
        let text = std::fs::read_to_string(guests::path(dir.path())).unwrap();
        assert!(!text.contains(TOK) && !text.contains(&secret), "{case}: a secret is in the file");
        let control = ask(&st, FAR, ("GET", "/api/control"), &[&with(&secret)], "").await;
        assert!(control.code == 200 && control.body.contains(r#""access":"owner""#), "{case}: {}", control.body);
        // A bookmark with the token does not fill the list.
        let again = ask(&st, FAR, ("GET", &format!("/?token={TOK}")), &[&with(&secret)], "").await;
        assert_eq!((again.code, again.cookie, keys_in(dir.path()).entries.len()), (303, None, 2), "{case}: again");
    }
}

/// A right token that gives no key: the sign-in page says why and what to do, and the token leaves
/// the URL. The owner still gets in with the token itself.
#[tokio::test]
async fn a_sign_in_without_a_key_says_why() {
    let full = || (0..guests::MAX_OTHER_KEYS).map(|i| key(&format!("g{i}"), KeyKind::Full, &format!("s{i}"))).collect();
    // (case, what the file is, the command on the page)
    for (case, command) in [("full", "web revoke NAME"), ("bad", "web revoke --all"), ("not saved", "linkwatch check")] {
        let dir = tempfile::tempdir().unwrap();
        match case {
            "full" => write_list(dir.path(), &list(full())),
            "bad" => std::fs::write(guests::path(dir.path()), "version = 9\n").unwrap(),
            // A directory has the name of the temporary file.
            _ => std::fs::create_dir(dir.path().join(".web-guests.toml.new")).unwrap(),
        }
        let st = state_in(dir.path(), Live::new());
        for line in
            [("GET", format!("/sessions?token={TOK}"), String::new()), ("POST", "/signin".into(), format!("token={TOK}&next=%2Fsessions"))]
        {
            let got = ask(&st, FAR, (line.0, &line.1), &[], &line.2).await;
            assert_eq!((got.code, got.cookie), (303, None), "{case}, {}", line.0);
            assert!(!got.location.contains(TOK) && got.location.contains("next=%2Fsessions"), "{case}: {}", got.location);
            let page = ask(&st, FAR, ("GET", &got.location), &[], "").await;
            assert!(page.body.contains("This browser could not sign in") && page.body.contains(command), "{case}: {}", page.body);
        }
        assert_eq!(ask(&st, "127.0.0.1", ("GET", "/api/status"), &[AUTH], "").await.code, 200, "{case}: the owner is locked out");
        // A bad file could have said that the old cookies ended.
        let old = ask(&st, FAR, ("GET", "/api/status"), &[&with(TOK)], "").await.code;
        assert_eq!(old, if case == "bad" { 401 } else { 200 }, "{case}: an old cookie");
    }
}

/// The table of old cookies in `caller`: a page changes the cookie to a key while old cookies
/// count; another route works and gives no key; an approval never works with it.
#[tokio::test]
async fn an_old_cookie_becomes_a_key_until_its_end() {
    let until = |t: &str| GuestList { old_cookie_until: Some(t.into()), ..list(vec![]) };
    let ended = GuestList { old_cookies_ended: true, ..list(vec![]) };
    let full = list((0..guests::MAX_OTHER_KEYS).map(|i| key(&format!("g{i}"), KeyKind::View, &format!("s{i}"))).collect());
    // (case, file, clock synced, counts, gives a key)
    let rows = [
        ("no file", None, None, true, true),
        ("no date yet", Some(list(vec![])), Some(true), true, true),
        ("before the date", Some(until(FUTURE)), Some(true), true, true),
        ("after the date, clock not synced", Some(until(PAST)), Some(false), true, true),
        ("after the date, clock not known", Some(until(PAST)), None, true, true),
        ("after the date", Some(until(PAST)), Some(true), false, false),
        ("ended", Some(ended.clone()), Some(true), false, false),
        ("ended, clock not synced", Some(ended), Some(false), false, false),
        ("the list is full", Some(full), Some(true), true, false),
    ];
    for (case, file, synced, counts, gives) in rows {
        for page in ["/", "/index.html", "/pair?code=k7mq2xfp"] {
            let dir = tempfile::tempdir().unwrap();
            if let Some(f) = &file {
                write_list(dir.path(), f);
            }
            let live = Live::new();
            set_synced(&live, synced);
            let st = state_in(dir.path(), live);
            let old = with(TOK);
            let before = keys_in(dir.path()).entries.len();
            let api = ask(&st, FAR, ("GET", "/api/status"), &[&old], "").await;
            assert_eq!((api.code, api.cookie), (if counts { 200 } else { 401 }, None), "{case}: another route");
            let approve = ask(&st, FAR, ("POST", "/api/pair/approve"), &[&old], r#"{"code":"k7mq2xfp","kind":"view"}"#).await;
            assert_eq!(approve.code, if counts { 403 } else { 401 }, "{case}: {}", approve.body);
            let form = ask(&st, FAR, ("POST", "/pair"), &[&old], "code=k7mq2xfp&kind=view").await;
            assert!(matches!(form.code, 401 | 403), "{case}: {}", form.code);
            assert_eq!(form.body.contains("load the page again"), counts, "{case}: {}", form.body);
            assert_eq!(keys_in(dir.path()).entries.len(), before, "{case}: another route made a key");

            let got = ask(&st, FAR, ("GET", page), &[&old], "").await;
            // `/pair` is a public page: 404 for a code that nobody waits with.
            let want = match (page.starts_with("/pair"), counts) {
                (true, true) => 404,
                (true, false) => 200, // Only the command to run, for a person who is not signed in.
                (false, counts) => {
                    if counts {
                        200
                    } else {
                        401
                    }
                }
            };
            assert_eq!((got.code, got.cookie.is_some()), (want, gives), "{case}: {page}");
            assert_eq!(keys_in(dir.path()).entries.len(), before + usize::from(gives), "{case}: {page}");
            if let Some(secret) = got.cookie {
                assert_ne!(secret, TOK);
                assert_eq!(got.cache, "no-store", "{case}: {page}: a cache could keep the secret");
                assert_eq!(keys_in(dir.path()).entries[before].made_by, "old_cookie", "{case}");
                assert_eq!(ask(&st, FAR, ("GET", "/api/status"), &[&with(&secret)], "").await.code, 200, "{case}: the new key");
            } else if !counts && page == "/" {
                assert!(got.body.contains("no longer works"), "{case}: {}", got.body);
            }
        }
    }
}

/// Hard case: a phone with an old cookie opens `/pair` first. The view key that it approves names
/// the key of the phone, so the revoke of the phone ends both.
#[tokio::test]
async fn a_phone_with_an_old_cookie_that_opens_pair_first_owns_its_approval() {
    let dir = tempfile::tempdir().unwrap();
    let st = state_in(dir.path(), Live::new());
    let (code, wait) = waiting(&st).await;
    let phone = ask(&st, FAR, ("GET", &format!("/pair?code={code}")), &[PHONE, &with(TOK)], "").await.cookie.unwrap();
    let got = ask(&st, FAR, ("POST", "/pair"), &[&with(&phone)], &format!("code={code}&kind=view&name=tablet")).await;
    assert_eq!(got.code, 200, "{}", got.body);
    let tablet = ask(&st, FAR, ("GET", "/signin/pair/done"), &[&wait], "").await.cookie.unwrap();
    let name = keys_in(dir.path()).entries[0].name.clone();
    let got = ask(&st, AT_HOST, ("POST", "/api/credentials/revoke"), &[AUTH], &format!(r#"{{"name":"{name}"}}"#)).await;
    assert_eq!((got.code, got.body.as_str()), (200, r#"{"revoked":2,"everyone_stays":false}"#));
    for secret in [phone, tablet] {
        assert_eq!(ask(&st, FAR, ("GET", "/api/status"), &[&with(&secret)], "").await.code, 401);
    }
}

/// An approver that is no longer signed in at the claim gives nothing: a `host` key too, else a copy
/// of it could leave a new `full` key behind. Task 0568: a new sign-in link takes the place of a
/// `host` key in two ways, in its own browser and as the 5th one. Only a `full` key is named in the
/// view key that it approved.
#[tokio::test]
async fn an_approver_that_is_gone_takes_its_open_approval_with_it() {
    // (approver, its secret, its address, what it approves, the approver in the new key)
    let rows =
        [("laptop", LAPTOP, FAR, "view", Some("laptop")), ("desk", DESK, AT_HOST, "view", None), ("desk", DESK, AT_HOST, "full", None)];
    for (name, secret, peer, kind, approved_by) in rows {
        for ends in ["stays", "revoked", "replaced", "pushed out"] {
            let by_link = matches!(ends, "replaced" | "pushed out");
            if by_link && name != "desk" {
                continue; // A link gives a `host` key and touches no other kind.
            }
            let case = format!("{name} approves {kind}, then: {ends}");
            let dir = tempfile::tempdir().unwrap();
            let mut keys = vec![key("laptop", KeyKind::Full, LAPTOP), key("desk", KeyKind::Host, DESK)];
            if ends == "pushed out" {
                keys[1].created = "2026-12-01T10:00:00Z".into(); // The oldest use of the 4.
                keys.extend(["b", "c", "d"].map(|n| key(n, KeyKind::Host, n)));
            }
            let before = keys.len();
            write_list(dir.path(), &list(keys));
            let st = state_in(dir.path(), Live::new());
            let (code, wait) = waiting(&st).await;
            let got = ask(&st, peer, ("POST", "/pair"), &[&with(secret)], &format!("code={code}&kind={kind}")).await;
            assert_eq!(got.code, 200, "{case}: {}", got.body);
            if ends == "revoked" {
                let body = format!(r#"{{"name":"{name}"}}"#);
                assert_eq!(ask(&st, AT_HOST, ("POST", "/api/credentials/revoke"), &[AUTH], &body).await.code, 200);
            }
            if by_link {
                let link = ask(&st, AT_HOST, ("POST", "/api/host/link"), &[AUTH], "{}").await;
                let path = format!("/open?code={}", super::test_util::json(&link.body)["code"].as_str().unwrap());
                let cookie = if ends == "replaced" { with(DESK) } else { "X-None: 1".into() };
                assert_eq!(ask(&st, AT_HOST, ("GET", &path), &[&cookie], "").await.code, 303, "{case}");
            }
            let (lines, _g) = super::pairing_routes::log_tests::capture();
            let got = ask(&st, FAR, ("GET", "/signin/pair/done"), &[&wait], "").await;
            let keys = keys_in(dir.path()).entries;
            let stays = ends == "stays";
            assert_eq!((got.code, got.cookie.is_some()), if stays { (303, true) } else { (200, false) }, "{case}");
            assert_eq!(keys.len(), before + usize::from(stays) - usize::from(ends == "revoked"), "{case}");
            if stays {
                assert_eq!(keys[2].approved_by.as_deref(), approved_by, "{case}");
            }
            let why = lines.visible().iter().any(|t| t.contains("the device that approved this browser is no longer signed in"));
            assert_eq!(why, !stays, "{case}: {:?}", lines.visible());
        }
    }
}

/// The revoke table of `caller`: who may end what. A refused request changes nothing.
#[tokio::test]
async fn a_revoke_ends_only_what_the_caller_may_end() {
    let keys = {
        let by_laptop = GuestEntry { approved_by: Some("laptop".into()), ..key("by-laptop", KeyKind::View, "a") };
        list(vec![
            key("desk", KeyKind::Host, DESK),
            key("desk-2", KeyKind::Host, "b"),
            key("laptop", KeyKind::Full, LAPTOP),
            key("phone", KeyKind::Full, OTHER),
            by_laptop,
            key("by-host", KeyKind::View, VIEW),
        ])
    };
    let targets = [
        (r#"{"name":"by-host"}"#, vec!["desk", "desk-2", "laptop", "phone", "by-laptop"], false),
        (r#"{"name":"laptop"}"#, vec!["desk", "desk-2", "phone", "by-host"], false),
        (r#"{"name":"phone"}"#, vec!["desk", "desk-2", "laptop", "by-laptop", "by-host"], false),
        (r#"{"name":"desk-2"}"#, vec!["desk", "laptop", "phone", "by-laptop", "by-host"], false),
        (r#"{"all":true}"#, vec!["desk", "desk-2"], true),
        (r#"{"old_sign_ins":true}"#, vec!["desk", "desk-2", "laptop", "phone", "by-laptop", "by-host"], true),
    ];
    let bearer = AUTH.to_string();
    // (caller, address, credential, one status for each target)
    let rows = [
        ("Bearer on the host", "127.0.0.1", bearer.clone(), [200; 6]),
        ("Bearer from the own address of the host", AT_HOST, bearer.clone(), [200; 6]),
        ("a host key on the host", AT_HOST, with(DESK), [200; 6]),
        ("Bearer from another address", FAR, bearer, [200, 403, 403, 403, 403, 403]),
        ("a full key", FAR, with(LAPTOP), [200, 200, 403, 403, 403, 403]),
        ("a full key on the host", AT_HOST, with(LAPTOP), [200, 200, 403, 403, 403, 403]),
        ("an old cookie", FAR, with(TOK), [200, 403, 403, 403, 403, 403]),
        ("an old cookie on the host", AT_HOST, with(TOK), [200, 403, 403, 403, 403, 403]),
        ("a view key", FAR, with(VIEW), [403; 6]),
        ("a host key from another address", FAR, with(DESK), [401; 6]),
        ("nobody", AT_HOST, "X-None: 1".into(), [401; 6]),
    ];
    for (who, peer, credential, codes) in rows {
        for ((body, left, old_ended), want) in targets.iter().zip(codes) {
            let dir = tempfile::tempdir().unwrap();
            write_list(dir.path(), &keys);
            let live = Live::new();
            set_synced(&live, Some(false));
            let st = state_in(dir.path(), live);
            let got = ask(&st, peer, ("POST", "/api/credentials/revoke"), &[&credential], body).await;
            assert_eq!(got.code, want, "{who}: {body}: {}", got.body);
            let after = keys_in(dir.path());
            if want == 200 {
                assert_eq!(after.entries.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), *left, "{who}: {body}");
                assert_eq!(after.old_cookies_ended, *old_ended, "{who}: {body}");
                // Also with an unsynced clock, at once.
                let old = ask(&st, FAR, ("GET", "/api/status"), &[&with(TOK)], "").await.code;
                assert_eq!(old, if *old_ended { 401 } else { 200 }, "{who}: {body}: an old cookie");
            } else {
                assert_eq!(after, keys, "{who}: {body}: a refused revoke changed the file");
            }
        }
    }
}

/// A POST with a cookie and without `Origin` changes no key and approves nothing.
#[tokio::test]
async fn a_key_request_with_a_cookie_needs_an_origin() {
    let addr = serve_keys(Live::new(), Some(TOK), WebRouterOpts::default()).await;
    let laptop = signed_in(addr).await;
    let (code, _) = new_code(addr, "/signin", &[]).await;
    let origin = format!("Origin: http://{addr}");
    for (target, body) in [
        ("/api/pair/approve", format!(r#"{{"code":"{code}","kind":"view","name":"tablet"}}"#)),
        ("/api/credentials/revoke", r#"{"name":"tablet"}"#.to_string()),
    ] {
        let (c, _, b) = req(addr, "POST", target, &[&laptop, JSON], &body).await;
        assert!(c == 403 && b.contains("Origin"), "{target}: {c} {b}");
        let (c, _, b) = req(addr, "POST", target, &[&laptop, JSON, &origin], &body).await;
        assert!(c == 200 || (c == 404 && target.ends_with("revoke")), "{target}: {c} {b}");
    }
}

/// Done when 3: the revoke of a `full` key ends its open live stream and the one of a view key that
/// it approved. An old cookie that became a key loses its open stream too: a later revoke of the key
/// could not reach it.
#[tokio::test]
async fn open_live_streams_end_with_their_key() {
    let addr = serve_keys(Live::new(), Some(TOK), WebRouterOpts::default()).await;
    let laptop = signed_in(addr).await;
    let stays = signed_in(addr).await;
    let (code, wait) = new_code(addr, "/signin", &[]).await;
    let body = format!(r#"{{"code":"{code}","kind":"view","name":"tablet"}}"#);
    let (c, _, b) = req(addr, "POST", "/api/pair/approve", &[&laptop, JSON, &format!("Origin: http://{addr}")], &body).await;
    assert_eq!(c, 200, "{b}");
    let (_, head, _) = req(addr, "GET", "/signin/pair/done", &[&pair(&wait)], "").await;
    let tablet = with(super::pairing_route_tests::cookie_value(&head, "linkwatch_token").unwrap());
    let mut streams = [open_live(addr, &laptop).await, open_live(addr, &tablet).await];
    let mut other = open_live(addr, &stays).await;
    let (_, _, keys) = req(addr, "GET", "/api/credentials", &[AUTH], "").await;
    let name = test_util::json(&keys)[0]["name"].as_str().unwrap().to_string();
    let (c, _, b) = req(addr, "POST", "/api/credentials/revoke", &[AUTH, JSON], &format!(r#"{{"name":"{name}"}}"#)).await;
    assert_eq!((c, b.as_str()), (200, r#"{"revoked":2,"everyone_stays":false}"#));
    for s in &mut streams {
        assert!(ends(s).await, "the stream of a revoked key is open");
    }
    assert!(tokio::time::timeout(Duration::from_millis(1500), ends(&mut other)).await.is_err(), "the stream of another key ended");

    let mut old = open_live(addr, &with(TOK)).await;
    assert_eq!(req(addr, "GET", "/", &[&with(TOK)], "").await.0, 200);
    assert!(ends(&mut old).await, "the stream of an old cookie is open after the change to a key");
}

/// Done when 6: an ended key gets the sign-in page; without a synced clock no key ends.
#[tokio::test]
async fn a_key_ends_only_with_a_synced_clock() {
    // (expires, synced, status of the API)
    for (expires, synced, want) in
        [(PAST, Some(true), 401), (PAST, Some(false), 200), (PAST, None, 200), (FUTURE, Some(true), 200), (FUTURE, Some(false), 200)]
    {
        for (kind, secret, peer) in [(KeyKind::Host, DESK, AT_HOST), (KeyKind::Full, LAPTOP, FAR), (KeyKind::View, VIEW, FAR)] {
            let dir = tempfile::tempdir().unwrap();
            write_list(dir.path(), &list(vec![GuestEntry { expires: expires.into(), ..key("k", kind, secret) }]));
            let live = Live::new();
            set_synced(&live, synced);
            let st = state_in(dir.path(), live);
            let case = format!("{kind:?}, ends {expires}, synced {synced:?}");
            assert_eq!(ask(&st, peer, ("GET", "/api/status"), &[&with(secret)], "").await.code, want, "{case}");
            let page = ask(&st, peer, ("GET", "/"), &[&with(secret)], "").await;
            assert_eq!((page.code, page.body.contains("no longer works")), (want, want == 401), "{case}");
        }
    }
}

/// Hard case: the clock starts in a wrong year. No date is written and no key ends until it is
/// synced; then each life starts, once.
#[test]
fn a_life_starts_at_the_first_synced_clock() {
    for wrong in ["1970-01-01T00:00:09Z", "2106-02-07T06:28:15Z"] {
        let dir = tempfile::tempdir().unwrap();
        let keys = Guests::new(Some(store(dir.path())));
        let start = clock_at(wrong, false);
        keys.add(TOK, GuestEntry::new("phone", KeyKind::Full, hash_hex(LAPTOP), &start, "token"), None, &start).unwrap();
        keys.date(TOK, &start).unwrap();
        let f = keys_in(dir.path());
        assert_eq!((f.old_cookie_until, f.entries[0].undated()), (None, true), "{wrong}: a date from a wrong clock");

        let right = clock_at("2026-12-21T10:00:00Z", true);
        let lets_in = |c: &Clock| keys.find(TOK, [LAPTOP].into_iter(), c).is_some();
        assert!(lets_in(&right), "{wrong}: before the date is written");
        keys.date(TOK, &right).unwrap();
        keys.date(TOK, &clock_at("2027-01-21T10:00:00Z", true)).unwrap();
        let f = keys_in(dir.path());
        let day_90 = "2027-03-21T10:00:00Z";
        assert_eq!((f.old_cookie_until.as_deref(), f.entries[0].expires.as_str()), (Some(day_90), day_90), "{wrong}");
        for (now, synced, want) in [("2027-03-21T09:59:59Z", true, true), (day_90, true, false), (day_90, false, true)] {
            let c = clock_at(now, synced);
            assert_eq!((lets_in(&c), keys.old_cookie_counts(&c)), (want, want), "{wrong}: {now}, synced {synced}");
        }
    }
}

/// A version 1 file stays as it is until the first write; the first synced clock writes version 2
/// with an end date for each guest.
#[test]
fn a_version_1_file_is_not_rewritten_before_the_clock_is_synced() {
    let dir = tempfile::tempdir().unwrap();
    let path = guests::path(dir.path());
    let v1 = include_str!("../../../testdata/compat/web-guests-v1.toml");
    std::fs::write(&path, v1).unwrap();
    let owner = "the file names another owner token";
    let keys = Guests::new(Some(store(dir.path())));
    let now = clock_at("2026-12-21T10:00:00Z", false);
    keys.date(owner, &now).unwrap();
    assert!(keys.find(owner, [VIEW].into_iter(), &now).is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), v1);

    let text = v1.replace("0123456789abcdef", &crate::guests::owner_fingerprint(TOK));
    assert_ne!(text, v1);
    std::fs::write(&path, text).unwrap();
    keys.date(TOK, &Clock { synced: true, ..now }).unwrap();
    let f = keys_in(dir.path());
    assert_eq!(f.entries.iter().map(|e| (e.kind, e.expires.as_str())).collect::<Vec<_>>(), [(KeyKind::View, "2027-03-21T10:00:00Z"); 2]);
    assert!(std::fs::read_to_string(&path).unwrap().contains("\nversion = 2\n"));
}

/// Which file is at `path`: an atomic write puts another one there.
#[cfg(unix)]
fn file_id(path: &std::path::Path) -> u64 {
    std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(path).unwrap())
}

/// Another system: no inode; the change time shows the write.
#[cfg(not(unix))]
fn file_id(path: &std::path::Path) -> std::time::SystemTime {
    std::fs::metadata(path).unwrap().modified().unwrap()
}

/// The day of the last use and the new end date at home: one write per day, and never from an unsynced
/// clock. The rows are the life of one key, made on 2026-12-21.
#[test]
fn the_day_of_the_last_use_and_the_end_date_are_written_once() {
    let dir = tempfile::tempdir().unwrap();
    let made = "2027-03-21T10:00:00Z".to_string();
    write_list(dir.path(), &list(vec![GuestEntry { expires: made.clone(), ..key("phone", KeyKind::Full, LAPTOP) }]));
    let keys = Guests::new(Some(store(dir.path())));
    let hash = hash_hex(LAPTOP);
    let path = guests::path(dir.path());
    // (case, now, synced, at home, writes, renewed, the last day, the end date)
    let rows = [
        ("not synced", "2026-12-23T10:00:00Z", false, true, false, false, None, made.as_str()),
        ("away", "2026-12-23T10:00:00Z", true, false, true, false, Some("2026-12-23"), &made),
        ("away again", "2026-12-23T11:00:00Z", true, false, false, false, Some("2026-12-23"), &made),
        ("home on the same day", "2026-12-23T12:00:00Z", true, true, true, true, Some("2026-12-23"), "2027-03-23T12:00:00Z"),
        ("home again", "2026-12-23T23:59:59Z", true, true, false, false, Some("2026-12-23"), "2027-03-23T12:00:00Z"),
        ("home on the next day", "2026-12-24T00:00:01Z", true, true, true, true, Some("2026-12-24"), "2027-03-24T00:00:01Z"),
        ("the clock went back", "2026-12-20T10:00:00Z", true, true, true, false, Some("2026-12-20"), "2027-03-24T00:00:01Z"),
        ("after the end", "2027-03-24T00:00:02Z", true, true, false, false, Some("2026-12-20"), "2027-03-24T00:00:01Z"),
    ];
    for (case, now, synced, home, writes, renewed, day, end) in rows {
        let before = file_id(&path);
        assert_eq!(keys.used(TOK, &hash, &clock_at(now, synced), || home), renewed, "{case}: the cookie");
        assert_eq!(file_id(&path) != before, writes, "{case}: a write");
        let e = &keys_in(dir.path()).entries[0];
        assert_eq!((e.last_used.as_deref(), e.expires.as_str()), (day, end), "{case}");
    }
}

/// Many first requests at once: one of them renews. A key that is revoked while a request looks at the
/// network stays revoked.
#[test]
fn one_of_many_first_requests_renews_and_a_revoke_stays() {
    let dir = tempfile::tempdir().unwrap();
    let soon = |name, kind, secret| GuestEntry { expires: "2027-01-01T00:00:00Z".into(), ..key(name, kind, secret) };
    write_list(dir.path(), &list(vec![soon("phone", KeyKind::Full, LAPTOP), soon("tv", KeyKind::View, VIEW)]));
    let keys = Guests::new(Some(store(dir.path())));
    let (hash, now) = (hash_hex(LAPTOP), clock_at("2026-12-24T10:00:00Z", true));
    let barrier = std::sync::Barrier::new(8);
    let renewed = std::thread::scope(|s| {
        let one = || {
            keys.used(TOK, &hash, &now, || {
                barrier.wait();
                true
            })
        };
        let all: Vec<_> = (0..8).map(|_| s.spawn(one)).collect();
        all.into_iter().map(|t| t.join().unwrap()).filter(|r| *r).count()
    });
    assert_eq!(renewed, 1);

    let root = Caller { host: true, ..Caller::default() };
    let revoke = || keys.revoke(TOK, &Which::Name("tv"), &root, &now).unwrap();
    assert!(!keys.used(TOK, &hash_hex(VIEW), &now, || revoke() == 1), "the revoked key got a new cookie");
    let left = keys_in(dir.path()).entries;
    assert_eq!(left.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["phone"]);
    assert_eq!(left[0].expires, "2027-03-24T10:00:00Z");
}

/// A failed write gives no cookie, keeps the file, and is not tried again on that day.
#[test]
fn a_renewal_that_is_not_saved_gives_no_cookie() {
    let dir = tempfile::tempdir().unwrap();
    let entry = GuestEntry { expires: "2027-01-01T00:00:00Z".into(), ..key("phone", KeyKind::Full, LAPTOP) };
    write_list(dir.path(), &list(vec![entry]));
    let before = std::fs::read_to_string(guests::path(dir.path())).unwrap();
    static WRITES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    fn fails(_: &std::path::Path, _: &GuestList) -> Result<(), String> {
        WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Err("no space left".into())
    }
    let keys = Guests::new(Some(GuestsStore { write: fails, ..store(dir.path()) }));
    for _ in 0..2 {
        assert!(!keys.used(TOK, &hash_hex(LAPTOP), &clock_at("2026-12-24T10:00:00Z", true), || true));
    }
    assert_eq!(WRITES.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!(std::fs::read_to_string(guests::path(dir.path())).unwrap(), before);
}

/// `GET /api/credentials` lists every kind, without a secret or a hash; a key without an end date
/// has no `expires`.
#[tokio::test]
async fn the_list_shows_every_kind_and_no_hash() {
    let dir = tempfile::tempdir().unwrap();
    let start = clock_at("1970-01-01T00:00:09Z", false);
    let undated = GuestEntry::new("tv", KeyKind::View, hash_hex(VIEW), &start, "scan");
    let mut laptop = key("laptop", KeyKind::Full, LAPTOP);
    (laptop.label, laptop.last_used) = (Some("Firefox, Linux".into()), Some("2026-12-21".into()));
    let tablet = GuestEntry { approved_by: Some("laptop".into()), ..key("tablet", KeyKind::View, "a") };
    write_list(dir.path(), &list(vec![key("desk", KeyKind::Host, DESK), laptop, tablet, undated]));
    let st = state_in(dir.path(), Live::new());
    let got = ask(&st, FAR, ("GET", "/api/credentials"), &[&with(LAPTOP)], "").await;
    let v = test_util::json(&got.body);
    let row = |i: usize, k: &str| v[i][k].as_str().map(str::to_string);
    let kinds: Vec<_> = (0..4).map(|i| (row(i, "name").unwrap(), row(i, "kind").unwrap(), v[i].get("expires").is_some())).collect();
    let want = [("desk", "host", true), ("laptop", "full", true), ("tablet", "view", true), ("tv", "view", false)];
    assert_eq!(kinds, want.map(|(n, k, e)| (n.to_string(), k.to_string(), e)));
    assert_eq!((row(1, "label"), row(1, "last_used")), (Some("Firefox, Linux".into()), Some("2026-12-21".into())));
    assert_eq!(row(2, "approved_by").as_deref(), Some("laptop"));
    let of = |body: &str| -> Vec<bool> { test_util::json(body).as_array().unwrap().iter().map(|e| e["own"].as_bool().unwrap()).collect() };
    // `own` marks the key of the caller only. (who, address, header, the own row)
    let rows = [
        ("a full key", FAR, with(LAPTOP), Some(1)),
        ("a host key", AT_HOST, with(DESK), Some(0)),
        ("an old cookie", FAR, with(TOK), None),
        ("the command", AT_HOST, AUTH.to_string(), None),
    ];
    for (who, peer, header, own) in rows {
        let got = ask(&st, peer, ("GET", "/api/credentials"), &[&header], "").await;
        assert_eq!(of(&got.body), (0..4).map(|i| Some(i) == own).collect::<Vec<_>>(), "{who}: {}", got.body);
    }
    for secret in [DESK, LAPTOP, VIEW] {
        assert!(!got.body.contains(secret) && !got.body.contains(&hash_hex(secret)), "{}", got.body);
    }
}

/// A host peer: loopback or the own address of the connection, also as an IPv4-mapped address.
#[test]
fn a_host_peer_is_loopback_or_the_own_address() {
    let rows = [
        ("127.0.0.1", None, true),
        ("::1", Some("::1"), true),
        ("::ffff:127.0.0.1", Some("::ffff:127.0.0.1"), true),
        ("192.0.2.10", Some("192.0.2.10"), true),
        ("::ffff:192.0.2.10", Some("192.0.2.10"), true),
        ("192.0.2.77", Some("192.0.2.10"), false),
        ("::ffff:192.0.2.77", Some("::ffff:192.0.2.10"), false),
        ("192.0.2.10", None, false),
        ("0.0.0.0", Some("0.0.0.0"), false),
    ];
    for (peer, local, want) in rows {
        let local = local.map(|l| l.parse().unwrap());
        assert_eq!(crate::caller::host_peer(peer.parse().unwrap(), local), want, "{peer} at {local:?}");
    }
}

/// The label has fixed words only: no part of a user agent reaches the file or the list.
#[test]
fn a_label_never_holds_a_part_of_the_user_agent() {
    let rows = [
        (PHONE, Some("Chrome, Android"), "chrome-android-k7mq"),
        ("Mozilla/5.0 (Windows NT 10.0) Chrome/140 Safari/537.36 Edg/140", Some("Edge, Windows"), "edge-windows-k7mq"),
        ("Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) Version/19.0 Safari/604.1", Some("Safari, iPhone"), "safari-iphone-k7mq"),
        (
            "Mozilla/5.0 (Linux; Android 15) SamsungBrowser/29 Chrome/140",
            Some("Samsung Internet, Android"),
            "samsung-internet-android-k7mq",
        ),
        ("Firefox", Some("Firefox"), "firefox-k7mq"),
        ("<script>x</script>", None, "browser-k7mq"),
        ("", None, "browser-k7mq"),
    ];
    for (ua, label, name) in rows {
        assert_eq!(crate::keys::label(ua).as_deref(), label, "{ua}");
        assert_eq!(crate::keys::name(label, "k7mq"), name, "{ua}");
        assert!(guests::name_ok(name), "{name}");
    }
}
