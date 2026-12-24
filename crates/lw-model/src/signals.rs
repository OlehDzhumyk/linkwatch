//! Which signals the platform of a session gives (ADR 0024, docs/design/platform-signals.md): the
//! field `SessionMeta::signals` and the payload of `EventKind::Signals`.
//!
//! A signal that nobody reads must read as "unknown", never as "it did not happen". So a signal is
//! given only when the set says so: a signal in neither list, or in both, is missing. A session with
//! no set has the full Linux set ([`SessionMeta::missing_signal`]).
//!
//! The set holds codes only, no text: a name or a reason that this version does not know is
//! dropped or reads as `other` (docs/CONTRACTS.md, "Session format").
//!
//! [`SessionMeta::missing_signal`]: crate::SessionMeta::missing_signal

use serde::de::value::{Error as NameError, StrDeserializer};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The operating system of the measuring host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Linux,
    Macos,
    Windows,
    /// A platform this version does not know (for example from a newer version).
    #[default]
    #[serde(other)]
    Other,
}

/// One signal that a platform can give. The table of the design document (section 2) says who reads
/// it. The names are stored: never rename one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    // The host: these clear or blame the observer.
    Suspend,
    DriverReset,
    Throttling,
    LowMemory,
    PowerSave,
    /// A Wi-Fi scan of another program.
    ScanExternal,
    ClockJump,
    ClockSync,
    /// The own load of the host.
    Traffic,
    Cpu,
    Temperature,
    // The path and the Wi-Fi: these show where the network failed.
    /// Present, up, carrier, address and gateway of an interface.
    Link,
    /// A carrier loss at its own time.
    LinkEvents,
    WifiSignal,
    WifiChannel,
    /// SSID and BSSID.
    WifiId,
    WifiBusy,
    WifiRetries,
    WifiBeaconLoss,
    /// Who ended the Wi-Fi link.
    WifiDisconnect,
    GatewayMac,
    Lease,
    Resolvers,
    IspHop,
    /// The IPv6 part of a link.
    Ipv6,
    /// The delay of the host in an echo probe (`ProbeResult.host_ms`, task 0641). A Linux session of an
    /// older version has no set and no value: a reader also asks the field.
    ProbeHostDelay,
    /// The `TCP_INFO` of our own connections (`SpeedResult.tcp`, and `host_ms` of the TCP probe, task
    /// 0642). As `ProbeHostDelay`: a reader also asks the field.
    TcpInfo,
}

impl Signal {
    /// Every signal that this version knows.
    pub const ALL: [Signal; 27] = [
        Signal::Suspend,
        Signal::DriverReset,
        Signal::Throttling,
        Signal::LowMemory,
        Signal::PowerSave,
        Signal::ScanExternal,
        Signal::ClockJump,
        Signal::ClockSync,
        Signal::Traffic,
        Signal::Cpu,
        Signal::Temperature,
        Signal::Link,
        Signal::LinkEvents,
        Signal::WifiSignal,
        Signal::WifiChannel,
        Signal::WifiId,
        Signal::WifiBusy,
        Signal::WifiRetries,
        Signal::WifiBeaconLoss,
        Signal::WifiDisconnect,
        Signal::GatewayMac,
        Signal::Lease,
        Signal::Resolvers,
        Signal::IspHop,
        Signal::Ipv6,
        Signal::ProbeHostDelay,
        Signal::TcpInfo,
    ];

    /// The signal of a stored name; `None` for a name that this version does not know.
    fn from_name(name: &str) -> Option<Self> {
        Self::deserialize(StrDeserializer::<NameError>::new(name)).ok()
    }
}

/// Why a signal is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SignalMissing {
    /// The operating system has no source for it.
    Platform,
    /// This version of linkwatch does not read it.
    NotBuilt,
    /// The operating system refused the read.
    Permission,
    /// The host has no such part (for example no Wi-Fi).
    NoDevice,
    /// The set does not say it, or a reason this version does not know.
    #[serde(other)]
    Other,
}

/// The signals of one run on one platform. Ask [`SignalSet::why_missing`]; the two lists alone do not
/// answer for a signal in neither of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SignalSet {
    #[serde(default)]
    pub platform: Platform,
    #[serde(default, deserialize_with = "known_names")]
    pub given: BTreeSet<Signal>,
    /// The signals that are missing, with the reason. A signal in neither list is missing too.
    #[serde(default, deserialize_with = "known_reasons")]
    pub missing: BTreeMap<Signal, SignalMissing>,
}

impl SignalSet {
    /// Why `signal` is missing; `None`: the platform gives it. A signal in both lists is missing, and
    /// so is a signal in neither list (reason `other`).
    pub fn why_missing(&self, signal: Signal) -> Option<SignalMissing> {
        match self.missing.get(&signal) {
            Some(why) => Some(*why),
            None if self.given.contains(&signal) => None,
            None => Some(SignalMissing::Other),
        }
    }
}

/// A list of signal names without the names that this version does not know.
fn known_names<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeSet<Signal>, D::Error> {
    let names = Vec::<String>::deserialize(d)?;
    Ok(names.iter().filter_map(|n| Signal::from_name(n)).collect())
}

/// The reasons by signal, without the names that this version does not know.
fn known_reasons<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<Signal, SignalMissing>, D::Error> {
    let reasons = BTreeMap::<String, SignalMissing>::deserialize(d)?;
    Ok(reasons.into_iter().filter_map(|(n, why)| Some((Signal::from_name(&n)?, why))).collect())
}

#[cfg(test)]
#[path = "signals_tests.rs"]
mod tests;
