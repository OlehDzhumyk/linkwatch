//! The pairing table and the code format (task 0443 step 2, docs/design/web-pairing.md §12 rows
//! 1-4, 8-11, 14; state table: ADR 0016). Fake clock and fixed random bytes: no sleep.

use crate::guests::KeyKind;
use crate::keys::NewKey;
use crate::pairing::{Approve, Code, NewError, Pairing, RANDOM_LEN, Status};
use crate::pairing_pages::qr_target;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

const NEXT: &str = "/sessions";

fn ip(last: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(192, 0, 2, last))
}

/// Random bytes that give another code for each `seed` below 32.
fn rnd(seed: u8) -> [u8; RANDOM_LEN] {
    let mut r = [0u8; RANDOM_LEN];
    for (i, b) in r.iter_mut().enumerate() {
        *b = seed.wrapping_mul(31).wrapping_add(u8::try_from(i).unwrap().wrapping_mul(7));
    }
    r
}

/// The bytes of the code `k7mq2xfp` (indices in the Crockford alphabet).
fn rnd_k7mq() -> [u8; RANDOM_LEN] {
    let mut r = rnd(1);
    r[..8].copy_from_slice(&[19, 7, 20, 23, 2, 29, 15, 22]);
    r
}

fn s(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// What an approval gives in these tests.
fn full() -> NewKey {
    NewKey { kind: KeyKind::Full, name: "phone".into(), made_by: "scan", label: None, approver: None }
}

/// A new entry: its code and its wait secret.
fn make(p: &mut Pairing, now: Duration, from: IpAddr, seed: u8) -> (Code, String) {
    let e = p.new_entry(now, from, "Firefox", NEXT, &rnd(seed)).unwrap();
    (e.code.clone(), e.wait().to_string())
}

#[test]
fn the_code_has_8_crockford_characters_and_is_shown_with_a_hyphen() {
    let mut p = Pairing::default();
    let e = p.new_entry(Duration::ZERO, ip(30), "Firefox", NEXT, &rnd_k7mq()).unwrap();
    assert_eq!(e.code.as_str(), "k7mq2xfp");
    assert_eq!(e.code.shown(), "k7mq-2xfp");
    assert_eq!(e.wait().len(), 26);
    assert!(e.wait().bytes().all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b)), "{}", e.wait());
}

/// Row 1: the entry is removed on the claim, so the same pair cookie claims only once.
#[test]
fn a_claim_works_once() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (code, wait) = make(&mut p, t0, ip(30), 1);
    assert_eq!(p.approve(t0 + s(5), &code, 7, full()), Approve::Done);
    assert_eq!(p.claim(t0 + s(6), &wait, 7), Ok((NEXT.to_string(), full())));
    assert_eq!(p.claim(t0 + s(7), &wait, 7), Err(Status::Gone));
    assert_eq!(p.status(t0 + s(7), &wait, 7), Status::Gone);
}

/// Row 2: the code lives 5 minutes.
#[test]
fn an_approval_after_the_code_life_finds_nothing() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (code, wait) = make(&mut p, t0, ip(30), 1);
    assert_eq!(p.status(t0 + s(60), &wait, 7), Status::Waiting { left_s: 240 });
    assert_eq!(p.approve(t0 + s(301), &code, 7, full()), Approve::NotFound);
    assert_eq!(p.status(t0 + s(301), &wait, 7), Status::Expired);
    assert_ne!(p.claim(t0 + s(302), &wait, 7).ok(), Some((NEXT.to_string(), full())));
}

/// Row 3: an approval waits at most 60 s for its claim.
#[test]
fn a_claim_after_the_window_is_expired() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (code, wait) = make(&mut p, t0, ip(30), 1);
    assert_eq!(p.approve(t0 + s(10), &code, 7, full()), Approve::Done);
    assert_eq!(p.status(t0 + s(69), &wait, 7), Status::Approved);
    assert_eq!(p.claim(t0 + s(71), &wait, 7), Err(Status::Expired));
    // After the code life plus 60 s the entry is gone.
    let (code2, wait2) = make(&mut p, t0, ip(31), 2);
    assert_eq!(p.approve(t0 + s(299), &code2, 7, full()), Approve::Done);
    assert_eq!(p.claim(t0 + s(361), &wait2, 7), Err(Status::Gone));
}

/// Row 4: the claim needs the wait secret of the browser that made the code, never the code.
#[test]
fn a_claim_with_another_wait_secret_gets_nothing() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (code, wait) = make(&mut p, t0, ip(30), 1);
    let (_, other) = make(&mut p, t0, ip(31), 2);
    assert_eq!(p.approve(t0 + s(5), &code, 7, full()), Approve::Done);
    assert_eq!(p.claim(t0 + s(6), &other, 7), Err(Status::Waiting { left_s: 294 }));
    assert_eq!(p.claim(t0 + s(6), code.as_str(), 7), Err(Status::Gone));
    assert_eq!(p.claim(t0 + s(6), "", 7), Err(Status::Gone));
    assert_eq!(p.claim(t0 + s(6), &wait, 7), Ok((NEXT.to_string(), full())));
}

/// A new code of the same address never drops an approval that waits for its claim.
#[test]
fn a_new_code_keeps_the_approval_of_the_same_address() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (code, wait) = make(&mut p, t0, ip(30), 1);
    let (_, other) = make(&mut p, t0, ip(30), 2);
    assert_eq!(p.approve(t0 + s(1), &code, 7, full()), Approve::Done);
    make(&mut p, t0 + s(2), ip(30), 3);
    assert_eq!(p.status(t0 + s(2), &other, 7), Status::Gone);
    assert_eq!(p.claim(t0 + s(3), &wait, 7), Ok((NEXT.to_string(), full())));
}

/// Review f2: with 2 approvals of one address that wait for their claim, a 3rd entry of that
/// address is refused (at most 2 live entries per IP); another address still gets a code.
#[test]
fn two_approvals_of_one_address_refuse_a_third_code() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (a, wait_a) = make(&mut p, t0, ip(30), 1);
    let (b, wait_b) = make(&mut p, t0, ip(30), 2);
    assert_eq!(p.approve(t0 + s(1), &a, 7, full()), Approve::Done);
    assert_eq!(p.approve(t0 + s(1), &b, 7, full()), Approve::Done);
    let third = p.new_entry(t0 + s(2), ip(30), "Firefox", NEXT, &rnd(3));
    assert!(matches!(third, Err(NewError::Full)), "{:?}", third.map(|e| e.code.shown()));
    assert_eq!(p.status(t0 + s(2), &wait_a, 7), Status::Approved);
    assert_eq!(p.status(t0 + s(2), &wait_b, 7), Status::Approved);
    assert!(p.new_entry(t0 + s(2), ip(31), "Firefox", NEXT, &rnd(4)).is_ok());
}

#[test]
fn a_second_approval_is_refused() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (code, _) = make(&mut p, t0, ip(30), 1);
    assert_eq!(p.approve(t0 + s(5), &code, 7, full()), Approve::Done);
    assert_eq!(p.approve(t0 + s(6), &code, 7, full()), Approve::Already);
}

/// Row 8: one device cannot fill the table; a reload keeps the code.
#[test]
fn the_table_has_limits_per_ip_and_in_total() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (_, first) = make(&mut p, t0, ip(30), 1);
    let (_, second) = make(&mut p, t0 + s(1), ip(30), 2);
    let (_, third) = make(&mut p, t0 + s(2), ip(30), 3);
    assert_eq!(p.status(t0 + s(3), &first, 7), Status::Gone, "the oldest entry of that IP is dropped");
    assert!(matches!(p.status(t0 + s(3), &second, 7), Status::Waiting { .. }));
    assert!(matches!(p.status(t0 + s(3), &third, 7), Status::Waiting { .. }));
    for i in 0..6 {
        make(&mut p, t0 + s(3), ip(40 + i), 10 + i);
    }
    let ninth = p.new_entry(t0 + s(4), ip(50), "Firefox", NEXT, &rnd(20));
    assert!(matches!(ninth, Err(NewError::Full)));
    assert!(matches!(p.status(t0 + s(4), &second, 7), Status::Waiting { .. }), "refused, not dropped");
    // A reload with the pair cookie finds the same entry.
    let again = p.find(t0 + s(5), &third).map(|e| e.code.shown());
    assert_eq!(again, Some(make_code(3)));
    // Expired entries do not count.
    assert!(p.new_entry(t0 + s(302), ip(50), "Firefox", NEXT, &rnd(21)).is_ok());
}

fn make_code(seed: u8) -> String {
    let mut p = Pairing::default();
    p.new_entry(Duration::ZERO, ip(1), "", NEXT, &rnd(seed)).unwrap().code.shown()
}

/// Row 9: a typed code matches when a person misreads or types it differently.
#[test]
fn a_typed_code_is_read_kindly() {
    let want = Code::parse("k0mq1xfp").unwrap();
    for typed in ["K0MQ-1XFP", "k0mq1xfp", " k0mq 1xfp ", "kOmq-Ixfp", "komq-lxfp", "KOMQ LXFP"] {
        assert_eq!(Code::parse(typed).as_ref(), Some(&want), "{typed}");
    }
    for bad in ["k0mq-1xf", "k0mq1xfpp", "k0mq1xfu", "", "k0mq_1xfp"] {
        assert_eq!(Code::parse(bad), None, "{bad}");
    }
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    p.new_entry(t0, ip(30), "Firefox", NEXT, &rnd_k7mq()).unwrap();
    assert_eq!(p.approve(t0, &Code::parse("K7MQ 2XFP").unwrap(), 7, full()), Approve::Done);
}

/// Row 10: the table is in memory only; a new table knows no wait secret.
#[test]
fn a_new_table_knows_nothing() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (_, wait) = make(&mut p, t0, ip(30), 1);
    assert_eq!(Pairing::default().status(t0, &wait, 7), Status::Gone);
}

/// Row 11: an approval made before a token change cannot claim.
#[test]
fn an_approval_from_before_a_token_change_is_gone() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (code, wait) = make(&mut p, t0, ip(30), 1);
    let (old, new) = (p.fingerprint("old-token"), p.fingerprint("new-token"));
    assert_ne!(old, new);
    assert_eq!(p.approve(t0 + s(5), &code, old, full()), Approve::Done);
    assert_eq!(p.status(t0 + s(6), &wait, new), Status::Gone);
    assert_eq!(p.claim(t0 + s(6), &wait, new), Err(Status::Gone));
    assert_eq!(p.claim(t0 + s(7), &wait, old), Err(Status::Gone), "the entry is removed");
}

#[test]
fn the_waiting_list_holds_only_live_entries() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    make(&mut p, t0, ip(30), 1);
    let (code, _) = make(&mut p, t0 + s(200), ip(31), 2);
    let list: Vec<String> = p.waiting(t0 + s(301)).iter().map(|e| e.code.shown()).collect();
    assert_eq!(list, vec![code.shown()]);
}

/// Row 14: the QR names an address that a phone can open.
#[test]
fn the_qr_target_is_the_lan_address_of_the_page() {
    let code = Code::parse("k7mq-2xfp").unwrap();
    assert_eq!(qr_target("192.0.2.10:8080", &code).as_deref(), Some("http://192.0.2.10:8080/pair?code=k7mq2xfp"));
    assert_eq!(qr_target("monitor.local:8080", &code).as_deref(), Some("http://monitor.local:8080/pair?code=k7mq2xfp"));
    for host in ["localhost:8080", "LOCALHOST", "127.0.0.1:8080", "127.1.2.3", "[::1]:8080", "[::1]", ""] {
        assert_eq!(qr_target(host, &code), None, "{host}");
    }
}
