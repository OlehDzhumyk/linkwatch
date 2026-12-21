//! The radio switches of `/sys/class/rfkill`. `check` and the run use this one reader.

use super::{flag, sys};
use std::path::Path;

/// One switch as sysfs shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Radio {
    /// `wlan`, `bluetooth` and so on. Empty: not read.
    pub kind: String,
    /// The name of the switch (`phy0`, or a name of the laptop vendor): `check` prints it, the run
    /// does not store it.
    pub name: String,
    pub soft: Option<bool>,
    pub hard: Option<bool>,
}

/// The switches below `root`, in the order of their numbers. None: no rfkill directory.
pub fn radios(root: &Path) -> Option<Vec<Radio>> {
    let mut dirs = sys::entries(&root.join("sys/class/rfkill"))?;
    dirs.sort();
    let text = |dir: &Path, file: &str| sys::text(&dir.join(file)).unwrap_or_default();
    let radio = |dir: &std::path::PathBuf| Radio {
        kind: text(dir, "type"),
        name: text(dir, "name"),
        soft: flag(dir, "soft"),
        hard: flag(dir, "hard"),
    };
    Some(dirs.iter().map(radio).collect())
}
