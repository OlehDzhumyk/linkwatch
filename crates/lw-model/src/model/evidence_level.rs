//! The evidence level in force and its changes (task 0431, docs/design/evidence-levels.md §6):
//! the payload of `EventKind::EvidenceLevel`. A level changes what the session records, never a
//! verdict rule. The JSON strings are stored in sessions: they only grow.

use serde::{Deserialize, Serialize};

/// How much the run may read: permission, privacy and load. Not the measurement `profile`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EvidenceLevel {
    /// No permission beyond the unit of the package; no free text.
    #[default]
    Basic,
    /// Adds the journal reader (group `systemd-journal`, unit drop-in).
    Diagnose,
    /// Faster non-measurement intervals on top of the configured level, for a limited time.
    Deep,
}

impl EvidenceLevel {
    /// The name as written in JSON and in the config.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Diagnose => "diagnose",
            Self::Deep => "deep",
        }
    }
}

/// Why the level in force is what it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LevelWhy {
    /// The run started (or its level task started again).
    Start,
    /// The configured level is not the one of the last event of this session.
    Config,
    /// A `deep` request (CLI or web) began or replaced the one before.
    RuntimeSet,
    /// `deep` reached its end time, its 72 h limit, or its file was not valid.
    RuntimeEnd,
    /// `deep` was ended by hand (`linkwatch level deep --off`, or the web UI).
    RuntimeOff,
    /// `deep` ended early: free disk fell below its margin.
    LowDisk,
    /// A reason this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// A source of a level that the run tries to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LevelSource {
    /// The systemd journal (level `diagnose`).
    Journal,
    /// A source this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// The level in force from the time of the event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct EvidenceLevelEvent {
    pub level: EvidenceLevel,
    /// The config key `[evidence] level` (`basic` or `diagnose`).
    pub configured: EvidenceLevel,
    /// The end of `deep`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<chrono::DateTime<chrono::Utc>>,
    pub why: LevelWhy,
    /// The sources of the level that the run could not open: "not seen", never good.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_met: Vec<LevelSource>,
}
