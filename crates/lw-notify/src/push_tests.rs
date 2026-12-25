//! What a push shows (task 0459): no SSID, no MAC, no IPv6 of the home, a bounded `Title` header.
//! The tests call `build_http_request`, the one place where every alert passes. Fixture values only.

use crate::config::parse_webhook_url;
use crate::on::{AlertMsg, build_http_request};

fn push(title: &str, body: &str) -> (Option<String>, String) {
    let target = parse_webhook_url("https://ntfy.example.com/alerts").unwrap();
    let msg = AlertMsg { key: "k".into(), title: title.into(), body: body.into(), urgent: false };
    let raw = String::from_utf8(build_http_request(&target, Some("tok-secret-123"), &msg)).unwrap();
    let (head, sent) = raw.split_once("\r\n\r\n").unwrap();
    let header = head.split("\r\n").find_map(|l| l.strip_prefix("Title: ")).map(String::from);
    (header, sent.to_string())
}

fn b64_value(c: u8) -> u32 {
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().position(|&x| x == c).expect("base64 char") as u32
}

/// The text of a `Title` header: RFC 2047 words are decoded, an ASCII header stays as it is.
fn title_text(header: &str) -> String {
    let mut out = String::new();
    for word in header.split(' ') {
        let Some(b64) = word.strip_prefix("=?UTF-8?B?").and_then(|w| w.strip_suffix("?=")) else {
            return header.to_string();
        };
        let (mut bytes, mut acc, mut bits) = (Vec::new(), 0u32, 0u32);
        for &c in b64.as_bytes().iter().filter(|&&c| c != b'=') {
            acc = acc << 6 | b64_value(c);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                bytes.push((acc >> bits) as u8);
                acc &= (1 << bits) - 1;
            }
        }
        out.push_str(&String::from_utf8(bytes).expect("a word holds whole characters"));
    }
    out
}

#[test]
fn the_evil_twin_push_names_the_role_not_the_ssid() {
    let ssid = "PlaceholderNet-7";
    let detail = format!("[wlo1] unknown BSSID 02:00:00:00:00:09 (ch Some(6), Some(-40.0) dBm) advertising our SSID {ssid:?}");
    let (_, body) = push("linkwatch security alert: evil_twin (medium)", &detail);
    assert_eq!(body, "[wlo1] unknown BSSID <mac> (ch Some(6), Some(-40.0) dBm) advertising our network");
    // An SSID with a quote, a backslash, a space, or the shape of a MAC or of an address.
    for ssid in ["Say \"hi\" \\ home", "02:00:00:00:00:01", "192.168.1.1", "fe80::1", "a b"] {
        let detail = format!("unknown BSSID 02:00:00:00:00:09 advertising our SSID {ssid:?}, ch 6");
        let (_, body) = push("t", &detail);
        assert_eq!(body, "unknown BSSID <mac> advertising our network, ch 6", "{ssid:?}");
    }
    // A quote that never ends hides the rest, never the SSID.
    assert_eq!(push("t", "advertising our SSID \"Place").1, "advertising our network");
}

/// The rows of each address form are the table of `lw_model::mask_text` (task 0492); this one pins
/// that the body passes the push audience with the prefixes of the host.
#[test]
fn a_push_body_has_no_non_public_address() {
    assert_eq!(
        push("t", "gateway fe80::1%wlan0 via 10.0.0.1, DNS 2001:4860:4860::8888").1,
        "gateway <private address> via <private address>, DNS 2001:4860:4860::8888"
    );
}

/// Task 0700: the push of a group MAC still tells what happened and what can cause it.
#[test]
fn the_push_of_a_group_mac_keeps_its_cause() {
    let &(_, title, body) = ALERTS.iter().find(|(key, ..)| *key == "security:gateway_group_mac").unwrap();
    assert_eq!(
        push(title, body).1,
        "[eth0] gateway <private address> answered ARP with the multicast MAC <mac>, which names no device (a load balancer in multicast mode can cause this)"
    );
}

#[test]
fn a_long_non_ascii_title_stays_under_one_bound_in_header_bytes() {
    let uk = "Збій".repeat(50);
    assert_eq!(uk.chars().count(), 200);
    for title in [uk, "🔴".repeat(200), "x".repeat(400), format!("{}ä", "y".repeat(300))] {
        let (header, _) = push(&title, "body");
        let header = header.expect("a long title has a header");
        assert!(header.len() <= 256, "{} header bytes for {} chars", header.len(), title.chars().count());
        assert!(header.is_ascii(), "{header}");
        let shown = title_text(&header);
        assert!(!shown.is_empty() && title.starts_with(&shown), "a cut keeps a prefix of whole characters: {shown}");
    }
}

/// (key, title, body) of every kind of alert the daemon sends: the detectors of `lw-security`
/// (high and low), the outage and recovery alerts, the advisor alerts. Details hold what the
/// detectors write, with fixture addresses.
const ALERTS: &[(&str, &str, &str)] = &[
    (
        "security:gateway_mac_change",
        "linkwatch security alert: gateway_mac_change (high)",
        "[eth0] gateway 192.0.2.1 MAC changed from 02:00:00:aa:bb:01 to 02:00:00:aa:bb:02",
    ),
    (
        "security:gateway_mac_change",
        "linkwatch security alert: gateway_mac_change (high)",
        "[wlo1] gateway 10.0.0.1 has different MACs across interfaces: eth0=02:00:00:00:00:01 vs wlo1=02:00:00:00:00:02",
    ),
    (
        "security:gateway_group_mac",
        "linkwatch security alert: gateway_group_mac (medium)",
        "[eth0] gateway 192.168.1.1 answered ARP with the multicast MAC 03:bf:00:00:00:01, which names no device (a load balancer in multicast mode can cause this)",
    ),
    (
        "security:rogue_gateway",
        "linkwatch security alert: rogue_gateway (high)",
        "[wlo1] default gateway changed from 192.168.1.1 to 172.16.0.7",
    ),
    (
        "security:rogue_gateway",
        "linkwatch security alert: rogue_gateway (high)",
        "[wlo1] DHCP server changed from 192.168.1.1 to fd12:3456::7",
    ),
    (
        "security:evil_twin",
        "linkwatch security alert: evil_twin (medium)",
        "[wlo1] unknown BSSID 02:aa:bb:cc:dd:ee (ch Some(6), Some(-42.0) dBm) advertising our SSID \"PlaceholderNet-7\"",
    ),
    (
        "security:dns_mismatch",
        "linkwatch security alert: dns_mismatch (high)",
        "[wlo1] DNS 192.168.1.1 returned non-public IP 100.64.0.1 for example.com",
    ),
    (
        "security:dns_mismatch",
        "linkwatch security alert: dns_mismatch (low)",
        "[eth0] DNS servers 192.168.1.1 and 8.8.8.8 persistently return disjoint IP prefixes for example.com (could be CDN geo-DNS)",
    ),
    ("outage:isp_hop", "ISP hop unreachable", "ISP hop unreachable for 60s on wlo1 and eth0. The router is not excluded."),
    ("outage:isp_hop:host_stalled", "Збій на вимірювальному хості", "Хост запізнився. Це не мережа. gateway fe80::0211:22ff:fe33:4455"),
    ("outage:recovery", "linkwatch: network is back", "The paths are healthy again after 90s."),
    ("advisor:wifi_power_save:wlo1", "linkwatch: wifi_power_save", "Wi-Fi power save is on for wlo1; gateway 192.168.1.1 answered late"),
    ("advisor:clock_unsynced:-", "linkwatch: clock_unsynced", "The clock is not synchronised."),
    ("advisor:wifi_power_save:cleared:12", "linkwatch: wifi_power_save cleared", "wifi_power_save cleared on wlo1"),
];

#[test]
fn no_alert_kind_shows_a_token_a_mac_a_lan_address_or_the_ssid() {
    let forbidden = [
        "tok-secret-123",
        "PlaceholderNet-7",
        "02:00:00:aa:bb",
        "02:00:00:00:00:0",
        "02:aa:bb:cc:dd:ee",
        "03:bf:",
        "fe80::",
        "fd12:3456",
        "192.168.",
        "192.0.2.",
        "10.0.0.1",
        "172.16.0.",
        "100.64.",
    ];
    for &(key, title, body) in ALERTS {
        let (header, sent) = push(title, body);
        let shown = format!("{}\n{sent}", title_text(&header.unwrap_or_default()));
        for bad in forbidden {
            assert!(!shown.contains(bad), "{key}: {bad} in {shown}");
        }
    }
    // The token stays in its header only, and the title stays readable.
    let (header, sent) = push("linkwatch security alert: evil_twin (medium)", "body");
    assert_eq!(header.as_deref(), Some("linkwatch security alert: evil_twin (medium)"));
    assert_eq!(sent, "body");
}

#[test]
fn a_push_shows_only_a_global_ipv4_address() {
    // Task 0486 Reject 3: the push reads the one scope rule (`lw_model::Ipv4Scope`).
    for ip in [
        "224.0.0.1",
        "198.18.0.1",
        "240.0.0.1",
        "0.1.2.3",
        "192.0.0.8",
        "255.255.255.255",
        "192.0.2.1",
        "198.51.100.1",
        "203.0.113.1",
        "239.255.255.250",
    ] {
        let (header, body) = push(&format!("peer {ip} lost"), &format!("peer {ip} lost"));
        assert_eq!(header.as_deref(), Some("peer <private address> lost"), "{ip}");
        assert_eq!(body, "peer <private address> lost", "{ip}");
    }
    assert_eq!(push("t", "peer 8.8.8.8 up").1, "peer 8.8.8.8 up");
}

#[test]
fn a_push_names_a_mac_form_interface_by_its_alias() {
    // Task 0486 Reject 4: a name made from a MAC leaves the host as its kind only (`lw_model::iface_alias`).
    // (title or body, what the push shows)
    let rows = [
        ("ISP hop unreachable on wlx00c0ca123456", "ISP hop unreachable on wifi-usb"),
        ("[enx00e04c680001] gateway lost", "[eth-usb] gateway lost"),
        ("wwx0a1b2c3d4e5f: down", "wwan-usb: down"),
        ("power save on wlxA0B1C2D3E4F5; wlan0 fine", "power save on wifi-usb; wlan0 fine"),
        // Other names stay, also one that only looks like hex.
        ("wlan0 wlan0abc eth0 wlo1 enp0s31f6", "wlan0 wlan0abc eth0 wlo1 enp0s31f6"),
        ("wlx00c0ca12345 wlx00c0ca1234567 xwlx00c0ca123456", "wlx00c0ca12345 wlx00c0ca1234567 xwlx00c0ca123456"),
    ];
    for (text, shown) in rows {
        let (header, body) = push(text, text);
        assert_eq!((title_text(&header.unwrap_or_default()), body), (shown.to_string(), shown.to_string()), "{text}");
    }
}
