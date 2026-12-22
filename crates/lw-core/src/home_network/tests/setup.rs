//! What a confirmation saves, and the reason of each path that has no part in it (task 0571, §6 "Set
//! up"). The host is that of D1: cable `eth0` and Wi-Fi `wlo1` behind one router.

use super::super::setup::{Blocker, Change};
use super::*;
use Blocker::*;

/// [`d1`] with a scan that knows the password of the Wi-Fi, after `change`.
fn host(change: impl FnOnce(&mut Host)) -> Host {
    changed(|h| {
        h.scan(AP, Some("WPA2"));
        change(h);
    })
}

/// The blockers of the cable and of the Wi-Fi; whether there is an offer.
#[test]
fn each_path_that_cannot_be_saved_has_its_reason() {
    type Row = (&'static str, fn(&mut Host), [Option<Blocker>; 2]);
    let rows: &[Row] = &[
        ("both", |_| {}, [None, None]),
        (
            "a permanent entry",
            |h| (h.path("eth0").gateway_mac, h.path("eth0").gateway_permanent) = (None, true),
            [Some(PermanentRouter), None],
        ),
        ("no MAC", |h| h.path("eth0").gateway_mac = None, [Some(RouterUnknown), None]),
        ("the placeholder of macOS", |h| h.path("eth0").gateway_mac = Some(HIDDEN.into()), [Some(RouterUnknown), None]),
        ("the placeholder on each path, also in the record", |h| h.hide_routers(), [Some(RouterUnknown); 2]),
        ("no cable", |h| h.no_ipv4("eth0"), [Some(NotConnected), None]),
        ("facts 15 s old", |h| h.now += 15_000_000_000, [None, None]),
        ("facts 15.1 s old", |h| h.now += 15_100_000_000, [Some(OldFacts); 2]),
        ("no pass yet", |h| h.facts.read_boot_ns = None, [Some(OldFacts); 2]),
        ("Open", |h| h.scan(AP, Some("Open")), [None, Some(NoPassword)]),
        ("OWE", |h| h.scan(AP, Some("OWE")), [None, Some(NoPassword)]),
        ("WEP", |h| h.scan(AP, Some("WEP")), [None, Some(NoPassword)]),
        ("a hidden open Wi-Fi", |h| (h.scan(AP, Some("Open")), h.path("wlo1").ssid = None).0, [None, Some(NoPassword)]),
        ("no security in the scan", |h| h.scan(AP, None), [None, Some(SecurityUnknown)]),
        ("no scan yet", |h| h.scans.clear(), [None, Some(SecurityUnknown)]),
        ("the scan has another access point only", |h| h.scan("00:00:5e:00:53:a1", Some("WPA2")), [None, Some(SecurityUnknown)]),
        ("the joined access point is not known", |h| h.path("wlo1").bssid = None, [None, Some(SecurityUnknown)]),
        ("no Wi-Fi name", |h| h.path("wlo1").ssid = None, [None, Some(NameUnknown)]),
        ("a hidden name", |h| h.path("wlo1").ssid = Some(String::new()), [None, Some(NameUnknown)]),
        ("another kind of path", |h| h.path("eth0").role = IfaceRole::Other, [Some(OtherKind), None]),
        // The saved router is that of the other path.
        ("the cable has another router", |h| h.path("eth0").gateway_mac = Some(OTHER_ROUTER.into()), [Some(OtherRouter), None]),
        ("the Wi-Fi has another router", |h| h.path("wlo1").gateway_mac = Some(OTHER_ROUTER.into()), [None, Some(OtherRouter)]),
    ];
    for (case, change, want) in rows {
        let h = host(change);
        let got = h.view().set_up();
        assert_eq!(got.blockers, *want, "{case}");
        assert_eq!(got.offer.is_some(), want.contains(&None), "{case}");
        // A Wi-Fi name that is not allowed to be home is never in the offer.
        let seen = got.offer.map(|o| o.seen).unwrap_or_default();
        assert_eq!(seen.contains(&Some("TestNet".into())), want[1].is_none(), "{case}");
    }
}

/// The change that the confirmation names first, and the record that it writes. "Everyone" is on before
/// each row and off after it.
#[test]
fn the_offer_names_the_change_and_the_record_that_it_makes() {
    let off = |h: &mut Host| h.record = h.record.as_ref().map(HomeRecord::turned_off);
    let strange = |h: &mut Host| ["eth0", "wlo1"].map(|p| h.path(p).gateway_mac = Some(OTHER_ROUTER.to_uppercase())).len();
    let named = |h: &mut Host, name: &str| h.path("wlo1").ssid = Some(name.into());
    let saved = |h: &mut Host, names: &[&str]| h.record.as_mut().unwrap().ssids = names.iter().map(|n| (*n).into()).collect();
    let rows = [
        ("no record", host(|h| h.record = None), Change::First, ROUTER, vec!["TestNet"]),
        (
            "off, the same router: its names stay",
            host(|h| (off(h), named(h, "TestNet-5")).0),
            Change::First,
            ROUTER,
            vec!["TestNet-5", "TestNet"],
        ),
        ("off, another network", host(|h| (off(h), strange(h), named(h, "OtherNet")).0), Change::First, OTHER_ROUTER, vec!["OtherNet"]),
        // A record with the placeholder does not count: it is no home, so nothing changed.
        (
            "the saved MAC is the placeholder",
            host(|h| (h.save_router(HIDDEN), named(h, "OtherNet")).1),
            Change::First,
            ROUTER,
            vec!["OtherNet"],
        ),
        ("nothing new", host(|_| {}), Change::Same, ROUTER, vec!["TestNet"]),
        ("a second band", host(|h| named(h, "TestNet-5")), Change::Same, ROUTER, vec!["TestNet-5", "TestNet"]),
        (
            "a fifth name: the last saved one goes",
            host(|h| (saved(h, &["a", "b", "c", "d"]), ()).1),
            Change::Same,
            ROUTER,
            vec!["TestNet", "a", "b", "c"],
        ),
        (
            "a new router: every saved name stays",
            host(|h| (strange(h), saved(h, &["TestNet", "TestNet-5"])).1),
            Change::NewRouter,
            OTHER_ROUTER,
            vec!["TestNet", "TestNet-5"],
        ),
        ("another home", host(|h| (strange(h), named(h, "OtherNet")).1), Change::OtherNetwork, OTHER_ROUTER, vec!["OtherNet"]),
        // Without a Wi-Fi name nothing says that it is the old home.
        ("a cable to another router", host(|h| (strange(h), h.no_ipv4("wlo1")).1), Change::OtherNetwork, OTHER_ROUTER, vec![]),
        // The cable is at the office; the Wi-Fi shows that the router at home changed.
        (
            "the home Wi-Fi goes before a strange cable",
            host(|h| {
                h.path("eth0").gateway_mac = Some("00:00:5e:00:53:03".into());
                h.path("wlo1").gateway_mac = Some(OTHER_ROUTER.into());
            }),
            Change::NewRouter,
            OTHER_ROUTER,
            vec!["TestNet"],
        ),
    ];
    for (case, h, change, router, names) in rows {
        let offer = h.view().set_up().offer.unwrap_or_else(|| panic!("{case}: no offer"));
        assert_eq!((offer.change, offer.gateway_mac.as_str()), (change, router), "{case}");
        assert_eq!(offer.ssids, names, "{case}");
        let old = HomeRecord { declined: vec!["d".into()], ..h.record.clone().unwrap_or_default() };
        let new = offer.record(&old, "2026-12-23".into());
        assert_eq!((new.enabled, new.gateway_mac.as_deref(), new.confirmed.as_deref()), (true, Some(router), Some("2026-12-23")), "{case}");
        assert!(new.ssids == names && new.declined == old.declined && new.everyone_for.is_none(), "{case}");
        // After it, the network is the home, and the next confirmation changes nothing.
        let after = Host { record: Some(new), ..h.clone() };
        assert_eq!(asks(&after, true, "127.0.0.1", "127.0.0.1"), Home, "{case}");
        let next = after.view().set_up().offer.unwrap();
        assert!(next.change == Change::Same && next.ssids == names, "{case}: a second confirmation");
    }
}
