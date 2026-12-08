//! Task 0449 with the real checks: `lo` is a path with an address, `lwabsent0` is a dead one. A test
//! host can lack the ICMP permission, so no result here may depend on a ping that works.

use crate::preflight_net::interfaces;
use crate::readiness::{Readiness, ReadyLevel, assess};
use crate::{Item, check, check_at_start, deep};
use lw_config::{Config, IfaceConfig};
use lw_model::IfaceRole;
use std::net::Ipv4Addr;
use std::path::PathBuf;

/// A documentation address: nothing answers there.
const SILENT: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);

/// (case, interface, `[targets] gateway`, code of the path)
type Row = (&'static str, &'static str, Option<Ipv4Addr>, &'static str);

/// A config whose data folder is removed at the end of the test.
struct Host(Config);

impl Drop for Host {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0.data_dir);
    }
}

fn host(name: &str, ifaces: &[&str], gateway: Option<Ipv4Addr>) -> Host {
    let data_dir: PathBuf = std::env::temp_dir().join(format!("lw-dead-{name}-{}", std::process::id()));
    let interfaces = ifaces.iter().map(|n| IfaceConfig { name: n.to_string(), role: Some(IfaceRole::Wifi) }).collect();
    let mut cfg = Config { data_dir, interfaces, ..Default::default() };
    cfg.router.enabled = false;
    cfg.web.enabled = false;
    cfg.targets.gateway = gateway.map(Into::into);
    Host(cfg)
}

/// (code, blocking) of every readiness item.
fn codes(r: &Readiness) -> Vec<(&'static str, bool)> {
    r.top.iter().chain(&r.items).map(|i| (i.code, i.blocking)).collect()
}

/// The interface checks alone, without the ICMP permission line: a dead path is the only fault.
#[tokio::test]
async fn interface_checks_with_no_live_path_block() {
    let rows: [Row; 3] = [
        ("absent", "lwabsent0", None, "iface_missing"),
        ("silent", "lo", Some(SILENT), "gateway_silent"),
        ("noroute", "lo", None, "no_default_route"),
    ];
    let (mut got, mut want) = (Vec::new(), Vec::new());
    for (case, iface, gateway, path_code) in rows {
        let h = host(case, &[iface], gateway);
        let mut out = Vec::new();
        interfaces(&h.0, &[(iface.into(), IfaceRole::Wifi)], &mut out).await;
        let ready = assess(&out, &h.0);
        got.push((case, ready.level, codes(&ready)));
        want.push((case, ReadyLevel::NoGo, vec![("no_live_path", true), (path_code, false)]));
    }
    assert_eq!(got, want);
}

/// One silent path: `check`, the start check and `check --deep` give one level and one list.
#[tokio::test]
async fn check_the_start_check_and_deep_agree_on_a_silent_gateway() {
    let h = host("deep", &["lo"], Some(SILENT));
    let mut items = check(&h.0).await;
    let before = assess(&items, &h.0);
    // Without the ICMP permission that is the blocker, alone. With it, the dead path is.
    let denied = codes(&before).contains(&("icmp_permission", true));
    assert_eq!(codes(&before).contains(&("no_live_path", true)), !denied, "{:?}", codes(&before));
    assert_eq!(before.level, ReadyLevel::NoGo);
    assert_eq!(codes(&assess(&check_at_start(&h.0).await, &h.0)), codes(&before));

    let proof: Vec<Item> = deep(&[("lo".into(), IfaceRole::Wifi)], h.0.targets.gateway)
        .await
        .into_iter()
        .filter(|i| i.name.starts_with("path proof"))
        .collect();
    assert_eq!(proof.len(), 1, "the path proof ran");
    let want: &[(&str, bool)] = if denied { &[] } else { &[("gateway_silent", false)] };
    assert_eq!(codes(&assess(&proof, &h.0)), want);
    items.extend(proof);
    let after = assess(&items, &h.0);
    assert_eq!((after.level, codes(&after)), (before.level, codes(&before)));
}
