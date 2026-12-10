//! Retention of old session data (`[storage.retention]`, ADR 0013 D1) and the stored event of one
//! retention pass (`EventKind::Retention`, ADR 0013 D3 rule 7). A shared type: the config file
//! fills [`Retention`], the store reads it, `lw-config` and `linkwatch check` validate it with
//! [`Retention::problem`] (the one place of that rule).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// The smallest `max_bytes` that holds the worst protected set twice (ADR 0013 D1 rule 3): one
/// plain current day, yesterday gzipped and up to 3 gzipped days of an open incident, twice for
/// margin, rounded up to the next 64 MiB step.
///
/// Measured (task 0326 round 2a, 2026-12-08): one synthetic UTC day of 2 paths at 1 s ticks with
/// every stream (line shapes of a recorded session; heartbeat, host, counters (0422), Wi-Fi and
/// channel load every 10 s, router every 15 s, rtnl (0421) and DHCP (0425) lines at their upper
/// bounds) is 120,576,000 bytes plain (115.0 MiB) and 10,322,254 bytes gzipped (9.84 MiB), through
/// the writer's serializer and gzip level 6. 2 x (115.0 + 4 x 9.84) MiB = 309 MiB, so 320 MiB.
pub const RETENTION_MIN_BYTES: u64 = 320 * 1024 * 1024;

/// The most of `max_bytes` that bundles may take (ADR 0013 D1 rule 3): bundles must not push out
/// the day files that the analysis reads.
pub const BUNDLE_SHARE_MAX_PCT: u8 = 50;

/// `[storage.retention]`. Retention is on when `max_age_days` or `max_bytes` is set; with
/// neither, nothing is ever deleted (ADR 0013 D1 rule 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Retention {
    /// Day files of a UTC day older than this many calendar days are deleted. 0 = no age limit.
    pub max_age_days: u32,
    /// Budget in bytes for all files of the data dir. 0 = no budget.
    pub max_bytes: u64,
    /// Most of `max_bytes` that evidence bundles may take, in percent (used from round 2d).
    pub bundle_share_pct: u8,
    /// Read bundles older than this many days are deleted (used from round 2d).
    pub bundle_max_age_days: u32,
    /// Daily summaries older than this many days are deleted. 0 = kept (used from round 2c).
    pub daily_max_age_days: u32,
}

impl Default for Retention {
    fn default() -> Self {
        Self { max_age_days: 0, max_bytes: 0, bundle_share_pct: 10, bundle_max_age_days: 180, daily_max_age_days: 0 }
    }
}

impl Retention {
    /// True when a retention key is set (continuous mode).
    pub fn is_on(&self) -> bool {
        self.max_age_days > 0 || self.max_bytes > 0
    }

    /// The first rule this setting breaks, with its fix; `None` when it is valid.
    pub fn problem(&self) -> Option<(String, String)> {
        if self.max_bytes > 0 && self.max_bytes < RETENTION_MIN_BYTES {
            return Some((
                format!(
                    "storage.retention.max_bytes = {} is below {} (320 MiB), the size of the data that is never deleted",
                    self.max_bytes, RETENTION_MIN_BYTES
                ),
                format!("set storage.retention.max_bytes to at least {RETENTION_MIN_BYTES}, or to 0 for no budget"),
            ));
        }
        if self.bundle_share_pct > BUNDLE_SHARE_MAX_PCT {
            return Some((
                format!("storage.retention.bundle_share_pct = {} is above {BUNDLE_SHARE_MAX_PCT}", self.bundle_share_pct),
                format!("set storage.retention.bundle_share_pct to {BUNDLE_SHARE_MAX_PCT} or less"),
            ));
        }
        None
    }
}

/// The clock state of the age rule (ADR 0013 D3 guard 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RetentionClock {
    /// The kernel or the time daemon says the clock is not in sync: no age deletion.
    Unsynced,
    /// A forward step while synced: no age deletion until `until`.
    Hold,
    /// Synced for less than 24 h: at most 2 age days per 24 h.
    Suspect,
    /// Synced for 24 h with no step.
    Stable,
    /// A state written by a newer version.
    #[serde(other)]
    Other,
}

/// The rule that deleted a day (ADR 0013 D3 rule 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RetentionRule {
    Age,
    Budget,
    FreeSpace,
    BundleAge,
    BundleShare,
    /// A rule written by a newer version.
    #[serde(other)]
    Other,
}

/// One deleted day or evidence bundle of one session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RetentionDeletion {
    pub session: String,
    /// The day; of a bundle, the day of its onset.
    pub day: NaiveDate,
    pub rule: RetentionRule,
    /// Bytes on disk of the deleted files.
    pub bytes: u64,
    /// An evidence bundle, not a day (review b11 r2 f1): `budget` and `free_space` delete both.
    /// Events written before this field read as false.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub bundle: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// The event `retention`: one pass that deleted days or changed the clock state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct RetentionEvent {
    pub clock: RetentionClock,
    /// Since when the clock state holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<DateTime<Utc>>,
    /// The end of a `hold`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<DateTime<Utc>>,
    /// The clock moved this many days ahead of the newest data (`ahead`, ADR 0013 D3 guard 6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead_days: Option<u32>,
    /// Unprotected days older than the age limit that are still kept.
    pub age_backlog_days: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub deleted: Vec<RetentionDeletion>,
    /// The data dir stays above `max_bytes` with this many bytes: only protected data is left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over_budget_bytes: Option<u64>,
    /// When the clock moved `ahead_days` ahead of the newest data (the open or the step).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retention_is_off_with_no_key_and_the_rules_refuse_bad_values() {
        let off = Retention::default();
        assert!(!off.is_on() && off.problem().is_none());
        assert!(Retention { max_age_days: 30, ..off.clone() }.is_on());
        assert!(Retention { max_bytes: RETENTION_MIN_BYTES, ..off.clone() }.problem().is_none());
        let (what, fix) = Retention { max_bytes: RETENTION_MIN_BYTES - 1, ..off.clone() }.problem().unwrap();
        assert!(what.contains("max_bytes") && fix.contains(&RETENTION_MIN_BYTES.to_string()), "{what} / {fix}");
        assert!(Retention { bundle_share_pct: 51, ..off }.problem().is_some());
    }
}
