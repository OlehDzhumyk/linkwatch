//! The form rule and the alias rule of free text and of JSON.

/// Task 0491: the form rule of free text. The rows of each form are the table of
/// `lw_model::mask_text` (task 0492); this one pins that the guest view reads the guest audience.
#[test]
fn the_form_rule_hides_addresses_macs_and_ssids() {
    let raw = "gw 192.0.2.1 mac:02:aa:bb:cc:dd:ee on wlo1 at 10:00:05 ssid=Flat";
    assert_eq!(crate::api::guest_view::scrub_text(raw), "gw [hidden] mac:[hidden] on wlo1 at 10:00:05 ssid=[hidden]");
}

/// Task 0491: a JSON value gets the form rule on every string, and an object key that is an
/// address goes with its value.
#[test]
fn the_form_rule_reaches_every_string_and_drops_address_keys() {
    let mut v = serde_json::json!({ "isp_hop": "203.0.113.1", "n": 3, "list": [{ "t": "dns 9.9.9.9" }], "203.0.113.9": { "q": 1 } });
    crate::api::guest_view::scrub_value(&mut v);
    assert_eq!(v, serde_json::json!({ "isp_hop": "[hidden]", "n": 3, "list": [{ "t": "dns [hidden]" }] }));
}

/// Task 0527 (review 0518 r1 f1): a key made from a MAC-form interface name stays under its alias;
/// a key that holds private data goes, also when an interface name stands in it; a plain name
/// stays; a name in a string value and in a key gets the same alias.
#[test]
fn the_form_rule_renames_a_mac_form_key_and_drops_a_private_one() {
    let mut v = serde_json::json!({
        "wlx00c0ca123456": { "iface": "wlx00c0ca123456 lost link" },
        "wlo1": 1,
        "eth0": 2,
        "enx00e04c680001 02:aa:bb:cc:dd:ee": 3,
        "203.0.113.9": 4,
    });
    crate::api::guest_view::scrub_value(&mut v);
    assert_eq!(v, serde_json::json!({ "wifi-usb": { "iface": "wifi-usb lost link" }, "wlo1": 1, "eth0": 2 }));
}

/// Task 0527: the alias rule of the live routes changes a MAC-form name and nothing else: the
/// subnet and the other private-looking values of the status stay (the form rule is not used there).
#[test]
fn the_alias_rule_changes_only_mac_form_names_in_keys_and_strings() {
    let mut v = serde_json::json!({
        "ifaces": { "wlx00c0ca123456": { "name": "wlx00c0ca123456", "n": 3 }, "wlo1": { "name": "wlo1" } },
        "network": { "subnet": "10.77.0.0/24" },
        "list": ["enx00e04c680001", "wwx0a1b2c3d4e5f: down", "wlx00c0ca1234567"],
    });
    crate::api::guest_view::alias_names(&mut v);
    let want = serde_json::json!({
        "ifaces": { "wifi-usb": { "name": "wifi-usb", "n": 3 }, "wlo1": { "name": "wlo1" } },
        "network": { "subnet": "10.77.0.0/24" },
        "list": ["eth-usb", "wwan-usb: down", "wlx00c0ca1234567"],
    });
    assert_eq!(v, want);
}
