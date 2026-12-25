//! Task 0687: the router task writes what the router says over UPnP, and its outside address nowhere.

use super::*;
use crate::fs_network_facts::{ctx_on, events_so_far, next};
use crate::model::{NoFactCause, ReaderState, Record};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const ADDR: &str = "10.77.0.2";

/// A router on loopback that has `ADDR` in each answer. `refuse`: only the poll of the counters works, and each
/// error has the address in its text.
async fn router_on_loopback(refuse: bool) -> Config {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut cfg = Config::default();
    cfg.targets.gateway = Some("127.0.0.1".parse().unwrap());
    cfg.router.enabled = true;
    cfg.router.upnp_url = Some(format!("http://{}/d.xml", l.local_addr().unwrap()));
    tokio::spawn(async move {
        while let Ok((mut c, _)) = l.accept().await {
            let mut req = Vec::new();
            while !(req.starts_with(b"GET") && req.ends_with(b"\r\n\r\n")) && !req.ends_with(b"Envelope>") {
                let mut part = [0u8; 2048];
                match c.read(&mut part).await {
                    Ok(n) if n > 0 => req.extend(&part[..n]),
                    _ => break,
                }
            }
            let req = String::from_utf8_lossy(&req);
            let body = if req.starts_with("GET") {
                "<service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType><controlURL>/i</controlURL></service>"
                    .to_string()
            } else {
                format!(
                    "<NewUptime>5</NewUptime><NewConnectionStatus>{ADDR}</NewConnectionStatus><NewNATEnabled>1</NewNATEnabled>\
                     <NewConnectionType>{ADDR}</NewConnectionType><NewExternalIPAddress>{ADDR}</NewExternalIPAddress>\
                     <NewExternalPort>80</NewExternalPort><NewInternalClient>{ADDR}</NewInternalClient>"
                )
            };
            let answer = if refuse && !req.starts_with("GET") && !req.contains("#GetStatusInfo") {
                format!("HTTP/1.1 500 {ADDR}\r\n\r\n<errorCode>401</errorCode><errorDescription>{ADDR}</errorDescription>")
            } else {
                format!("HTTP/1.1 200 OK\r\n\r\n{body}")
            };
            let _ = c.write_all(answer.as_bytes()).await;
        }
    });
    cfg
}

/// Everything below `dir` as text.
fn all_files(dir: &std::path::Path) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        text += &if path.is_dir() { all_files(&path) } else { String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned() };
    }
    text
}

/// The Rejects line and I1: the session gets the class and the salted hash of the function of the STUN event. The
/// records, the files and the log at each level do not have the address.
#[tokio::test]
async fn a_private_outside_address_is_a_class_and_a_hash_and_is_nowhere_else() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["lw-none0"], router_on_loopback(false).await).await;
    let meta = std::fs::read(dir.path().join("facts/meta.json")).unwrap();
    ctx.live.update(|s| s.session = Some(serde_json::from_slice(&meta).unwrap()));
    let mut feed = ctx.live.feed.subscribe();
    let (lines, _g) = crate::log::capture::capture();
    let mut records = Vec::new();
    let facts = tokio::select! {
        end = router_loop(ctx.clone()) => panic!("the task ended: {end:?}"),
        facts = next(&mut feed, |rec| {
            records.push(rec.clone());
            if let Record::Event(EventKind::RouterFacts(f)) = rec { Some(f.clone()) } else { None }
        }) => facts,
    };
    assert_eq!((facts.nat, facts.port_rules, facts.no_value.port_rules), (Some(true), None, Some(NoFactCause::NoValue)));
    assert_eq!(facts.iface, None, "no path has this gateway");
    let salt = store::addr_salt::load_or_create(&live_session_dir(&ctx).unwrap()).unwrap();
    let want = PublicAddrEvent {
        iface: String::new(),
        source: PublicAddrSource::Upnp,
        hash: addr_hash(&salt, ADDR.parse().unwrap()),
        class: PublicAddrClass::Private,
    };
    assert!(records.contains(&Record::Event(EventKind::PublicAddr(want.clone()))), "{records:?}");
    assert!(records.iter().any(|r| matches!(r, Record::Router(_))));

    ctx.store.as_ref().clone().close(serde_json::json!({})).await.unwrap();
    let stored = all_files(dir.path());
    assert!(stored.contains(&want.hash), "the event is in the session: {stored}");
    for text in [stored, format!("{records:?}"), format!("{:?}", lines.lines())] {
        assert!(!text.contains(ADDR), "{text}");
    }
}

/// I3 and H5: a router that refuses all but the poll is a reader that works, and the set says "refused".
#[tokio::test]
async fn a_router_that_refuses_the_new_actions_keeps_the_state_on() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["lw-none0"], router_on_loopback(true).await).await;
    let mut feed = ctx.live.feed.subscribe();
    let (lines, _g) = crate::log::capture::capture();
    let _ = tokio::time::timeout(Duration::from_secs(2), router_loop(ctx.clone())).await;
    let events = events_so_far(&ctx, &mut feed).await;
    let refused = Some(NoFactCause::Refused);
    let mut states = 0;
    for ev in &events {
        match ev {
            EventKind::ReaderState(s) => {
                assert_eq!((s.reader, s.state), (ReaderName::RouterUpnp, ReaderState::On));
                states += 1;
            }
            EventKind::RouterFacts(f) => {
                assert_eq!((f.no_value.outside_addr, f.no_value.nat, f.no_value.port_rules), (refused, refused, refused));
                assert_eq!(f.no_value.ipv6_firewall, Some(NoFactCause::NotOffered));
                states += 10;
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(states, 11, "one state and one set: {events:?}");
    assert!(!format!("{events:?} {:?}", lines.lines()).contains(ADDR));
}

/// The first address, then one that two answers in sequence have. Two addresses in turn write no event.
#[test]
fn an_outside_address_is_an_event_when_it_stays() {
    const SALT: [u8; SALT_LEN] = [7; SALT_LEN];
    let note = |seen: &[[u8; 4]]| {
        let mut watch = OutsideWatch::default();
        let mut told = Vec::new();
        for (i, addr) in seen.iter().enumerate() {
            told.extend(watch.note(&SALT, router::OutsideAddr::of((*addr).into()).unwrap()).map(|(_, class)| (i, class)));
        }
        told
    };
    let (own, shared, global) = ([10, 77, 0, 2], [100, 64, 0, 9], [8, 8, 4, 4]);
    use PublicAddrClass::{Cgnat, Private, Unknown};
    assert_eq!(note(&[own, own, shared, shared, shared]), [(0, Private), (3, Cgnat)]);
    assert_eq!(note(&[own, shared, own, shared, own]), [(0, Private)]);
    // Nobody on the internet saw it, and the analysis reads `public` as a proof: never here.
    assert_eq!(note(&[global]), [(0, Unknown)]);
}
