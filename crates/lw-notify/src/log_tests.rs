//! Task 0560: the journal line of an alert that could not be delivered. Its key can end with an
//! interface name, and a name made from a MAC (`wlx<12 hex digits>`) is its alias in the line. The
//! MACs are of the documentation range (RFC 7042).

use crate::config::Alerts;
use crate::on::{AlertMsg, channel, run_loop};
use tokio::sync::watch;
#[path = "../../lw-run/src/log/capture.rs"]
mod capture;
use capture::capture;

/// No webhook is set, so each delivery fails without a network. The cooldown uses the full key:
/// a second alert of one path is held back, and the second adapter of the same kind has its own.
#[tokio::test]
async fn a_failed_delivery_logs_the_key_with_the_alias_and_the_cooldown_keeps_the_full_key() {
    let rows = [
        ("advisor:wifi_power_save:wlx00005e005301", Some("advisor:wifi_power_save:wifi-usb")),
        ("advisor:wifi_power_save:wlx00005e005301", None),
        ("advisor:wifi_power_save:wlx00005e005302", Some("advisor:wifi_power_save:wifi-usb")),
        ("advisor:wifi_power_save:cleared:enx00005e005303", Some("advisor:wifi_power_save:cleared:eth-usb")),
        ("advisor:wifi_power_save:wlo1", Some("advisor:wifi_power_save:wlo1")),
        ("outage:internet_problem", Some("outage:internet_problem")),
    ];
    let (tx, rx) = channel();
    for (key, _) in rows {
        tx.send(AlertMsg { key: key.into(), title: "t".into(), body: "b".into(), urgent: false });
    }
    drop(tx);
    let (_stop, stop_rx) = watch::channel(false);
    let (lines, _g) = capture();
    run_loop(Alerts { webhook_url: None, cooldown_s: 300, ..Default::default() }, rx, stop_rx).await;
    let shown = lines.visible();
    let want: Vec<_> = rows.iter().filter_map(|(_, w)| *w).collect();
    assert_eq!(shown.len(), want.len(), "{shown:?}");
    for (line, key) in shown.iter().zip(want) {
        assert!(line.contains(&format!("key={key} ")) && line.contains("alert delivery failed"), "want {key}: {line}");
    }
}
