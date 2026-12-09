//! The `check` line for the guests file (task 0443 step 3, docs/design/web-pairing.md §9): a bad
//! file gives no guest access and the owner keeps access, so it is a `WARN` with the repair. The
//! line never shows a name or a hash from the file.

use crate::{Item, Level, item};
use lw_config::Config;
use lw_config::guests::GuestsRead;

/// None when the web UI is off or the file does not exist (no guest was ever approved).
pub(crate) fn guests_file(cfg: &Config, file: &GuestsRead) -> Option<Item> {
    if !cfg.web.enabled {
        return None;
    }
    match file {
        GuestsRead::Missing => None,
        GuestsRead::Good(f) => Some(item(Level::Ok, "web guests", format!("{} with view-only access", f.guests.len()), None)),
        GuestsRead::Bad(why) => Some(item(
            Level::Warn,
            "web guests",
            format!("{why}; no guest has access, the owner keeps access"),
            Some("write an empty guest list: sudo linkwatch web revoke --all"),
        )),
        GuestsRead::NoAccess(why) => {
            Some(item(Level::Warn, "web guests", why.clone(), Some("run the check with sudo: sudo linkwatch check")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_config::guests;

    const HASH: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

    /// G7: a file that names a kind other than `view` is a WARN with the repair, and no line shows
    /// the hash or the name.
    #[test]
    fn a_guests_file_that_could_widen_access_is_a_warning() {
        let mut web_off = Config::default();
        web_off.web.enabled = false;
        let mut cfg = Config::default();
        cfg.web.enabled = true;
        let owner = format!("owner = \"{}\"\n", &HASH[..guests::OWNER_HEX_LEN]);
        let entry = |kind: &str| {
            format!(
                "version = 1\n{owner}\n[[credential]]\nname = \"tablet\"\nkind = \"{kind}\"\nsecret_sha256 = \"{HASH}\"\ncreated = \"2026-12-20T18:00:00Z\"\nmade_by = \"cli\"\n"
            )
        };
        let read = |text: &str| match guests::parse(text) {
            Ok(f) => GuestsRead::Good(f),
            Err(why) => GuestsRead::Bad(why),
        };
        // (case, config, file) -> level, None for no line
        let rows = [
            ("web off", web_off, read(&entry("owner")), None),
            ("no file", cfg.clone(), GuestsRead::Missing, None),
            ("good file", cfg.clone(), read(&entry("view")), Some(Level::Ok)),
            ("kind owner", cfg.clone(), read(&entry("owner")), Some(Level::Warn)),
            ("kind full", cfg.clone(), read(&entry("full")), Some(Level::Warn)),
        ];
        for (case, cfg, file, want) in rows {
            let it = guests_file(&cfg, &file);
            assert_eq!(it.as_ref().map(|i| i.level), want, "{case}");
            if let Some(i) = it {
                let text = format!("{} {}", i.detail, i.fix.as_deref().unwrap_or(""));
                assert!(!text.contains(HASH) && !text.contains("tablet"), "{case}: {text}");
                if i.level == Level::Warn {
                    assert!(text.contains("owner keeps access") && text.contains("web revoke --all"), "{case}: {text}");
                }
            }
        }
    }
}
