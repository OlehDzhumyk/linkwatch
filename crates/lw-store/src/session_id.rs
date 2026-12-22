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

/// What a journal line shows for a directory name that [`build`] did not make: a person chose it.
const HIDDEN_DIR: &str = "<dir>";

/// How a person finds the data directory of an error (every crate and CLI command). The path is a
/// home path, and an error text goes into bug reports, so no error holds it (tasks 0560, 0563).
pub const WHICH_DATA_DIR: &str = "`data_dir` in the config or --data-dir; `linkwatch check` shows the path";

/// The directories that the store makes in a session directory: their names say nothing private.
const STORE_DIRS: [&str; 2] = [crate::evidence::EVIDENCE_DIR, crate::evidence::READ_DIR];

/// The file `path` as a journal line at INFO or above may show it: the stamp of its session
/// directory and the part below it (`20261201T101010Z/events-20261201.jsonl`); outside a session
/// directory, the file name only. The data directory (a home path) and the point stay out. The
/// full path goes to DEBUG here, just before the line that asks, so no caller can forget it.
/// For a directory: [`journal_dir`].
pub fn journal_path(path: &Path) -> String {
    tracing::debug!(path = %path.display(), "the full path of the next line");
    shown_file(path)
}

/// [`journal_path`] for a directory: the stamp of a session directory, else `<dir>`, never the
/// name of a directory that a person chose.
pub fn journal_dir(dir: &Path) -> String {
    tracing::debug!(path = %dir.display(), "the full path of the next line");
    shown_dir(dir)
}

/// The text of `error` (with its causes) for a journal line about the file `path`: the path, and
/// each directory above it, as [`journal_path`] and [`journal_dir`] show them. A path of another
/// place in the text stays: its shape alone does not show where it ends.
pub fn journal_error(path: &Path, error: &dyn std::fmt::Display) -> String {
    let mut text = format!("{error:#}").replace(&path.display().to_string(), &shown_file(path));
    // The longest first. Without its `/`, a relative name could be a word of the text.
    for dir in path.ancestors().skip(1).filter(|d| name_of(d).is_some()) {
        let (name, shown) = (dir.display().to_string(), shown_dir(dir));
        text = if dir.is_absolute() { text.replace(&name, &shown) } else { text.replace(&format!("{name}/"), &format!("{shown}/")) };
    }
    text
}

fn shown_file(path: &Path) -> String {
    let name = name_of(path).unwrap_or("?");
    // A session directory in the place of a file still shows no point.
    let name = if is_session_name(name) { stamp_of(name) } else { name.to_string() };
    match path.parent().filter(|p| session_dir_of(p).is_some()) {
        Some(dir) => format!("{}/{name}", shown_dir(dir)),
        None => name,
    }
}

fn shown_dir(dir: &Path) -> String {
    let Some(session) = session_dir_of(dir) else { return HIDDEN_DIR.to_string() };
    let mut out = stamp_of(name_of(session).unwrap_or("?"));
    for part in dir.strip_prefix(session).into_iter().flat_map(Path::components) {
        let part = part.as_os_str().to_str().filter(|p| STORE_DIRS.contains(p));
        out = format!("{out}/{}", part.unwrap_or(HIDDEN_DIR));
    }
    out
}

/// The session directory that holds `path` (or is `path`): the deepest part with a session name.
fn session_dir_of(path: &Path) -> Option<&Path> {
    path.ancestors().find(|p| name_of(p).is_some_and(is_session_name))
}

fn name_of(path: &Path) -> Option<&str> {
    path.file_name().and_then(|n| n.to_str())
}

/// True for a name that [`build`] made: `YYYYMMDDTHHMMSSZ`, then nothing, `_` or `-`.
pub(crate) fn is_session_name(name: &str) -> bool {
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
        let rows = [
            // A day file in a session with a point.
            ("20261201T101010Z_kitchen-wifi/events-20261201.jsonl", "20261201T101010Z/events-20261201.jsonl"),
            // The second session of one second, with and without a point.
            ("20261201T101010Z_kitchen-wifi-2/events-20261201.jsonl.gz", "20261201T101010Z-2/events-20261201.jsonl.gz"),
            ("20261201T101010Z-2/meta.json", "20261201T101010Z-2/meta.json"),
            // A file below a directory of the store in the session.
            ("20261201T101010Z_a_b/evidence/k.head.json.gz", "20261201T101010Z/evidence/k.head.json.gz"),
            // Outside a session directory: the file name. A name that only starts like a stamp is none.
            ("evidence-level.json", "evidence-level.json"),
            ("20261201T101010Zkitchen/x.json", "x.json"),
            ("kitchen/x.json", "x.json"),
        ];
        // A data directory with a space, one with a name like a session, and a relative one.
        for (data, look) in [("/srv/lw data", ""), ("/srv/20260101T000000Z_flat", "20260101T000000Z"), ("home/lw", "")] {
            for (below, want) in rows {
                let path = Path::new(data).join(below);
                let in_session = want.starts_with("2026");
                let hidden = if below == want { "" } else { "/<dir>" };
                let want = if look.is_empty() || in_session { want.to_string() } else { format!("{look}{hidden}/{want}") };
                assert_eq!(journal_path(&path), want, "{}", path.display());
                let error = journal_error(&path, &format!("rename {}: no space", path.display()));
                assert_eq!(error, format!("rename {want}: no space"), "{}", path.display());
            }
        }
        assert_eq!(journal_path(Path::new("/")), "?");
        assert_eq!(
            journal_error(Path::new("/x.json"), &"open /x.json: denied"),
            "open x.json: denied",
            "the root stays out of the text rule"
        );
    }

    /// A directory that [`build`] did not name shows a fixed token (review 0555 r1 f5).
    #[test]
    fn a_journal_dir_shows_the_stamp_or_a_fixed_token() {
        let rows = [
            ("/srv/lw/20261201T101010Z_kitchen-2", "20261201T101010Z-2"),
            ("/srv/lw/20261201T101010Z_kitchen/evidence/read", "20261201T101010Z/evidence/read"),
            ("/srv/lw/kitchen", "<dir>"),
            ("kitchen", "<dir>"),
            ("/", "<dir>"),
            // The data directory has the name of a session; the session directory has another name.
            ("/srv/20260101T000000Z_flat/kitchen", "20260101T000000Z/<dir>"),
        ];
        for (dir, want) in rows {
            assert_eq!(journal_dir(Path::new(dir)), want, "{dir}");
        }
    }

    /// The directories of the file in an error text, also without the file.
    #[test]
    fn a_journal_error_cuts_the_directories_of_the_file() {
        let rows = [
            ("/srv/lw/20261201T101010Z_kitchen/meta.json", "no space in /srv/lw", "no space in <dir>"),
            ("/srv/lw/20261201T101010Z_kitchen/meta.json", "open /srv/lw/20261201T101010Z_kitchen", "open 20261201T101010Z"),
            ("/srv/lw/kitchen/meta.json", "open /srv/lw/kitchen", "open <dir>"),
            ("data/20261201T101010Z_kitchen/meta.json", "no data in data/20261201T101010Z_kitchen/x", "no data in 20261201T101010Z/x"),
        ];
        for (path, text, want) in rows {
            assert_eq!(journal_error(Path::new(path), &text), want, "{path}: {text}");
        }
    }

    /// The causes of an error chain are in the text, and the path in a cause is cut too.
    #[test]
    fn a_journal_error_cuts_the_path_in_every_cause() {
        let path = Path::new("/srv/lw/20261201T101010Z_kitchen/meta.json");
        let e = anyhow::anyhow!("open {}", path.display()).context("cannot save");
        assert_eq!(journal_error(path, &e), "cannot save: open 20261201T101010Z/meta.json");
    }
}
