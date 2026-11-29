//! Session time: the fixed UTC offset a session was recorded in, and its label.

use chrono::{FixedOffset, Utc};

use crate::model::SessionMeta;

pub(crate) fn utc() -> FixedOffset {
    use chrono::Offset;
    Utc.fix()
}

/// The fixed UTC offset of a session: `tz_offset_s` from its meta. A session without it (older
/// recordings) or with an impossible value is read in UTC.
pub fn session_tz(meta: Option<&SessionMeta>) -> FixedOffset {
    meta.and_then(|m| m.tz_offset_s).and_then(FixedOffset::east_opt).unwrap_or_else(utc)
}

/// `UTC` or `UTC+02:00`: the zone of times shown in session time. A session without an offset is UTC.
pub fn zone_label(tz: FixedOffset) -> String {
    if tz.local_minus_utc() == 0 { "UTC".to_string() } else { format!("UTC{tz}") }
}
