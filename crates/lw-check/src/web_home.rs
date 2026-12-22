//! The `check` line for the record of the home network (task 0570, docs/design/home-mode.md §6): a bad file
//! turns home mode off, so it is a `WARN` with the repair. The line never shows a value from the file.

use crate::text::local as t;
use crate::text::report::VALUE;
use crate::{Level, Line, item};
use lw_config::Config;
use lw_config::home::HomeRead;

/// None when the web UI or home mode is off, or the file does not exist.
pub(crate) fn home_file(cfg: &Config, file: &HomeRead) -> Option<Line> {
    if !cfg.web.enabled {
        return None;
    }
    match file {
        HomeRead::Missing => None,
        HomeRead::Good(r) => r.enabled.then(|| item(Level::Ok, t::HOME_NAME.p(), t::HOME_ON.p(), None)),
        HomeRead::Bad(why) => Some(item(Level::Warn, t::HOME_NAME.p(), t::HOME_BAD.arg("why", why), Some(t::HOME_BAD_FIX.p()))),
        HomeRead::NoAccess(why) => Some(item(Level::Warn, t::HOME_NAME.p(), VALUE.arg("v", why), Some(t::GUESTS_NO_ACCESS_FIX.p()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_home_file_is_a_warning_without_a_private_value() {
        let mut cfg = Config::default();
        cfg.web.enabled = true;
        let mut web_off = cfg.clone();
        web_off.web.enabled = false;
        let good = include_str!("../../../testdata/compat/web-home-v1.toml");
        let read = |text: &str| match lw_config::home::parse(text) {
            Ok(r) => HomeRead::Good(r),
            Err(why) => HomeRead::Bad(why),
        };
        let off = good.replace("enabled = true", "enabled = false").replace("everyone_for = \"0123456789abcdef\"\n", "");
        let no_access = HomeRead::NoAccess("cannot read web-home.toml: permission denied".into());
        // (case, config, file) -> level and a part of the line, None for no line
        let rows = [
            ("no file", &cfg, HomeRead::Missing, None),
            ("on", &cfg, read(good), Some((Level::Ok, "on"))),
            ("off", &cfg, read(&off), None),
            ("a bad MAC", &cfg, read(&good.replace(":01", ":TestNet")), Some((Level::Warn, "home mode is off"))),
            ("a future version", &cfg, read(&good.replace("version = 1", "version = 2")), Some((Level::Warn, "delete web-home.toml"))),
            ("empty", &cfg, read(""), Some((Level::Warn, "home mode is off"))),
            ("no right to read it", &cfg, no_access, Some((Level::Warn, "sudo linkwatch check"))),
            ("bad, web off", &web_off, read(""), None),
        ];
        for (case, cfg, file, want) in rows {
            let line = home_file(cfg, &file);
            assert_eq!(line.as_ref().map(|l| l.level), want.map(|(level, _)| level), "{case}");
            let (Some(l), Some((_, part))) = (line, want) else { continue };
            let text = format!("{} {}", l.detail, l.fix.as_deref().unwrap_or(""));
            assert!(text.contains(part), "{case}: {text}");
            assert!(!text.contains("TestNet") && !text.contains("00:00:5e"), "{case}: {text}");
        }
    }
}
