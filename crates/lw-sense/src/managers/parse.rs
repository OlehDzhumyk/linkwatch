//! One D-Bus signal of a network manager to codes (task 0426). Pure: no bus, no clock.
//!
//! The object path is kept only in memory, to find the interface of the device; it is never in a
//! `ManagerEvent`. Property values other than the few codes below (an SSID, a BSSID, an address)
//! are read and dropped.

use crate::model::{ManagerSource, ManagerState};
use std::collections::HashMap;
use zbus::message::Type;
use zbus::{Message, OwnedVariant};

/// The bus names of the sources, in the order of [`SOURCES`].
pub(super) const NM: &str = "org.freedesktop.NetworkManager";
pub(super) const WPA: &str = "fi.w1.wpa_supplicant1";
pub(super) const IWD: &str = "net.connman.iwd";
pub(super) const NETWORKD: &str = "org.freedesktop.network1";
pub(super) const NM_DEVICE: &str = "org.freedesktop.NetworkManager.Device";
pub(super) const WPA_IFACE: &str = "fi.w1.wpa_supplicant1.Interface";
pub(super) const IWD_STATION: &str = "net.connman.iwd.Station";
pub(super) const IWD_DEVICE: &str = "net.connman.iwd.Device";
pub(super) const NETWORKD_LINK: &str = "org.freedesktop.network1.Link";
pub(super) const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
pub(super) const BUS: &str = "org.freedesktop.DBus";

/// Each source and its bus name.
pub const SOURCES: [(ManagerSource, &str); 4] = [
    (ManagerSource::NetworkManager, NM),
    (ManagerSource::WpaSupplicant, WPA),
    (ManagerSource::Iwd, IWD),
    (ManagerSource::Networkd, NETWORKD),
];

/// What one signal says, before the device path is turned into an interface name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// A signal about one device of a source; `path` is its object path.
    Device { source: ManagerSource, path: String, code: Code },
    /// The bus name of a source got an owner (`up`) or lost it.
    Owner { source: ManagerSource, up: bool },
}

/// The codes of a device signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// NetworkManager `Device.StateChanged(new, old, reason)`.
    DeviceState { new: u32, old: u32, reason: u32 },
    /// wpa_supplicant `DisconnectReason` (not 0).
    Disconnect(i32),
    /// iwd `Station.State`.
    Station(ManagerState),
    /// systemd-networkd `Link.OperationalState`.
    Link(ManagerState),
}

/// The codes of `msg`. None: a signal that is not one of the sources, or a property change
/// without a code that is stored (for example a new signal level).
pub fn parse(msg: &Message) -> Option<Signal> {
    let h = msg.header();
    if h.message_type() != Type::Signal {
        return None;
    }
    let (path, iface, member) = (h.path()?.as_str().to_string(), h.interface()?.as_str(), h.member()?.as_str());
    match (iface, member) {
        (NM_DEVICE, "StateChanged") => {
            let (new, old, reason) = msg.body().deserialize::<(u32, u32, u32)>().ok()?;
            let code = Code::DeviceState { new, old, reason };
            Some(Signal::Device { source: ManagerSource::NetworkManager, path, code })
        }
        (PROPERTIES, "PropertiesChanged") => properties(msg, path),
        (BUS, "NameOwnerChanged") => {
            let (name, _old, new) = msg.body().deserialize::<(String, String, String)>().ok()?;
            let source = SOURCES.iter().find(|(_, n)| *n == name)?.0;
            Some(Signal::Owner { source, up: !new.is_empty() })
        }
        _ => None,
    }
}

type Changed = (String, HashMap<String, OwnedVariant>, Vec<String>);

/// `org.freedesktop.DBus.Properties.PropertiesChanged` of wpa_supplicant, iwd or networkd.
fn properties(msg: &Message, path: String) -> Option<Signal> {
    let (iface, mut changed, _) = msg.body().deserialize::<Changed>().ok()?;
    let mut take = |key: &str| changed.remove(key);
    let (source, code) = match iface.as_str() {
        WPA_IFACE => {
            let reason = i32::try_from(take("DisconnectReason")?).ok().filter(|r| *r != 0)?;
            (ManagerSource::WpaSupplicant, Code::Disconnect(reason))
        }
        IWD_STATION => (ManagerSource::Iwd, Code::Station(state(take("State")?)?)),
        NETWORKD_LINK => (ManagerSource::Networkd, Code::Link(state(take("OperationalState")?)?)),
        _ => return None,
    };
    Some(Signal::Device { source, path, code })
}

fn state(v: OwnedVariant) -> Option<ManagerState> {
    String::try_from(v).ok().map(|s| ManagerState::from_name(&s))
}

/// The interface index of a systemd-networkd link path (`.../link/_32` is index 2): the last
/// label is the index in decimal, each byte escaped as `_` and two hex digits (sd-bus).
pub fn networkd_index(path: &str) -> Option<u32> {
    let label = path.strip_prefix("/org/freedesktop/network1/link/")?;
    let mut out = String::new();
    let mut rest = label;
    while !rest.is_empty() {
        if let Some(hex) = rest.strip_prefix('_') {
            let byte = u8::from_str_radix(hex.get(..2)?, 16).ok()?;
            out.push(char::from(byte));
            rest = &hex[2..];
        } else {
            let c = rest.chars().next()?;
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out.parse().ok()
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
