//! The observer sentinels of the run (task 0424): the payload of `EventKind::Uevent` and the parts
//! of `HostCounters` about the measuring host's radios, power, bus and tunnels.
//!
//! Only driver names and interface names are stored: no serial number, vendor or product string,
//! device path, radio or power supply name, MAC or address.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UeventAction {
    Add,
    Remove,
    Bind,
    Unbind,
    /// Events are missing here: the kernel dropped them, or they were over the rate bound.
    Gap,
    /// The listener could not start: these events are unknown, not absent.
    NotSeen,
    /// An action this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UeventSubsystem {
    Usb,
    Net,
    #[serde(other)]
    Other,
}

/// A kernel device event of a USB device or a network interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct UeventEvent {
    pub action: UeventAction,
    /// None: the entry is about the listener (`gap`, `not_seen`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subsystem: Option<UeventSubsystem>,
    /// Network events only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iface: Option<String>,
    /// The kernel driver, when the kernel names it or it was read before the removal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver: Option<String>,
    /// `gap`: events over the rate bound that were not stored. None: the kernel lost them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<u64>,
}

impl UeventEvent {
    /// An event with no other fact.
    pub fn new(action: UeventAction, subsystem: Option<UeventSubsystem>, iface: Option<&str>) -> Self {
        Self { action, subsystem, iface: iface.map(str::to_string), driver: None, lost: None }
    }
}

/// One radio switch of rfkill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct RfkillRadio {
    /// `wlan`, `bluetooth`, `wwan` and so on, as the kernel names it.
    pub kind: String,
    /// Blocked by software. None: not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<bool>,
    /// Blocked by a switch or the firmware.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard: Option<bool>,
}

/// One power supply of the host. Batteries of peripherals (mouse, headset) are not listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct PowerSupply {
    /// `Mains`, `Battery`, `USB` and so on.
    pub kind: String,
    /// None: this kind of supply has no `online` value (a battery).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online: Option<bool>,
    /// `Charging`, `Discharging`, `Full` and so on. None: a supply without a status.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

/// New PCIe bus errors of the card of one monitored interface since the read before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct PcieErrors {
    pub iface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correctable: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonfatal: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fatal: Option<u64>,
}
