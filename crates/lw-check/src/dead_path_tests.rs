//! Task 0449 with the real checks: `lo` is a path with an address, `lwabsent0` is a dead one.

use crate::readiness::{Readiness, ReadyLevel, assess};
use crate::{Item, check, check_at_start, deep};
use lw_config::{Config, IfaceConfig};
use lw_model::IfaceRole;
use std::net::Ipv4Addr;
use std::path::PathBuf;

/// A documentation address: nothing answers there.
const SILENT: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);

/// (case, interfaces, `[targets] gateway`, code of the path, no path is live)
type Row = (&'static str, &'static [&'static str], Option<Ipv4Addr>, &'static str, bool);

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

#[tokio::test]
async fn a_host_with_no_live_path_is_no_go_in_check_and_at_start() {
    let rows: [Row; 4] = [
        ("absent", &["lwabsent0"], None, "iface_missing", true),
        ("silent", &["lo"], Some(SILENT), "gateway_silent", true),
        ("noroute", &["lo"], None, "no_default_route", true),
        ("onefine", &["lo", "lwabsent0"], Some(Ipv4Addr::LOCALHOST), "iface_missing", false),
    ];
    for (case, ifaces, gateway, path_code, none_live) in rows {
        let h = host(case, ifaces, gateway);
        for (from, items) in [("check", check(&h.0).await), ("start check", check_at_start(&h.0).await)] {
            let ready = assess(&items, &h.0);
            let got = codes(&ready);
            assert!(got.contains(&(path_code, false)), "{case}, {from}: {got:?}");
            assert_eq!(got.contains(&("no_live_path", true)), none_live, "{case}, {from}: {got:?}");
            if none_live {
                assert_eq!(ready.level, ReadyLevel::NoGo, "{case}, {from}");
            }
        }
    }
}

/// One fault, one level and one item, with and without `--deep`.
#[tokio::test]
async fn a_silent_gateway_has_one_level_in_check_and_check_deep() {
    let h = host("deep", &["lo"], Some(SILENT));
    let mut items = check(&h.0).await;
    let proof: Vec<Item> = deep(&[("lo".into(), IfaceRole::Wifi)], h.0.targets.gateway)
        .await
        .into_iter()
        .filter(|i| i.name.starts_with("path proof"))
        .collect();
    assert_eq!(proof.len(), 1, "the path proof ran");
    let alone = assess(&proof, &h.0);
    assert_eq!((alone.level, codes(&alone)), (ReadyLevel::GoWithCaveats, vec![("gateway_silent", false)]));

    let before = assess(&items, &h.0);
    items.extend(proof);
    let after = assess(&items, &h.0);
    assert_eq!((after.level, codes(&after)), (before.level, codes(&before)));
}
