//! The pairing table and the code format (task 0443 step 2, docs/design/web-pairing.md §12 rows
//! 1-4, 8-11, 14; state table: ADR 0016). Fake clock and fixed random bytes: no sleep.

use crate::Peer;
use crate::guests::KeyKind;
use crate::keys::NewKey;
use crate::limits::{PAIR_BLOCK_S, PAIR_BLOCKS_MAX};
use crate::pairing::{Approve, Code, NewError, Pairing, RANDOM_LEN, Status, Typed};
use crate::pairing_pages::qr_target;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

const NEXT: &str = "/sessions";

/// Another device of the LAN.
fn ip(last: u8) -> Peer {
    peer(IpAddr::V4(Ipv4Addr::new(192, 0, 2, last)))
}

/// A client at `ip`; the service has the address 192.0.2.10.
fn peer(ip: IpAddr) -> Peer {
    Peer { ip, local: Some(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10))) }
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
fn make(p: &mut Pairing, now: Duration, from: Peer, seed: u8) -> (Typed, String) {
    let e = p.new_entry(now, from, "Firefox", NEXT, &rnd(seed)).unwrap();
    (Typed::from(&e.code), e.wait().to_string())
}

/// A new entry for a rejection: its first 4 characters, its id and its wait secret.
fn make_id(p: &mut Pairing, now: Duration, from: Peer, seed: u8) -> (Typed, String, String) {
    let e = p.new_entry(now, from, "Firefox", NEXT, &rnd(seed)).unwrap();
    (Typed::parse(e.code.head()).unwrap(), e.id.clone(), e.wait().to_string())
}

fn blocked(p: &mut Pairing, now: Duration, from: Peer, seed: u8) -> bool {
    matches!(p.new_entry(now, from, "Firefox", NEXT, &rnd(seed)), Err(NewError::Blocked))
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
    let code = make_code(1).replace('-', "");
    assert_eq!(p.claim(t0 + s(6), &code, 7), Err(Status::Gone));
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
    assert_eq!(p.approve(t0, &Typed::parse("K7MQ 2XFP").unwrap(), 7, full()), Approve::Done);
}

/// Task 0568: what finds the entry `k0mq1xfp`. The first 4 or all 8 characters, by the reading rules
/// of a code; no other length, and not 4 characters from another place.
#[test]
fn four_or_eight_typed_characters_find_the_entry() {
    let mut random = rnd(1);
    random[..8].copy_from_slice(&[19, 0, 20, 23, 1, 29, 15, 22]);
    // (typed, read as a code, finds the entry)
    let rows = [
        ("k0mq", true, true),
        ("K0MQ", true, true),
        (" kO-mq ", true, true),
        ("k0mq1xfp", true, true),
        ("KOMQ-LXFP", true, true),
        ("1xfp", true, false),
        ("k0mp", true, false),
        ("k0mq1xfq", true, false),
        ("", false, false),
        ("k0m", false, false),
        ("k0mq1", false, false),
        ("k0mq1xf", false, false),
        ("k0mq1xfpp", false, false),
        ("k0mu", false, false),
    ];
    for (text, reads, finds) in rows {
        let (mut p, t0) = (Pairing::default(), Duration::ZERO);
        p.new_entry(t0, ip(30), "Firefox", NEXT, &random).unwrap();
        let typed = Typed::parse(text);
        assert_eq!(typed.is_some(), reads, "{text}");
        let Some(typed) = typed else { continue };
        assert_eq!(p.by_code(t0, &typed).is_some(), finds, "{text}");
        assert_eq!(p.approve(t0, &typed, 7, full()), if finds { Approve::Done } else { Approve::NotFound }, "{text}");
    }
}

/// Task 0568: 4 characters never point to a request that came after the one a person saw. A code
/// with the same first 4 characters is drawn again while the entry is in the table, in every state.
#[test]
fn two_entries_never_share_their_first_four_characters() {
    // `k7mq2xfq` and `k7mr2xfq`, beside `k7mq2xfp`.
    let near = |fourth: u8| {
        let mut r = rnd(9);
        r[..8].copy_from_slice(&[19, 7, 20, fourth, 2, 29, 15, 23]);
        r
    };
    // (state of the first entry, when the second one comes, refused)
    let rows = [
        ("waiting", 10, true),
        ("approved", 10, true),
        ("rejected", 10, true),
        ("expired", 301, true),
        ("claimed", 10, false),
        ("dead", 360, false),
    ];
    for (state, at, refused) in rows {
        let (mut p, t0) = (Pairing::default(), Duration::ZERO);
        let e = p.new_entry(t0, ip(30), "Firefox", NEXT, &rnd_k7mq()).unwrap();
        let (code, id, wait) = (Typed::from(&e.code), e.id.clone(), e.wait().to_string());
        if matches!(state, "approved" | "claimed") {
            assert_eq!(p.approve(t0 + s(1), &code, 7, full()), Approve::Done);
        }
        if state == "claimed" {
            p.claim(t0 + s(2), &wait, 7).unwrap();
        }
        if state == "rejected" {
            assert!(p.reject(t0 + s(1), &id).is_some());
        }
        let second = p.new_entry(t0 + s(at), ip(31), "Firefox", NEXT, &near(23));
        assert_eq!(matches!(second, Err(NewError::Taken)), refused, "{state}");
        assert!(p.new_entry(t0 + s(at), ip(32), "Firefox", NEXT, &near(24)).is_ok(), "{state}: another 4th character");
    }
}

/// The rows of `rejected` in the state table of ADR 0016: which entry a reject ends, what its browser
/// sees, and whether its address is blocked.
#[test]
fn a_reject_ends_only_a_live_entry() {
    // (state, seconds of the reject, it works, the status after it)
    let rows = [
        ("waiting", 5, true, Status::Rejected),
        ("approved", 5, true, Status::Rejected),
        ("rejected", 5, false, Status::Rejected),
        ("claimed", 5, false, Status::Gone),
        ("approval expired", 70, false, Status::Expired),
        ("expired", 300, false, Status::Expired),
        ("dead", 360, false, Status::Gone),
    ];
    for (state, at, works, after) in rows {
        let (mut p, t0) = (Pairing::default(), Duration::ZERO);
        let (typed, id, wait) = make_id(&mut p, t0, ip(30), 1);
        let (other, _, other_wait) = make_id(&mut p, t0, ip(30), 2);
        if matches!(state, "approved" | "claimed" | "approval expired") {
            assert_eq!(p.approve(t0 + s(1), &typed, 7, full()), Approve::Done);
        }
        if state == "claimed" {
            p.claim(t0 + s(2), &wait, 7).unwrap();
        }
        if state == "rejected" {
            assert!(p.reject(t0 + s(2), &id).is_some());
        }
        let now = t0 + s(at);
        assert!(p.reject(now, "").is_none() && p.reject(now, &wait).is_none(), "{state}: only the id names an entry");
        assert_eq!(p.reject(now, &id), works.then_some(true), "{state}");
        assert_eq!(p.status(now, &wait, 7), after, "{state}");
        assert_eq!(p.claim(now, &wait, 7).err(), Some(after), "{state}: a claim");
        assert!(p.find(now, &wait).is_none() && p.by_code(now, &typed).is_none(), "{state}");
        assert_eq!(p.approve(now, &typed, 7, full()), Approve::NotFound, "{state}");
        assert_eq!(blocked(&mut p, now, ip(30), 3), works || state == "rejected", "{state}: the block");
        if at < 300 {
            // Another person behind the same address goes on.
            assert!(matches!(p.status(now, &other_wait, 7), Status::Waiting { .. }), "{state}: the other entry");
            assert_eq!(p.approve(now, &other, 7, full()), Approve::Done, "{state}: the other entry");
        }
        assert_eq!(p.status(t0 + s(360), &wait, 7), Status::Gone, "{state}: at the end");
    }
}

/// Which address a reject blocks, and for how long. The unblocked rows also show that a client cannot block
/// another one, and no client behind a proxy on the host.
#[test]
fn a_reject_blocks_the_whole_address_for_ten_minutes() {
    let a = |text: &str| peer(text.parse().unwrap());
    // (rejected at 5 s, the new code comes from, seconds, blocked)
    let end = 5 + PAIR_BLOCK_S;
    let rows = [
        ("192.0.2.30", "192.0.2.30", 5, true),
        ("192.0.2.30", "192.0.2.30", end - 1, true),
        ("192.0.2.30", "192.0.2.30", end, false),
        ("192.0.2.30", "::ffff:192.0.2.30", 6, true),
        ("::ffff:192.0.2.30", "192.0.2.30", 6, true),
        ("192.0.2.30", "192.0.2.31", 6, false),
        ("2001:db8::1", "2001:db8::1", 6, true),
        ("2001:db8::1", "2001:db8::2", 6, false),
        ("127.0.0.1", "127.0.0.1", 6, false),
        ("127.0.0.9", "127.0.0.9", 6, false),
        ("::1", "::1", 6, false),
        ("::ffff:127.0.0.1", "127.0.0.1", 6, false),
        ("192.0.2.10", "192.0.2.10", 6, false),
    ];
    let host = ["127.0.0.1", "127.0.0.9", "::1", "::ffff:127.0.0.1", "192.0.2.10"];
    for (from, next, at, want) in rows {
        let (mut p, t0) = (Pairing::default(), Duration::ZERO);
        let (_, id, wait) = make_id(&mut p, t0, a(from), 1);
        // The answer says what a new code from the same address meets.
        assert_eq!(p.reject(t0 + s(5), &id), Some(!host.contains(&from)), "{from}");
        assert_eq!(p.status(t0 + s(5), &wait, 7), Status::Rejected, "{from}");
        assert_eq!(blocked(&mut p, t0 + s(at), a(next), 2), want, "{from}, then {next} at {at} s");
    }
}

/// A second rejected entry of one address starts the 10 minutes again; a full list drops the block
/// that ends first and takes the new one.
#[test]
fn the_block_list_takes_every_reject() {
    let (mut p, t0) = (Pairing::default(), Duration::ZERO);
    let (_, first, _) = make_id(&mut p, t0, ip(30), 1);
    let (_, second, _) = make_id(&mut p, t0, ip(30), 2);
    assert!(p.reject(t0, &first).is_some() && p.reject(t0 + s(100), &second).is_some());
    assert!(blocked(&mut p, t0 + s(PAIR_BLOCK_S + 99), ip(30), 3));
    assert!(!blocked(&mut p, t0 + s(PAIR_BLOCK_S + 100), ip(30), 3));

    let (mut p, last) = (Pairing::default(), u8::try_from(PAIR_BLOCKS_MAX).unwrap());
    for i in 0..=last {
        let mut random = rnd(1);
        (random[0], random[1]) = (i % 32, i / 32);
        let id = p.new_entry(t0 + s(i.into()), ip(100 + i), "Firefox", NEXT, &random).unwrap().id.clone();
        assert!(p.reject(t0 + s(i.into()), &id).is_some(), "{i}");
    }
    let now = t0 + s(last.into());
    let still: Vec<u8> = (0..=last).filter(|i| blocked(&mut p, now, ip(100 + i), 2)).collect();
    assert_eq!(still, (1..=last).collect::<Vec<_>>());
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
    let list: Vec<Typed> = p.waiting(t0 + s(301)).iter().map(|e| Typed::from(&e.code)).collect();
    assert_eq!(list, vec![code]);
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
