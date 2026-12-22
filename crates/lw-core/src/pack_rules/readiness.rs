//! How ready a pack is to send, and when a line ticket to the provider is wrong.

use super::{ClockSync, FaultRules, RuleFacts, limits};
use crate::analyze::Report;
use crate::compare::SessionRow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Low,
    Medium,
    High,
}

/// A reason to doubt the pack. The pack writes the code and the words.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Warning {
    NoSessions,
    NetworkMismatch,
    ShortRun {
        hours: f64,
    },
    WifiOnlyForIsp,
    PowerSave,
    ObserverPolluted,
    NtpUnsynced,
    /// The NTP state of a session is not known: no claim that its clock was wrong.
    NtpUnknown,
    MonitorGaps,
}

/// Who gets the pack instead of the provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipient {
    Landlord,
    Admin,
}

/// Why a line ticket to the provider is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Redirect {
    WifiOnly,
    LoadOnly,
    RogueDhcp,
}

impl Redirect {
    #[must_use]
    pub fn recipient(self) -> Recipient {
        match self {
            Self::WifiOnly => Recipient::Landlord,
            Self::LoadOnly | Self::RogueDhcp => Recipient::Admin,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Readiness {
    pub level: Level,
    /// In the order the pack lists them.
    pub warnings: Vec<Warning>,
    /// Set only for a pack to the provider.
    pub redirect: Option<Redirect>,
    /// The person must choose the recipient before a pack to the provider goes out: a local fault
    /// redirects it, or the measuring host was not clean (tasks 0279, 0376). Only for a pack to the
    /// provider; the UI reads this and holds no rule of its own.
    pub choose_recipient: bool,
}

/// The hours of `r` that count as observation time: its span, or 0 for a session with no
/// measured time (task 0369).
#[must_use]
pub fn measured_hours(r: &Report) -> f64 {
    if SessionRow::measures(r) { r.hours } else { 0.0 }
}

/// The readiness of a pack. `for_isp`: the pack goes to the internet provider. Only a counted
/// cable ([`RuleFacts::counted_wired`], task 0416) takes the pack out of "Wi-Fi only".
#[must_use]
pub fn readiness(f: &RuleFacts, r: &FaultRules, for_isp: bool) -> Readiness {
    let redirect = for_isp.then(|| redirect(f, r)).flatten();
    let choose_recipient = for_isp && (redirect.is_some() || f.any_polluted);
    Readiness { level: level(f, r, for_isp), warnings: warnings(f, r, for_isp), redirect, choose_recipient }
}

fn warnings(f: &RuleFacts, r: &FaultRules, for_isp: bool) -> Vec<Warning> {
    let short_run = f.max_hours > 0.0 && f.max_hours < limits::SHORT_RUN_HOURS;
    [
        (!f.has_sessions, Warning::NoSessions),
        (r.network_mismatch, Warning::NetworkMismatch),
        (short_run, Warning::ShortRun { hours: f.max_hours }),
        (for_isp && !f.counted_wired && f.has_wifi && !r.wifi_only_fault, Warning::WifiOnlyForIsp),
        (f.any_power_save, Warning::PowerSave),
        (f.any_polluted, Warning::ObserverPolluted),
        (f.has_sessions && f.clock == ClockSync::Unsynced, Warning::NtpUnsynced),
        (f.has_sessions && f.clock == ClockSync::Unknown, Warning::NtpUnknown),
        (f.any_gaps, Warning::MonitorGaps),
    ]
    .into_iter()
    .filter_map(|(applies, warning)| applies.then_some(warning))
    .collect()
}

fn redirect(f: &RuleFacts, r: &FaultRules) -> Option<Redirect> {
    if r.wifi_only_fault {
        Some(Redirect::WifiOnly)
    } else if r.load_only_fault {
        Some(Redirect::LoadOnly)
    } else if f.rogue_dhcp {
        Some(Redirect::RogueDhcp)
    } else {
        None
    }
}

/// `High` needs a proved clock; an unknown one is no fault, so it does not make the pack `Low`.
fn level(f: &RuleFacts, r: &FaultRules, for_isp: bool) -> Level {
    let is_low = !f.has_sessions
        || r.network_mismatch
        || f.max_hours < limits::SHORT_RUN_HOURS
        || (for_isp && !f.counted_wired)
        || f.any_power_save
        || f.any_polluted
        || f.clock == ClockSync::Unsynced
        || f.any_gaps;
    if is_low {
        Level::Low
    } else if f.clock == ClockSync::Synced && f.max_hours >= limits::HIGH_READINESS_HOURS && (f.dual_path || r.concurrent_observers) {
        Level::High
    } else {
        Level::Medium
    }
}
