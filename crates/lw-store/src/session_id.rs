//! The name of a session (its directory): `<UTC time stamp>[_<point slug>][-<n>]` (task 0552).
//! The builder and its reader live here together, so the one format has one place. The store owns
//! the session directories; the run builds the name, and every crate that logs a session reads it.

use chrono::{DateTime, Utc};

/// The name of a new session started at `now` at `point`: the time stamp, then `_` and the point
/// with each character that is not an ASCII letter, digit or `-` as `_`. The caller adds `-<n>`
/// when the directory exists.
pub fn build(now: DateTime<Utc>, point: Option<&str>) -> String {
    let mut id = now.format("%Y%m%dT%H%M%SZ").to_string();
    if let Some(p) = point {
        id.push('_');
        id.extend(p.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }));
    }
    id
}

/// The part of a session name that is safe in a journal line: its time stamp and its `-<n>`
/// (two sessions of one second stay apart). A point names a place in the home, and the journal
/// goes into public bug reports. A point that itself ends in `-<digits>` (`room-2`) gives such a
/// suffix too: the name alone cannot tell them apart, and such digits name a place only rarely.
pub fn stamp_of(id: &str) -> String {
    let stamp = id.split('_').next().unwrap_or(id);
    if stamp.len() == id.len() {
        return stamp.to_string();
    }
    match id.rsplit_once('-') {
        Some((_, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => format!("{stamp}-{n}"),
        _ => stamp.to_string(),
    }
}

/// [`stamp_of`] of the last part of a session directory, for a line about a path.
pub fn stamp_of_dir(dir: &std::path::Path) -> String {
    dir.file_name().and_then(|n| n.to_str()).map_or_else(|| "?".into(), stamp_of)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hard cases: a point with `_` and `-`, a point of only other characters, no point, a `-<n>`
    /// suffix, a session directory, a point that ends in `-<digits>`.
    #[test]
    fn the_stamp_of_a_built_name_is_its_time_stamp() {
        let now = DateTime::from_timestamp(1_796_119_810, 0).unwrap_or_default();
        let stamp = now.format("%Y%m%dT%H%M%SZ").to_string();
        for point in [Some("kitchen_wifi"), Some("kitchen-wifi"), Some("Sofa corner_2-b"), Some("___"), Some("ü"), None] {
            let id = build(now, point);
            assert_eq!(stamp_of(&id), stamp, "{id}");
            assert_eq!(stamp_of(&format!("{id}-2")), format!("{stamp}-2"), "{id}-2: two sessions of one second differ");
            let dir = std::path::Path::new("/data").join(&id);
            assert_eq!(stamp_of_dir(&dir), stamp, "{}", dir.display());
        }
        assert_eq!(build(now, Some("kitchen_wifi")), format!("{stamp}_kitchen_wifi"));
        assert_eq!(build(now, Some("Sofa corner")), format!("{stamp}_Sofa_corner"));
        assert_eq!(stamp_of(&build(now, Some("room-2"))), format!("{stamp}-2"), "a point that ends in -<digits>: known, no place");
        assert_eq!(stamp_of(&build(now, Some("kitchen-wifi"))), stamp, "letters after the last '-': no suffix");
    }
}
