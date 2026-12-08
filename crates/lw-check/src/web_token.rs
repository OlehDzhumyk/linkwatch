//! The `check` line for the web token file (task 0440, docs/design/web-token.md §2.9): `FAIL` with
//! a fix when the file exists but gives no token. It never shows the secret.

use crate::{Item, Level, item};
use lw_config::Config;
use lw_config::credentials::FileToken;
use std::path::Path;

/// None when the file does not matter (web off, config token) or does not exist (as before 0440).
pub(crate) fn token_file(cfg: &Config, file: &FileToken, path: &Path) -> Option<Item> {
    if !cfg.web.enabled || cfg.web.token.is_some() {
        return None;
    }
    match file {
        FileToken::Missing => None,
        FileToken::Good(_) => Some(item(Level::Ok, "web token", format!("from {}", path.display()), None)),
        FileToken::Bad(why) => Some(item(
            Level::Fail,
            "web token",
            format!("{why}; the UI shows only the sign-in page, the measurement runs"),
            Some("write a new file: sudo linkwatch web token --new (every device signs in again)"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_config::credentials::Secret;

    const SECRET: &str = "abcdefghijklmnopqrstuvwxyz";

    #[test]
    fn a_bad_file_fails_with_a_fix_and_no_line_shows_the_secret() {
        let path = Path::new("/etc/linkwatch/web-credentials.toml");
        let good = FileToken::Good(Secret::new(SECRET.into()));
        let bad = FileToken::Bad("version = 2 is not supported".into());
        let mut with_token = Config::default();
        with_token.web.token = Some("config-token-0123456789".into());
        // (case, config, file) -> level of the line, None for no line
        let rows = [
            ("no file", Config::default(), FileToken::Missing, None),
            ("good file", Config::default(), good.clone(), Some(Level::Ok)),
            ("bad file", Config::default(), bad.clone(), Some(Level::Fail)),
            ("config token wins", with_token.clone(), bad, None),
            ("config token, good file", with_token, good, None),
        ];
        for (case, cfg, file, want) in rows {
            let it = token_file(&cfg, &file, path);
            assert_eq!(it.as_ref().map(|i| i.level), want, "{case}");
            if let Some(i) = it {
                assert!(!i.detail.contains(SECRET) && !i.fix.as_deref().unwrap_or("").contains(SECRET), "{case}");
                assert_eq!(i.fix.is_some(), i.level == Level::Fail, "{case}: a FAIL line has a fix");
            }
        }
    }
}
