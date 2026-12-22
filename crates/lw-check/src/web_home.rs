//! The `check` line for the record of the home network (task 0570, docs/design/home-mode.md §6): a bad file
//! turns home mode off, so it is a `WARN` with the repair. The line never shows a value from the file.

use crate::text::local as t;
use crate::text::report::VALUE;
use crate::{Level, Line, item};
use lw_config::credentials::FileToken;
use lw_config::home::HomeRead;
use lw_config::{Config, TokenSource};

/// None when the web UI or home mode is off, or the file does not exist. `token` is the token file:
/// without an owner token there is no home mode (docs/design/home-mode.md §3).
pub(crate) fn home_file(cfg: &Config, token: &FileToken, file: &HomeRead) -> Option<Line> {
    if !cfg.web.enabled {
        return None;
    }
    match file {
        HomeRead::Missing => None,
        HomeRead::Good(r) if !r.enabled => None,
        HomeRead::Good(r) => match (cfg.web.resolve(token).source, token) {
            // The service takes the choice of another owner token out of the file, so the file is enough here.
            (TokenSource::Config | TokenSource::File, _) => {
                let on = if r.everyone_for.is_some() { &t::HOME_EVERYONE } else { &t::HOME_ON };
                Some(item(Level::Ok, t::HOME_NAME.p(), on.p(), None))
            }
            // This user cannot read the token file: not known. The token line has the repair.
            (_, FileToken::NoAccess(_)) => None,
            // The token line names the repair of a bad file: a new token is not always the right one.
            (source, _) => {
                let fix = (source == TokenSource::None).then(|| t::HOME_NO_TOKEN_FIX.p());
                Some(item(Level::Warn, t::HOME_NAME.p(), t::HOME_NO_TOKEN.p(), fix))
            }
        },
        HomeRead::Bad(why) => Some(item(Level::Warn, t::HOME_NAME.p(), t::HOME_BAD.arg("why", why), Some(t::HOME_BAD_FIX.p()))),
        HomeRead::NoAccess(why) => Some(item(Level::Warn, t::HOME_NAME.p(), VALUE.arg("v", why), Some(t::GUESTS_NO_ACCESS_FIX.p()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_config::credentials::Secret;

    #[test]
    fn a_bad_home_file_is_a_warning_without_a_private_value() {
        let mut cfg = Config::default();
        cfg.web.enabled = true;
        cfg.web.token = Some("config-token-0123456789".into());
        let mut web_off = cfg.clone();
        web_off.web.enabled = false;
        let good = include_str!("../../../testdata/compat/web-home-v1.toml");
        let read = |text: &str| match lw_config::home::parse(text) {
            Ok(r) => HomeRead::Good(r),
            Err(why) => HomeRead::Bad(why),
        };
        let with_key = good.replace("everyone_for = \"0123456789abcdef\"\n", "");
        let off = with_key.replace("enabled = true", "enabled = false");
        let no_access = HomeRead::NoAccess("cannot read web-home.toml: permission denied".into());
        // (case, config, file) -> level and a part of the line, None for no line
        let rows = [
            ("no file", &cfg, HomeRead::Missing, None),
            ("on, for everyone", &cfg, read(good), Some((Level::Ok, "full access without a sign-in"))),
            ("on, for everyone: how to end it", &cfg, read(good), Some((Level::Ok, "sudo linkwatch web home everyone off"))),
            ("on", &cfg, read(&with_key), Some((Level::Ok, "on"))),
            ("off", &cfg, read(&off), None),
            ("a bad MAC", &cfg, read(&good.replace(":01", ":TestNet")), Some((Level::Warn, "home mode is off"))),
            ("a future version", &cfg, read(&good.replace("version = 1", "version = 2")), Some((Level::Warn, "delete web-home.toml"))),
            ("empty", &cfg, read(""), Some((Level::Warn, "home mode is off"))),
            ("no right to read it", &cfg, no_access, Some((Level::Warn, "sudo linkwatch check"))),
            ("bad, web off", &web_off, read(""), None),
        ];
        for (case, cfg, file, want) in rows {
            let line = home_file(cfg, &FileToken::Missing, &file);
            assert_eq!(line.as_ref().map(|l| l.level), want.map(|(level, _)| level), "{case}");
            let (Some(l), Some((_, part))) = (line, want) else { continue };
            let text = format!("{} {}", l.detail, l.fix.as_deref().unwrap_or(""));
            assert!(text.contains(part), "{case}: {text}");
            assert!(!text.contains("TestNet") && !text.contains("00:00:5e") && !text.contains("0123456789abcdef"), "{case}: {text}");
            assert_eq!(text.contains("every device"), case.starts_with("on, for everyone"), "{case}: {text}");
        }
    }

    /// Home mode needs an owner token: without one (the open UI, or only the sign-in page) the line
    /// must not say "on". It must not say "not active" of now either: `check` sees the file, and a running
    /// service keeps its last good token (review 0570 g2).
    #[test]
    fn home_mode_is_on_only_with_an_owner_token() {
        let mut open = Config::default();
        open.web.enabled = true;
        let mut with_token = open.clone();
        with_token.web.token = Some("config-token-0123456789".into());
        let good = FileToken::Good(Secret::new("abcdefghijklmnopqrstuvwxyz".into()));
        let bad = || FileToken::Bad("version = 2 is not supported".into());
        let record = lw_config::home::parse(include_str!("../../../testdata/compat/web-home-v1.toml")).unwrap();
        let needs_token = "needs a web token";
        let rows = [
            ("token in the config", &with_token, bad(), Some((Level::Ok, "on", None))),
            ("token file", &open, good, Some((Level::Ok, "on", None))),
            (
                "no token: the UI is open",
                &open,
                FileToken::Missing,
                Some((Level::Warn, needs_token, Some("make a token: sudo linkwatch web token --new"))),
            ),
            ("bad token file: the UI is locked", &open, bad(), Some((Level::Warn, needs_token, None))),
            ("this user cannot read the token file", &open, FileToken::NoAccess("permission denied".into()), None),
        ];
        for (case, cfg, token, want) in rows {
            let line = home_file(cfg, &token, &HomeRead::Good(record.clone()));
            assert_eq!(line.as_ref().map(|l| l.level), want.map(|(level, ..)| level), "{case}");
            let (Some(l), Some((_, part, fix))) = (line, want) else { continue };
            assert!(l.detail.contains(part), "{case}: {}", l.detail);
            assert_eq!(l.detail.contains("a running service keeps its last good token"), part == needs_token, "{case}: {}", l.detail);
            assert_eq!(l.fix.as_deref(), fix, "{case}");
        }
    }
}
