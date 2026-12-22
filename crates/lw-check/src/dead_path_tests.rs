//! Task 0449 through the real checks, on a network of the test: which paths are live, and which
//! level the host gets.

use crate::net::fake::{FAKE_NET, FakeNet};
use crate::preflight_net::interfaces;
use crate::readiness::{Readiness, ReadyLevel, assess};
use crate::{Item, Level, check, check_at_start, deep};
use lw_config::{Config, IfaceConfig};
use lw_model::IfaceRole;
use std::net::Ipv4Addr;
use std::path::PathBuf;

const IP: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 10);
const GW: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);

/// A config whose data folder is removed at the end of the test.
struct Host(Config);

impl Drop for Host {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0.data_dir);
    }
}

fn host(name: &str, ifaces: &[&str]) -> Host {
    let data_dir: PathBuf = std::env::temp_dir().join(format!("lw-dead-{name}-{}", std::process::id()));
    let interfaces = ifaces.iter().map(|n| IfaceConfig { name: n.to_string(), role: Some(IfaceRole::Wifi) }).collect();
    let mut cfg = Config { data_dir, interfaces, ..Default::default() };
    cfg.router.enabled = false;
    cfg.web.enabled = false;
    Host(cfg)
}

/// A path with an address and a default route; nothing answers yet.
fn routed() -> FakeNet {
    FakeNet::default().path("wlan9", Some(IP), Some(GW))
}

/// (code, blocking) of every readiness item.
fn codes(r: &Readiness) -> Vec<(&'static str, bool)> {
    r.top.iter().chain(&r.items).map(|i| (i.code, i.blocking)).collect()
}

/// The interface checks of one host on the network `net`.
async fn paths(net: FakeNet, h: &Host) -> Vec<Item> {
    let ifaces = h.0.interfaces.iter().map(|i| (i.name.clone(), IfaceRole::Wifi)).collect::<Vec<_>>();
    let mut out = Vec::new();
    FAKE_NET.scope(net, interfaces(&h.0, &ifaces, &mut out)).await;
    crate::line::items(out)
}

#[tokio::test]
async fn interface_checks_with_no_live_path_block() {
    let no_route = FakeNet::default().path("wlan9", Some(IP), None);
    // (case, network, code of the path)
    let rows = [
        ("absent", FakeNet::default(), "iface_missing"),
        ("silent", routed(), "gateway_silent"),
        ("noroute", no_route, "no_default_route"),
    ];
    let (mut got, mut want) = (Vec::new(), Vec::new());
    for (case, net, path_code) in rows {
        let h = host(case, &["wlan9"]);
        let ready = assess(&paths(net, &h).await, &h.0);
        got.push((case, ready.level, codes(&ready)));
        want.push((case, ReadyLevel::NoGo, vec![("no_live_path", true), (path_code, false)]));
    }
    assert_eq!(got, want);
}

/// The path proof lines of `check --deep` on the network `net`.
async fn proof(net: &FakeNet, ifaces: &[&str]) -> Vec<Item> {
    let ifaces: Vec<(String, IfaceRole)> = ifaces.iter().map(|n| (n.to_string(), IfaceRole::Wifi)).collect();
    let all = FAKE_NET.scope(net.clone(), deep(&ifaces, None)).await;
    all.into_iter().map(crate::Line::into_item).filter(|i| i.name.starts_with("path proof")).collect()
}

/// One silent path: `check`, the start check and `check --deep` give one level and one list.
#[tokio::test]
async fn check_the_start_check_and_deep_agree_on_a_silent_gateway() {
    let h = host("deep", &["wlan9"]);
    let net = routed();
    let mut items = FAKE_NET.scope(net.clone(), check(&h.0, |_| String::new())).await;
    let before = assess(&items, &h.0);
    assert!(codes(&before).starts_with(&[("no_live_path", true)]), "{:?}", codes(&before));
    let at_start = FAKE_NET.scope(net.clone(), check_at_start(&h.0)).await;
    assert_eq!(codes(&assess(&at_start, &h.0)), codes(&before));

    let proof = proof(&net, &["wlan9"]).await;
    assert_eq!(codes(&assess(&proof, &h.0)), [("gateway_silent", false)]);
    items.extend(proof);
    let after = assess(&items, &h.0);
    assert_eq!((after.level, codes(&after)), (before.level, codes(&before)));
}

/// Without the ICMP permission that is the one blocker.
#[tokio::test]
async fn no_icmp_permission_adds_no_second_blocker() {
    let h = host("denied", &["wlan9"]);
    let items = FAKE_NET.scope(routed().denied(), check(&h.0, |_| String::new())).await;
    let got = codes(&assess(&items, &h.0));
    let blockers: Vec<&str> = got.iter().filter(|c| c.1).map(|c| c.0).collect();
    assert_eq!(blockers, ["icmp_permission"], "{got:?}");
}

/// A router that ignores ping does not make the path dead, when an internet target answers there.
#[tokio::test]
async fn a_silent_router_with_internet_answers_is_a_caveat() {
    let h = host("ignores-ping", &["wlan9"]);
    // The last configured target: one answer is enough, whichever it is.
    let target = *h.0.targets.internet.last().expect("a target");
    let elsewhere = routed().answers("eth9", target);
    // (case, network, level, codes)
    let rows = [
        ("internet answers", routed().answers("wlan9", target), ReadyLevel::GoWithCaveats, vec![("gateway_silent", false)]),
        ("nothing answers", routed(), ReadyLevel::NoGo, vec![("no_live_path", true), ("gateway_silent", false)]),
        ("only another path", elsewhere, ReadyLevel::NoGo, vec![("no_live_path", true), ("gateway_silent", false)]),
    ];
    for (case, net, level, want) in rows {
        let ready = assess(&paths(net, &h).await, &h.0);
        assert_eq!((ready.level, codes(&ready)), (level, want), "{case}");
    }
}

/// The run probes `[targets] gateway`. A dead default route of the interface still shows.
#[tokio::test]
async fn a_dead_default_route_gateway_shows_beside_the_configured_one() {
    let configured = Ipv4Addr::new(192, 0, 2, 254);
    let mut h = host("two-gateways", &["wlan9"]);
    h.0.targets.gateway = Some(configured.into());
    let only_configured = || routed().answers("wlan9", configured);
    // (case, network, level, codes); the default route of `routed` is GW.
    let rows = [
        ("both answer", only_configured().answers("wlan9", GW), ReadyLevel::Go, vec![]),
        ("route gateway dead", only_configured(), ReadyLevel::GoWithCaveats, vec![("gateway_silent", false)]),
        ("both dead", routed(), ReadyLevel::NoGo, vec![("no_live_path", true), ("gateway_silent", false), ("gateway_silent", false)]),
    ];
    for (case, net, level, want) in rows {
        let ready = assess(&paths(net, &h).await, &h.0);
        assert_eq!((ready.level, codes(&ready)), (level, want), "{case}");
    }
    let top = assess(&paths(only_configured(), &h).await, &h.0).top.expect("the route item");
    assert!(top.fix.contains("wlan9") && top.fix.contains(&GW.to_string()), "{}", top.fix);
}

/// No `[[interfaces]]` and none found: nothing can be measured.
#[tokio::test]
async fn a_host_with_no_interface_is_no_go() {
    let h = host("no-ifaces", &[]);
    let items = FAKE_NET.scope(FakeNet::default(), check(&h.0, |_| String::new())).await;
    let ready = assess(&items, &h.0);
    // The host of the test can add caveats (for example its clock), but no second blocker.
    let blockers: Vec<_> = codes(&ready).into_iter().filter(|c| c.1).collect();
    assert_eq!((ready.level, blockers), (ReadyLevel::NoGo, vec![("no_live_path", true)]));
}

/// Task 0524: without an interface, `check` still shows every problem of the host in one run.
#[tokio::test]
async fn a_host_with_no_interface_still_gets_the_host_lines() {
    let mut h = host("no-ifaces-lines", &[]);
    h.0.web.enabled = true;
    h.0.web.listen = Some("127.0.0.1:0".parse().expect("an address"));
    let items = FAKE_NET.scope(FakeNet::default().denied(), check(&h.0, |_| String::new())).await;
    let line = |name: &str| items.iter().position(|i| i.name == name).unwrap_or_else(|| panic!("no line {name}: {items:?}"));
    let at = ["interfaces", "icmp permission", "data dir", "clock", "web port"].map(line);
    assert!(at.is_sorted() && at[0] == 0, "{at:?}");
    assert_eq!((items[at[0]].level, items[at[1]].level), (Level::Fail, Level::Fail));
    let ready = assess(&items, &h.0);
    assert_eq!(codes(&ready).iter().filter(|c| c.1).map(|c| c.0).collect::<Vec<_>>(), ["icmp_permission", "no_live_path"]);
    assert!(!items.iter().any(|i| i.name == "wired path"), "the first line says it");
}

/// Task 0627: interfaces that were not read are not "no interface", and neither are interfaces
/// without a role: each has a line that names it. The fix gives a role only when the link can be read.
#[tokio::test]
async fn the_check_names_what_the_system_does_not_say() {
    let h = host("unread-ifaces", &[]);
    let lines = async |net: FakeNet| {
        let items = FAKE_NET.scope(net, check(&h.0, |_| String::new())).await;
        assert_eq!(assess(&items, &h.0).level, ReadyLevel::NoGo);
        let of_ifaces = items.into_iter().filter(|i| i.name == "interfaces" || i.name.starts_with("iface "));
        of_ifaces.map(|i| (i.name, i.level, i.code, i.detail, i.fix.unwrap_or_default())).collect::<Vec<_>>()
    };
    let (none, unread, no_role) = ("no network interface to monitor yet", "cannot be read", "no interface has a known role");
    let (cable, not_yet) = ("plug in a cable", "this build cannot measure on this system yet");
    let unread_fix = if cfg!(target_os = "linux") { "make /sys/class/net readable" } else { not_yet };
    let readable = FakeNet::default().path("net7", None, None).no_role("net7");
    // (case, network, detail and fix of the line "interfaces", fix of the line of net7)
    let rows = [
        ("control: read, and there is none", FakeNet::default(), none, cable, None),
        ("not read", FakeNet::default().unread(), unread, unread_fix, None),
        ("no role, no link", FakeNet::default().no_role("net7"), no_role, not_yet, Some(not_yet)),
        ("no role, the link is read", readable, no_role, "set the `role` of each interface", Some("set the `role` of net7")),
    ];
    for (case, net, detail, fix, net7) in rows {
        let got = lines(net).await;
        let (first, rest) = got.split_first().expect(case);
        assert_eq!((first.0.as_str(), first.1, first.2), ("interfaces", Level::Fail, "no_live_path"), "{case}");
        assert!(first.3.contains(detail) && first.4.contains(fix), "{case}: {first:?}");
        assert_eq!(rest.len(), net7.iter().count(), "{case}: {rest:?}");
        for (line, fix) in rest.iter().zip(net7) {
            assert_eq!((line.0.as_str(), line.1), ("iface net7", Level::Warn), "{case}");
            assert!(line.3.contains("not measured") && line.4.contains(fix), "{case}: {line:?}");
        }
    }
}

/// Task 0628: an unread link is not "not present". A reply from the internet says that the path is
/// live; without one nothing says it. Neither case says that the interface is missing.
#[tokio::test]
async fn an_unread_link_is_not_a_missing_interface() {
    let h = host("unread-link", &["wlan9"]);
    let target = *h.0.targets.internet.first().expect("the default config has a target");
    let net = || FakeNet::default().unread_link("wlan9");
    let rows = [("the internet answers", net().answers("wlan9", target), false), ("nothing answers", net(), true)];
    for (case, net, dead) in rows {
        let items = paths(net, &h).await;
        let line = items.iter().find(|i| i.name.contains("wlan9")).expect(case);
        assert_eq!((line.level, line.code), (Level::Warn, ""), "{case}: {line:?}");
        assert!(line.detail.contains("cannot be read"), "{case}: {line:?}");
        assert_eq!(items.iter().any(|i| i.code == "no_live_path"), dead, "{case}");
    }
}
