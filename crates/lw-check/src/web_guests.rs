//! The `check` line for the key file (task 0443 step 3, docs/design/home-mode.md §4): a bad
//! file signs every browser out and the owner token still works on the host, so it is a `WARN` with the repair. The
//! line never shows a name or a hash from the file.

use crate::text::local as t;
use crate::text::report::VALUE;
use crate::{Level, Line, item};
use lw_config::Config;
use lw_config::guests::{GuestsRead, Kind};

/// None when the web UI is off or the file does not exist (no browser has a key).
pub(crate) fn guests_file(cfg: &Config, file: &GuestsRead) -> Option<Line> {
    if !cfg.web.enabled {
        return None;
    }
    match file {
        GuestsRead::Missing => None,
        GuestsRead::Good(f) => {
            // An ended key counts too: the check does not know whether the clock is right.
            let views = f.guests.iter().filter(|g| g.kind == Kind::View).count();
            let full = f.guests.len() - views;
            Some(item(Level::Ok, t::GUESTS_NAME.p(), t::GUESTS_GOOD.arg("full", full).arg("views", views), None))
        }
        GuestsRead::Bad(why) => Some(item(Level::Warn, t::GUESTS_NAME.p(), t::GUESTS_BAD.arg("why", why), Some(t::GUESTS_BAD_FIX.p()))),
        GuestsRead::NoAccess(why) => Some(item(Level::Warn, t::GUESTS_NAME.p(), VALUE.arg("v", why), Some(t::GUESTS_NO_ACCESS_FIX.p()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_config::guests;

    const HASH: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

    /// The check reads versions 1 and 2. G7: a file that could widen access is a WARN with the
    /// repair, and no line shows the hash or the name.
    #[test]
    fn a_guests_file_that_could_widen_access_is_a_warning() {
        let mut web_off = Config::default();
        web_off.web.enabled = false;
        let mut cfg = Config::default();
        cfg.web.enabled = true;
        let owner = format!("owner = \"{}\"\n", &HASH[..guests::OWNER_HEX_LEN]);
        let entry = |kind: &str| {
            format!(
                "version = 1\n{owner}\n[[credential]]\nname = \"tablet\"\nkind = \"{kind}\"\nsecret_sha256 = \"{HASH}\"\ncreated = \"2026-12-20T18:00:00Z\"\nmade_by = \"command\"\n"
            )
        };
        let v2 = include_str!("../../../testdata/compat/web-guests-v2.toml");
        let read = |text: &str| match guests::parse(text) {
            Ok(f) => GuestsRead::Good(f),
            Err(why) => GuestsRead::Bad(why),
        };
        // (case, config, file) -> level, None for no line
        let rows = [
            ("web off", web_off, read(&entry("owner")), None),
            ("no file", cfg.clone(), GuestsRead::Missing, None),
            ("version 1", cfg.clone(), read(&entry("view")), Some(Level::Ok)),
            ("version 2: one host, one full and one view key", cfg.clone(), read(v2), Some(Level::Ok)),
            ("version 2, unknown kind", cfg.clone(), read(&v2.replace("\"full\"", "\"owner\"")), Some(Level::Warn)),
            ("version 2, unknown key", cfg.clone(), read(&v2.replace("label", "role")), Some(Level::Warn)),
            ("version 3", cfg.clone(), read(&v2.replace("version = 2", "version = 3")), Some(Level::Warn)),
            ("kind owner", cfg.clone(), read(&entry("owner")), Some(Level::Warn)),
            ("kind full", cfg.clone(), read(&entry("full")), Some(Level::Warn)),
        ];
        for (case, cfg, file, want) in rows {
            let it = guests_file(&cfg, &file);
            assert_eq!(it.as_ref().map(|i| i.level), want, "{case}");
            if let Some(i) = it {
                let text = format!("{} {}", i.detail, i.fix.as_deref().unwrap_or(""));
                assert!(!text.contains(HASH) && !text.contains("tablet"), "{case}: {text}");
                if i.level == Level::Ok {
                    assert!(
                        text.starts_with(if case == "version 1" {
                            "0 with full access, 1 view-only"
                        } else {
                            "2 with full access, 1 view-only"
                        }),
                        "{case}: {text}"
                    );
                } else {
                    assert!(text.contains("the owner token still works") && text.contains("web revoke --all"), "{case}: {text}");
                }
            }
        }
    }
}
