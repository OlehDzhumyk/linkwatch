//! Task 0449 through the real checks, on a network of the test: which paths are live, and which
//! level the host gets.

use crate::net::fake::{FAKE_NET, FakeNet};
use crate::preflight_net::interfaces;
use crate::readiness::{Readiness, ReadyLevel, assess};
use crate::{Item, check, check_at_start, deep};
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
    out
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
    all.into_iter().filter(|i| i.name.starts_with("path proof")).collect()
}

/// One silent path: `check`, the start check and `check --deep` give one level and one list.
#[tokio::test]
async fn check_the_start_check_and_deep_agree_on_a_silent_gateway() {
    let h = host("deep", &["wlan9"]);
    let net = routed();
    let mut items = FAKE_NET.scope(net.clone(), check(&h.0)).await;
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
    let items = FAKE_NET.scope(routed().denied(), check(&h.0)).await;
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
