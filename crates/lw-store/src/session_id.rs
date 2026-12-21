//! The name of a session (its directory): `<UTC time stamp>[_<point slug>][-<n>]` (task 0552).
//! The builder and its reader live here together, so the one format has one place. The store owns
//! the session directories; the run builds the name, and every crate that logs a session reads it.

use chrono::{DateTime, Utc};
use std::path::Path;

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

/// `path` as a journal line at INFO or above may show it: the stamp of its session directory and
/// the part below it (`20261201T101010Z/events-20261201.jsonl`); outside a session directory, the
/// file name only. The data directory (a home path) and the point stay out. The full path goes to
/// DEBUG here, just before the line that asks, so no caller can forget it.
pub fn journal_path(path: &Path) -> String {
    tracing::debug!(path = %path.display(), "the full path of the next line");
    let Some(dir) = session_dir_of(path) else {
        return name_of(path).unwrap_or("?").to_string();
    };
    let stamp = stamp_of(name_of(dir).unwrap_or("?"));
    match path.strip_prefix(dir) {
        Ok(below) if !below.as_os_str().is_empty() => format!("{stamp}/{}", below.display()),
        _ => stamp,
    }
}

/// The text of `error` (with its causes) for a journal line about `path`: the session directory of
/// `path` becomes its stamp and the data directory goes, as in [`journal_path`]. A path of another
/// directory in the text stays: its shape alone does not show where it ends.
pub fn journal_error(path: &Path, error: &dyn std::fmt::Display) -> String {
    let mut text = format!("{error:#}");
    let dir = session_dir_of(path);
    if let Some(d) = dir {
        text = text.replace(&d.display().to_string(), &stamp_of(name_of(d).unwrap_or("?")));
    }
    match dir.unwrap_or(path).parent().map(|p| p.display().to_string()) {
        Some(data) if data.len() > 1 => text.replace(&format!("{data}/"), "").replace(&data, "<data dir>"),
        _ => text, // no parent, or the root
    }
}

/// The session directory that holds `path` (or is `path`): the deepest part with a session name.
fn session_dir_of(path: &Path) -> Option<&Path> {
    path.ancestors().find(|p| name_of(p).is_some_and(is_session_name))
}

fn name_of(path: &Path) -> Option<&str> {
    path.file_name().and_then(|n| n.to_str())
}

/// True for a name that [`build`] made: `YYYYMMDDTHHMMSSZ`, then nothing, `_` or `-`.
fn is_session_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() >= STAMP_LEN
        && b[..STAMP_LEN].iter().enumerate().all(|(i, c)| match i {
            8 => *c == b'T',
            15 => *c == b'Z',
            _ => c.is_ascii_digit(),
        })
        && b.get(STAMP_LEN).is_none_or(|c| matches!(c, b'_' | b'-'))
}

/// The length of `YYYYMMDDTHHMMSSZ`.
const STAMP_LEN: usize = 16;

/// The one log capture of the tests of this crate.
#[cfg(test)]
#[path = "../../lw-run/src/log/capture.rs"]
pub(crate) mod capture;
#[cfg(test)]
pub(crate) mod log_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// Hard cases: a point with `_` and `-`, a point of only other characters, no point, a `-<n>`
    /// suffix, a point that ends in `-<digits>`.
    #[test]
    fn the_stamp_of_a_built_name_is_its_time_stamp() {
        let now = DateTime::from_timestamp(1_796_119_810, 0).unwrap_or_default();
        let stamp = now.format("%Y%m%dT%H%M%SZ").to_string();
        for point in [Some("kitchen_wifi"), Some("kitchen-wifi"), Some("Sofa corner_2-b"), Some("___"), Some("ü"), None] {
            let id = build(now, point);
            assert_eq!(stamp_of(&id), stamp, "{id}");
            assert_eq!(stamp_of(&format!("{id}-2")), format!("{stamp}-2"), "{id}-2: two sessions of one second differ");
        }
        assert_eq!(build(now, Some("kitchen_wifi")), format!("{stamp}_kitchen_wifi"));
        assert_eq!(build(now, Some("Sofa corner")), format!("{stamp}_Sofa_corner"));
        assert_eq!(stamp_of(&build(now, Some("room-2"))), format!("{stamp}-2"), "a point that ends in -<digits>: known, no place");
        assert_eq!(stamp_of(&build(now, Some("kitchen-wifi"))), stamp, "letters after the last '-': no suffix");
    }

    /// Hard cases (task 0555): the path, what a journal line shows for it, and the same for an
    /// error text that holds the path.
    #[test]
    fn a_journal_path_has_the_stamp_and_the_file_and_no_point_or_data_dir() {
        const DATA: &str = "/srv/lw data";
        let rows = [
            // A day file in a session with a point.
            ("20261201T101010Z_kitchen-wifi/events-20261201.jsonl", "20261201T101010Z/events-20261201.jsonl"),
            // The second session of one second, with and without a point.
            ("20261201T101010Z_kitchen-wifi-2/events-20261201.jsonl.gz", "20261201T101010Z-2/events-20261201.jsonl.gz"),
            ("20261201T101010Z-2/meta.json", "20261201T101010Z-2/meta.json"),
            // A file below a directory of the session, and the session directory.
            ("20261201T101010Z_a_b/evidence/k.head.json.gz", "20261201T101010Z/evidence/k.head.json.gz"),
            ("20261201T101010Z_kitchen", "20261201T101010Z"),
            // Outside a session directory: the file name. A name that only starts like a stamp is none.
            ("evidence-level.json", "evidence-level.json"),
            ("20261201T101010Zkitchen/x.json", "x.json"),
        ];
        for (below, want) in rows {
            let path = Path::new(DATA).join(below);
            assert_eq!(journal_path(&path), want, "{below}");
            let error = journal_error(&path, &format!("rename {}: no space", path.display()));
            let shown = format!("rename {want}: no space");
            assert_eq!(error, shown, "{below}");
        }
        let day = Path::new(DATA).join("20261201T101010Z_kitchen/events-20261201.jsonl");
        assert_eq!(journal_error(&day, &format!("no space in {DATA}")), "no space in <data dir>");
        assert_eq!(journal_path(Path::new("/")), "?");
        assert_eq!(journal_error(Path::new("/x.json"), &"open /x.json: denied"), "open /x.json: denied", "the root is no data dir");
    }

    /// The causes of an error chain are in the text, and the path in a cause is cut too.
    #[test]
    fn a_journal_error_cuts_the_path_in_every_cause() {
        let path = Path::new("/srv/lw/20261201T101010Z_kitchen/meta.json");
        let e = anyhow::anyhow!("open {}", path.display()).context("cannot save");
        assert_eq!(journal_error(path, &e), "cannot save: open 20261201T101010Z/meta.json");
    }
}
