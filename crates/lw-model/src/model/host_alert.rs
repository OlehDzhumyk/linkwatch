//! Names of host alerts, and the interface of an alert.

use super::HostAlertKind;

impl HostAlertKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HighCpu => "high_cpu",
            Self::LowMemory => "low_memory",
            Self::DriverReset => "driver_reset",
            Self::WifiPowerSave => "wifi_power_save",
            Self::Undervoltage => "undervoltage",
            Self::ThermalThrottle => "thermal_throttle",
            Self::ClockUnsynced => "clock_unsynced",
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
