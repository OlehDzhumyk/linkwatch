//! Task 0434 through the real checks: a Wi-Fi interface that the OS has not joined, and a host in
//! auto mode with no interface yet. Steps hold a placeholder network name only.

use crate::net::fake::{FAKE_NET, FakeNet};
use crate::preflight_wifi::{FAKE_RADIO, FakeRadio, wifi_checks};
use crate::{Item, Level, check};
use lw_config::Config;
use lw_model::IfaceRole;

/// (level, name, detail, fix) of an item, for the assert messages (`Item` has no `Debug`).
fn show<I: std::borrow::Borrow<Item>>(items: &[I]) -> Vec<(Level, &str, &str, Option<&str>)> {
    items.iter().map(|i| i.borrow()).map(|i| (i.level, i.name.as_str(), i.detail.as_str(), i.fix.as_deref())).collect()
}

/// Reject (b): a joined radio gets the OK line; one that is not joined gets `wifi_not_connected`
/// with the OS step (nmcli with `<network>`, and a netplan `wifis:` block), and no OK line.
#[tokio::test]
async fn a_wifi_path_that_is_not_joined_gets_the_os_step() {
    let rows = [("joined", FakeRadio::default(), None), ("not joined", FakeRadio::not_joined(), Some(Level::Warn))];
    for (case, radio, want) in rows {
        let wlan9 = [("wlan9".to_string(), IfaceRole::Wifi)];
        let out = FAKE_RADIO
            .scope(radio, async {
                let mut out = Vec::new();
                wifi_checks(&wlan9, &mut out);
                out
            })
            .await;
        let hit = out.iter().find(|i| i.code == "wifi_not_connected");
        assert_eq!(hit.map(|i| i.level), want, "{case}: {:?}", show(&out));
        let Some(hit) = hit else { continue };
        assert_eq!(hit.name, "wifi wlan9", "{case}");
        assert!(hit.detail.contains("not connected"), "{case}: {}", hit.detail);
        let fix = hit.fix.as_deref().unwrap_or_default();
        assert!(fix.contains(r#"nmcli device wifi connect "<network>" --ask"#), "{case}: {fix}");
        assert!(fix.contains("wifis:"), "{case}: {fix}");
        assert!(!out.iter().any(|i| i.level == Level::Ok && i.name == "wifi wlan9"), "{case}: {:?}", show(&out));
    }
}

/// Hard case: auto mode and the only adapter comes later. The check says that there is no
/// interface yet and gives the next step; the run waits for one (lw-run `hot_add`).
#[tokio::test]
async fn auto_mode_with_no_interface_says_what_to_do_next() {
    let cfg = Config { data_dir: std::env::temp_dir().join("lw-check-no-iface"), ..Default::default() };
    let out = FAKE_NET.scope(FakeNet::default(), check(&cfg, |_| String::new())).await;
    let first = out.first().expect("one item");
    assert_eq!((first.level, first.code), (Level::Fail, "no_live_path"), "{:?}", show(&out));
    assert!(first.detail.contains("no network interface to monitor yet"), "{}", first.detail);
    let fix = first.fix.as_deref().unwrap_or_default();
    assert!(fix.contains("adds it when it appears") && fix.contains(r#""<network>""#), "{fix}");
}
