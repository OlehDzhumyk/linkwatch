//! A template hit of the systemd journal (task 0423): the payload of `EventKind::LogFact`.
//!
//! Redaction at write time: a fact holds a template id and typed fields only. No message text, no
//! SSID, BSSID, connection name, host name, process name or address is stored. An interface name
//! is stored only for a monitored interface.

use super::IfaceRole;
use serde::{Deserialize, Serialize};

/// Which fixed template matched the journal entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LogTemplate {
    /// The kernel: a Wi-Fi firmware crashed and the driver restarts it (same `ifindex`).
    FirmwareRestart,
    /// The kernel: a USB device went away.
    UsbDisconnect,
    /// The kernel: the USB core reset a device.
    UsbReset,
    /// The kernel: the transmit queue of an interface timed out (`NETDEV WATCHDOG`).
    TxTimeout,
    /// The kernel: the OOM killer killed a process.
    OomKill,
    /// A Wi-Fi supplicant: the station disconnected, with the IEEE 802.11 reason code.
    SupplicantDisconnect,
    /// A DHCP client: no lease came, or a lease ran out.
    DhcpFailure,
    /// The reader could not start: these facts are unknown, not absent. `why` gives the reason.
    NotSeen,
    /// The reader stopped on an error and started again at the tail: facts can be missing here.
    Gap,
    /// A template this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// Why the journal was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LogNotSeen {
    /// No read permission: the evidence level `diagnose` (group `systemd-journal`) is not set.
    Permission,
    /// No journal directory or file.
    Missing,
    /// This system has no systemd journal.
    NotLinux,
    #[serde(other)]
    Other,
}

/// One template hit, or a state of the reader (`not_seen`, `gap`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LogFact {
    pub template: LogTemplate,
    /// The time of the journal entry. The envelope `ts` is the time the reader read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<chrono::DateTime<chrono::Utc>>,
    /// The kernel driver of the device, when the entry or the interface names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver: Option<String>,
    /// The monitored interface the entry is about. None: not monitored, or not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<IfaceRole>,
    /// `supplicant_disconnect`: the IEEE 802.11 reason code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<u16>,
    /// `not_seen` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<LogNotSeen>,
}

impl LogFact {
    /// A fact with no other field.
    pub fn new(template: LogTemplate) -> Self {
        Self { template, at: None, driver: None, iface: None, role: None, reason_code: None, why: None }
    }

    /// The `not_seen` entry of a journal that could not be read.
    pub fn not_seen(why: LogNotSeen) -> Self {
        Self { why: Some(why), ..Self::new(LogTemplate::NotSeen) }
    }
}
