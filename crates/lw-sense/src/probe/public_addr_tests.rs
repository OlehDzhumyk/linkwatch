//! The public address event (task 0225): the hash, the class, and when an answer gives an event.

use super::*;
use crate::probe::stun::mapped;
use crate::probe::stun::tests::{RFC5769_TXID, RFC5769_V4_RESPONSE, with_port};
use lw_model::{EventKind, Record};

const SALT: [u8; SALT_LEN] = [7; SALT_LEN];
const OTHER_SALT: [u8; SALT_LEN] = [9; SALT_LEN];

fn server(n: u8) -> SocketAddr {
    SocketAddr::from(([198, 51, 100, n], 3478))
}

fn v4(a: [u8; 4], port: u16) -> SocketAddrV4 {
    SocketAddrV4::new(Ipv4Addr::from(a), port)
}

fn events(steps: &[Next]) -> Vec<&PublicAddrEvent> {
    steps.iter().filter_map(|n| if let Next::Emit(e) = n { Some(e) } else { None }).collect()
}

/// Every string in `v`, keys too.
fn strings(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
        serde_json::Value::Object(o) => o.iter().for_each(|(k, x)| {
            out.push(k.clone());
            strings(x, out);
        }),
        _ => {}
    }
}

/// A dotted quad: four groups of 1 to 3 digits split by dots.
fn has_dotted_quad(s: &str) -> bool {
    s.split(|c: char| !(c.is_ascii_digit() || c == '.')).any(|w| {
        let parts: Vec<&str> = w.split('.').collect();
        parts.len() >= 4 && parts.windows(4).any(|q| q.iter().all(|p| (1..=3).contains(&p.len())))
    })
}

/// Rejects of the brief: the RFC 5769 sample answer twice, with two mapped ports, is one event; its
/// stored line names no address; another salt gives another hash.
#[test]
fn the_same_address_on_another_port_is_one_event_with_no_address_in_it() {
    let first = mapped(&RFC5769_V4_RESPONSE, &RFC5769_TXID).unwrap();
    let second = mapped(&with_port(50_000), &RFC5769_TXID).unwrap();
    assert_ne!(first.port(), second.port());
    let mut t = Tracker::new("wlo1", SALT);
    let steps = [t.answer(server(1), first, None), t.answer(server(1), second, None)];
    let evs = events(&steps);
    assert_eq!(evs.len(), 1, "{steps:?}");

    let line = serde_json::to_value(Record::Event(EventKind::PublicAddr(evs[0].clone()))).unwrap();
    let text = line.to_string();
    let mut all = Vec::new();
    strings(&line, &mut all);
    assert!(!text.contains("192.0.2.1"), "{text}");
    assert!(!has_dotted_quad(&text), "{text}");
    assert!(all.iter().all(|s| !s.contains(':')), "IPv6 text: {all:?}");
    assert!(!text.contains("32853") && !text.contains("50000"), "a port: {text}");
    assert_eq!(evs[0].hash, addr_hash(&SALT, Ipv4Addr::new(192, 0, 2, 1)));

    let mut other = Tracker::new("wlo1", OTHER_SALT);
    let Next::Emit(e) = other.answer(server(1), first, None) else { panic!("no first event") };
    assert_ne!(e.hash, evs[0].hash, "another salt gives another hash");
}

#[test]
fn the_hash_is_16_hex_of_the_address_only() {
    let h = addr_hash(&SALT, Ipv4Addr::new(192, 0, 2, 1));
    assert_eq!(h.len(), 16);
    assert!(h.chars().all(|c| c.is_ascii_hexdigit()), "{h}");
    assert_ne!(h, addr_hash(&SALT, Ipv4Addr::new(192, 0, 2, 2)));
    assert!(has_dotted_quad("a 192.0.2.1 b") && !has_dotted_quad(&h), "the dotted-quad check itself");
}

/// The class rows: the mapped address first, then the ISP hop; no hop is `unknown`, never `public`.
#[test]
fn class_from_the_mapped_address_and_the_isp_hop() {
    let doc = [203, 0, 113, 9].into(); // a documentation address is not global: never `public`
    let rows: [(Ipv4Addr, Option<Ipv4Addr>, PublicAddrClass); 9] = [
        ([100, 64, 1, 2].into(), None, PublicAddrClass::Cgnat),
        ([10, 0, 0, 2].into(), None, PublicAddrClass::Private),
        ([8, 8, 4, 4].into(), Some([100, 100, 0, 1].into()), PublicAddrClass::Cgnat),
        ([8, 8, 4, 4].into(), Some([9, 9, 9, 10].into()), PublicAddrClass::Public),
        ([8, 8, 4, 4].into(), None, PublicAddrClass::Unknown),
        ([8, 8, 4, 4].into(), Some([10, 1, 0, 1].into()), PublicAddrClass::Unknown),
        ([8, 8, 4, 4].into(), Some(doc), PublicAddrClass::Unknown),
        (doc, Some([9, 9, 9, 10].into()), PublicAddrClass::Unknown),
        ([169, 254, 0, 1].into(), Some([9, 9, 9, 10].into()), PublicAddrClass::Unknown),
    ];
    for (addr, hop, want) in rows {
        assert_eq!(class_of(addr, hop), want, "{addr} hop {hop:?}");
    }
}

/// A NAT pool that gives each server another address: no event flood.
#[test]
fn two_servers_with_two_addresses_give_one_event() {
    let mut t = Tracker::new("eth0", SALT);
    let mut steps = Vec::new();
    for _ in 0..5 {
        steps.push(t.answer(server(1), v4([8, 8, 4, 4], 1000), None));
        steps.push(t.answer(server(2), v4([8, 8, 4, 5], 1001), None));
    }
    assert_eq!(events(&steps).len(), 1, "{steps:?}");
    assert!(!steps.contains(&Next::Reprobe), "{steps:?}");
}

/// A new address is an event only after the same server gives it twice in a row.
#[test]
fn a_change_needs_one_reprobe_of_the_same_server() {
    let mut t = Tracker::new("eth0", SALT);
    assert!(matches!(t.answer(server(1), v4([8, 8, 4, 4], 1), None), Next::Emit(_)));
    // One odd answer, then the old address again: no event.
    assert_eq!(t.answer(server(1), v4([8, 8, 4, 9], 2), None), Next::Reprobe);
    assert_eq!(t.answer(server(1), v4([8, 8, 4, 4], 3), None), Next::Nothing);
    // A real change: the re-probe agrees.
    assert_eq!(t.answer(server(1), v4([8, 8, 4, 9], 4), None), Next::Reprobe);
    let Next::Emit(e) = t.answer(server(1), v4([8, 8, 4, 9], 5), None) else { panic!("no event after the re-probe") };
    assert_eq!(e.hash, addr_hash(&SALT, Ipv4Addr::new(8, 8, 4, 9)));
    // The other server agrees later: no second event.
    assert_eq!(t.answer(server(2), v4([8, 8, 4, 9], 6), None), Next::Nothing);
}

/// A restart of the run in the same session (same salt file): the first answer is an event again,
/// with the same hash, so a reader compares across the restart.
#[test]
fn a_restart_gives_the_same_hash() {
    let a = v4([8, 8, 4, 4], 1);
    let Next::Emit(before) = Tracker::new("eth0", SALT).answer(server(1), a, None) else { panic!() };
    let Next::Emit(after) = Tracker::new("eth0", SALT).answer(server(1), a, None) else { panic!() };
    assert_eq!(before, after);
}

/// The ISP hop found after the first answer changes the class: one more event, same hash.
#[test]
fn a_new_class_with_the_same_address_is_an_event() {
    let mut t = Tracker::new("eth0", SALT);
    let a = v4([8, 8, 4, 4], 1);
    let Next::Emit(first) = t.answer(server(1), a, None) else { panic!() };
    assert_eq!(first.class, PublicAddrClass::Unknown);
    let Next::Emit(second) = t.answer(server(1), a, Some([100, 64, 0, 1].into())) else { panic!() };
    assert_eq!((second.class, &second.hash), (PublicAddrClass::Cgnat, &first.hash));
    assert_eq!(t.answer(server(1), a, Some([100, 64, 0, 1].into())), Next::Nothing);
}
