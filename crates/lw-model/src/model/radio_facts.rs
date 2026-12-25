//! Values of the radio link that have a shape of their own (task 0685). The fields are in `WifiStation`.

use super::*;

/// One counter for each priority class (WMM access category) of the sent frames, since the association.
/// A class is absent when the driver did not give the counter of each traffic number of the class: a sum
/// without one of them would be too low. 0 is a value of the driver. The whole struct is absent when the driver does not
/// give the counts, when too few frames were sent to know if they are right, and when the driver sends frames past
/// them. With such a driver the first lines after an association can, rarely, have counts that are too low, also 0 (see
/// `WifiStation::tx_class_frames`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct TxClassCounts {
    /// Best effort: traffic numbers 0 and 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub be: Option<u64>,
    /// Background: traffic numbers 1 and 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bk: Option<u64>,
    /// Video: traffic numbers 4 and 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vi: Option<u64>,
    /// Voice: traffic numbers 6 and 7.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vo: Option<u64>,
    /// Frames without one of the four classes: traffic numbers 8 to 15, and frames without a number (management
    /// frames, and all frames of a network without WMM).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<u64>,
}
