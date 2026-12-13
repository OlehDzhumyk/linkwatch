//! Host alerts: their kind, their cause, and the interface of an alert.

use super::EventKind;
use serde::{Deserialize, Serialize};

/// Kind of an observer (host) alert. The JSON strings are the same as in old session files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HostAlertKind {
    HighCpu,
    LowMemory,
    DriverReset,
    WifiPowerSave,
    Undervoltage,
    ThermalThrottle,
    /// The clock lost NTP synchronization during the run.
    ClockUnsynced,
    /// A Wi-Fi driver or firmware restart with the same network interface, from weak signals
    /// (task 0220): the carrier changed and the station connected time went back to near 0 with
    /// the same BSSID, or the received packet counter went back. A weak sign, never proof.
    DriverResetSoft,
    /// The host went from mains power to its battery (task 0219).
    AcPowerLost,
    /// The host is on mains power again.
    AcPowerBack,
    /// A VPN or tunnel interface came up.
    VpnUp,
    /// The VPN or tunnel interface is gone.
    VpnDown,
    /// Any alert name this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// What the sensor saw when it sent a `driver_reset` alert (task 0334: an optional
/// stored field, added only). Old session files have no cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HostAlertCause {
    /// The interface went away in this tick: the alert has the exact time of the reset.
    Gone,
    /// The interface came back with a new kernel index in one tick: the reset was at some time
    /// in the tick, or before it if the sensor missed the gap.
    IndexChange,
    /// A cause this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

impl EventKind {
    /// A host alert without a cause. Callers that know the cause set `cause` themselves.
    pub fn host_alert(alert: HostAlertKind, detail: impl Into<String>, iface: Option<&str>) -> Self {
        Self::HostAlert { alert, detail: detail.into(), iface: iface.map(str::to_string), cause: None }
    }
}

impl HostAlertKind {
    /// Does an alert of this kind count in the canary health mark and in `network_caused`? The one
    /// place of this rule. The four host-state kinds of task 0219 part a (power source, VPN) are a
    /// record only: a tunnel that drops with the line, or a plug-in, must not hide an outage. Part b
    /// decides what they mean. The weak `DriverResetSoft` (task 0220) is the same: an AP reboot
    /// gives it at the end of a real outage, so it must not mark the canary not healthy. The strong
    /// `DriverReset` counts. An unknown future kind counts, as every alert did before.
    pub const fn affects_canary(self) -> bool {
        !matches!(self, Self::DriverResetSoft | Self::AcPowerLost | Self::AcPowerBack | Self::VpnUp | Self::VpnDown)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::HighCpu => "high_cpu",
            Self::LowMemory => "low_memory",
            Self::DriverReset => "driver_reset",
            Self::WifiPowerSave => "wifi_power_save",
            Self::Undervoltage => "undervoltage",
            Self::ThermalThrottle => "thermal_throttle",
            Self::ClockUnsynced => "clock_unsynced",
            Self::DriverResetSoft => "driver_reset_soft",
            Self::AcPowerLost => "ac_power_lost",
            Self::AcPowerBack => "ac_power_back",
            Self::VpnUp => "vpn_up",
            Self::VpnDown => "vpn_down",
            Self::Other => "other",
        }
    }
}

/// The interface of a host alert. Uses the typed `iface`. For old records without it,
/// this is the one place that reads the `"<iface>: ..."` prefix of `detail`.
pub fn host_alert_iface<'a>(iface: Option<&'a str>, detail: &'a str) -> Option<&'a str> {
    iface.or_else(|| {
        let end = detail.find([':', ' '])?;
        (end > 0).then(|| &detail[..end])
    })
}
