//! Task 0598 (0220 r1 f2): the carrier rule of `driver_reset_soft` against the events between two
//! station polls.

use super::*;
use crate::fs_network_facts::ctx_on;

fn disconnect(iface: &str, by_ap: bool) -> EventKind {
    let by_ap = Some(by_ap);
    EventKind::WifiDisconnect { iface: iface.into(), bssid: None, reason_code: Some(3), reason: None, by_ap, timed_out: false }
}

fn link(iface: &str, up: bool) -> EventKind {
    let state = |on| LinkState { present: true, up: on, carrier: on, ..Default::default() };
    EventKind::LinkChange { iface: iface.into(), from: state(!up), to: state(up) }
}

/// A read of `wlo1` with one access point, connected for `connected_s`.
fn read(carrier_changes: u64, connected_s: u32) -> IfaceRead {
    let bssid = Some("02:00:00:00:00:01".into());
    IfaceRead { ifindex: Some(3), carrier_changes: Some(carrier_changes), rx_packets: Some(900), bssid, connected_s: Some(connected_s) }
}

/// Two polls: the carrier changed and the connected time went from 600 s to 3 s. `ev` is in the
/// live state, `after_ms` after the first poll. Returns whether the second poll gives the sign.
async fn soft_sign_with(ev: Option<(EventKind, i64)>) -> bool {
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), &["wlo1"], Config::default()).await;
    let mut poll = WifiPoll::new(&ctx.cfg.intervals);
    let first = chrono::Utc::now() - chrono::Duration::seconds(1);
    assert_eq!(poll.soft_reset(&ctx, "wlo1", read(4, 600)), None, "the first poll");
    poll.last_poll.insert("wlo1".into(), first);
    if let Some((ev, after_ms)) = ev {
        let ts = first + chrono::Duration::milliseconds(after_ms);
        let rec = Record::Event(ev);
        ctx.live.update(|s| s.events.push_back(Envelope { v: 1, run: "r".into(), seq: 0, ts, mono_ns: 0, rec }));
    }
    let sign = poll.soft_reset(&ctx, "wlo1", read(6, 3));
    matches!(sign, Some(EventKind::HostAlert { alert: HostAlertKind::DriverResetSoft, .. }))
}

#[tokio::test]
async fn a_disconnect_or_a_link_down_between_two_polls_is_a_reconnect_and_no_soft_reset() {
    let rows = [
        ("no event", None, true),
        ("this host disconnected, between the polls", Some((disconnect("wlo1", false), 0)), false),
        ("this host disconnected, before the first poll", Some((disconnect("wlo1", false), -1)), true),
        ("the access point disconnected, 5 s before the first poll", Some((disconnect("wlo1", true), -5000)), false),
        ("another interface disconnected", Some((disconnect("wlx9", false), 0)), true),
        ("the link went down between the polls", Some((link("wlo1", false), 0)), false),
        ("the link went down before the first poll", Some((link("wlo1", false), -1)), true),
        ("the link only came up", Some((link("wlo1", true), 0)), true),
        ("the link of another interface went down", Some((link("eth0", false), 0)), true),
    ];
    for (case, ev, want) in rows {
        assert_eq!(soft_sign_with(ev).await, want, "{case}");
    }
}
