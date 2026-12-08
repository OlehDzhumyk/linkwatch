//! One kernel uevent datagram: `action@devpath`, then `KEY=VALUE` parts, each ended by a NUL.

use crate::model::{UeventAction, UeventEvent, UeventSubsystem};

/// The USB or network event of `datagram`, with the keys that may be stored. Every other key
/// (vendor and product numbers, device path) is not read. None: another subsystem or action.
pub(super) fn parse(datagram: &[u8]) -> Option<UeventEvent> {
    let (mut action, mut subsystem, mut iface, mut driver) = (None, None, None, None);
    for part in datagram.split(|b| *b == 0) {
        let Some((key, value)) = std::str::from_utf8(part).ok().and_then(|p| p.split_once('=')) else { continue };
        match key {
            "ACTION" => action = action_of(value),
            "SUBSYSTEM" => subsystem = subsystem_of(value),
            "INTERFACE" => iface = Some(value),
            "DRIVER" => driver = Some(value.to_string()),
            _ => {}
        }
    }
    let (action, subsystem) = (action?, subsystem?);
    // For a USB device `INTERFACE` is its class triple, not a network interface.
    let iface = iface.filter(|_| subsystem == UeventSubsystem::Net);
    Some(UeventEvent { driver, ..UeventEvent::new(action, Some(subsystem), iface) })
}

fn action_of(value: &str) -> Option<UeventAction> {
    match value {
        "add" => Some(UeventAction::Add),
        "remove" => Some(UeventAction::Remove),
        "bind" => Some(UeventAction::Bind),
        "unbind" => Some(UeventAction::Unbind),
        _ => None,
    }
}

fn subsystem_of(value: &str) -> Option<UeventSubsystem> {
    match value {
        "usb" => Some(UeventSubsystem::Usb),
        "net" => Some(UeventSubsystem::Net),
        _ => None,
    }
}
