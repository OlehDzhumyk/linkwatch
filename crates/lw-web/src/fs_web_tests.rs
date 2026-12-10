//! The web rows of docs/FAILURE-SCENARIOS.md: F2 (hostile SSID text). The server runs on a local socket of the test host.

use super::*;
use crate::live::IfaceLive;
use crate::test_util::{get, json, raw, start};

/// An SSID that runs script when a page writes it as HTML.
const HOSTILE_SSID: &str = r#"<script>alert(1)</script><img src=x onerror="alert(2)">"#;

#[tokio::test]
async fn fs_f02_a_hostile_ssid_reaches_the_page_as_data_and_no_ui_module_writes_html() {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    live.update(|s| {
        let wifi =
            crate::model::WifiStation { iface: "wlan0".into(), connected: true, ssid: Some(HOSTILE_SSID.into()), ..Default::default() };
        s.ifaces.insert("wlan0".into(), IfaceLive { name: "wlan0".into(), wifi: Some(wifi), ..Default::default() });
    });
    let (addr, stop) = start(live, d.path().to_path_buf(), None).await;

    // The API gives the SSID as a JSON string, byte for byte.
    let r = raw(addr, "GET /api/status HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n").await;
    assert!(r.to_ascii_lowercase().contains("content-type: application/json"), "{r}");
    let v = json(r.split_once("\r\n\r\n").unwrap().1);
    assert_eq!(v["ifaces"]["wlan0"]["wifi"]["ssid"], HOSTILE_SSID);

    // The UI writes text with `textContent`: no module served has an HTML sink.
    for (name, _) in UI_MODULES {
        let (c, js_body) = get(addr, &format!("/js/{name}")).await;
        assert_eq!(c, 200, "{name}");
        for bad in ["innerHTML", "outerHTML", "insertAdjacentHTML", "document.write", "eval("] {
            assert!(!js_body.contains(bad), "{name} uses {bad}");
        }
    }

    // A script that gets into the page all the same cannot run inline.
    let r = raw(addr, "GET / HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n").await.to_ascii_lowercase();
    let csp = r.lines().find_map(|l| l.strip_prefix("content-security-policy: ")).unwrap_or_else(|| panic!("no CSP: {r}"));
    assert!(csp.contains("default-src 'self'") && !csp.contains("unsafe-inline"), "{csp}");
    let _ = stop.send(());
}
