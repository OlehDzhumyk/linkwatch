use super::*;
use std::collections::HashMap;
use zbus::Variant;

const NM_PATH: &str = "/org/freedesktop/NetworkManager/Devices/3";

/// The `Device.StateChanged` signal that NetworkManager sends: the same header fields and body
/// (`uuu`) as on the bus. Built, not parsed from bytes: `Message::from_bytes` is `unsafe`.
pub(crate) fn nm_state(path: &str, new: u32, old: u32, reason: u32) -> Message {
    Message::signal(path, NM_DEVICE, "StateChanged").build(&(new, old, reason)).unwrap()
}

fn changed(path: &str, iface: &str, props: HashMap<&str, Variant<'_>>) -> Message {
    let invalidated: Vec<String> = Vec::new();
    Message::signal(path, PROPERTIES, "PropertiesChanged").build(&(iface, props, invalidated)).unwrap()
}

#[test]
fn a_device_state_change_of_network_manager_gives_its_three_codes() {
    let code = Code::DeviceState { new: 30, old: 100, reason: 38 };
    let want = Signal::Device { source: ManagerSource::NetworkManager, path: NM_PATH.into(), code };
    assert_eq!(parse(&nm_state(NM_PATH, 30, 100, 38)), Some(want));
}

#[test]
fn a_wpa_supplicant_disconnect_gives_the_reason_and_other_properties_are_dropped() {
    let path = "/fi/w1/wpa_supplicant1/Interfaces/1";
    let props = HashMap::from([("DisconnectReason", Variant::from(-3i32)), ("CurrentBSS", Variant::from("x"))]);
    let want = Signal::Device { source: ManagerSource::WpaSupplicant, path: path.into(), code: Code::Disconnect(-3) };
    assert_eq!(parse(&changed(path, WPA_IFACE, props)), Some(want));
    let connected = HashMap::from([("DisconnectReason", Variant::from(0i32))]);
    assert_eq!(parse(&changed(path, WPA_IFACE, connected)), None, "0: no disconnect");
    let ssid_only = HashMap::from([("CurrentNetwork", Variant::from("/fi/w1/wpa_supplicant1/Interfaces/1/Networks/0"))]);
    assert_eq!(parse(&changed(path, WPA_IFACE, ssid_only)), None);
}

#[test]
fn an_iwd_station_state_and_a_networkd_link_state_are_codes() {
    let iwd = HashMap::from([("State", Variant::from("disconnected")), ("ConnectedNetwork", Variant::from("x"))]);
    let got = parse(&changed("/net/connman/iwd/0/4", IWD_STATION, iwd));
    let code = Code::Station(ManagerState::Disconnected);
    assert_eq!(got, Some(Signal::Device { source: ManagerSource::Iwd, path: "/net/connman/iwd/0/4".into(), code }));
    let link = "/org/freedesktop/network1/link/_32";
    let link_props = HashMap::from([("OperationalState", Variant::from("no-carrier")), ("AddressState", Variant::from("off"))]);
    let code = Code::Link(ManagerState::NoCarrier);
    assert_eq!(
        parse(&changed(link, NETWORKD_LINK, link_props)),
        Some(Signal::Device { source: ManagerSource::Networkd, path: link.into(), code })
    );
    let unknown = HashMap::from([("OperationalState", Variant::from("a name with my network in it"))]);
    let got = parse(&changed(link, NETWORKD_LINK, unknown));
    assert!(matches!(got, Some(Signal::Device { code: Code::Link(ManagerState::Other), .. })), "no free text: {got:?}");
}

#[test]
fn an_owner_change_of_a_source_name_is_up_or_down_and_other_names_are_dropped() {
    let owner = |name: &str, new: &str| {
        let m = Message::signal("/org/freedesktop/DBus", BUS, "NameOwnerChanged").build(&(name, ":1.5", new)).unwrap();
        parse(&m)
    };
    assert_eq!(owner(NM, ""), Some(Signal::Owner { source: ManagerSource::NetworkManager, up: false }));
    assert_eq!(owner(NETWORKD, ":1.9"), Some(Signal::Owner { source: ManagerSource::Networkd, up: true }));
    assert_eq!(owner("org.example.Other", ":1.9"), None);
}

#[test]
fn a_signal_of_another_interface_or_with_another_body_is_dropped() {
    let other = Message::signal(NM_PATH, NM_DEVICE, "StateChanged").build(&("text",)).unwrap();
    assert_eq!(parse(&other), None, "a wrong body is no event, not a panic");
    let other = Message::signal(NM_PATH, "org.freedesktop.NetworkManager", "StateChanged").build(&(70u32,)).unwrap();
    assert_eq!(parse(&other), None);
}

#[test]
fn a_networkd_link_path_gives_its_interface_index() {
    assert_eq!(networkd_index("/org/freedesktop/network1/link/_32"), Some(2));
    assert_eq!(networkd_index("/org/freedesktop/network1/link/_312"), Some(12));
    assert_eq!(networkd_index("/org/freedesktop/network1/link/_3"), None);
    assert_eq!(networkd_index("/org/freedesktop/NetworkManager/Devices/2"), None);
}
