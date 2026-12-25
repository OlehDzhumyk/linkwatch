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
    /// A signal about one device of a source; `path` is its object path. `codes` has at least one entry: one
    /// property change of wpa_supplicant can hold two.
    Device { source: ManagerSource, path: String, codes: Vec<Code> },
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
    /// wpa_supplicant `AuthStatusCode`, `AssocStatusCode` and `RoamTime` (ms) of one message; at least one is there,
    /// and none is 0.
    ConnectStatus { auth: Option<u16>, assoc: Option<u16>, roam_ms: Option<u32> },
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
            let codes = vec![Code::DeviceState { new, old, reason }];
            Some(Signal::Device { source: ManagerSource::NetworkManager, path, codes })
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
    let (source, codes) = match iface.as_str() {
        WPA_IFACE => (ManagerSource::WpaSupplicant, wpa_codes(take)),
        IWD_STATION => (ManagerSource::Iwd, vec![Code::Station(state(take("State")?)?)]),
        NETWORKD_LINK => (ManagerSource::Networkd, vec![Code::Link(state(take("OperationalState")?)?)]),
        _ => return None,
    };
    (!codes.is_empty()).then_some(Signal::Device { source, path, codes })
}

/// The codes of one property change of a wpa_supplicant interface. wpa_supplicant 2.10 (`wpas_dbus_interface_properties`
/// in `dbus/dbus_new.c`, the getters in `dbus/dbus_new_handlers.c`) gives:
/// - `DisconnectReason`, type `i`: the IEEE 802.11 reason; negative when this host ended the link.
/// - `AuthStatusCode`, `AssocStatusCode`, type `i`: an IEEE 802.11 status code (`u16` inside). `events.c` sends the
///   first at each authentication answer, also with 0 (success), and the second only at a refused association. Each
///   signal is an answer, so the same code two times is two answers.
/// - `RoamTime`, type `u`: milliseconds, sent only when a roam ended well (`wpa_supplicant_set_state`).
///
/// A 0 is "no disconnect", "success" or "no roam", so it gives no code.
fn wpa_codes(mut take: impl FnMut(&str) -> Option<OwnedVariant>) -> Vec<Code> {
    let mut int = |key: &str| i32::try_from(take(key)?).ok().filter(|v| *v != 0);
    let disconnect = int("DisconnectReason").map(Code::Disconnect);
    let mut status = |key: &str| u16::try_from(int(key)?).ok();
    let (auth, assoc) = (status("AuthStatusCode"), status("AssocStatusCode"));
    let roam_ms = take("RoamTime").and_then(|v| u32::try_from(v).ok()).filter(|ms| *ms != 0);
    let connect = (auth.is_some() || assoc.is_some() || roam_ms.is_some()).then_some(Code::ConnectStatus { auth, assoc, roam_ms });
    disconnect.into_iter().chain(connect).collect()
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
