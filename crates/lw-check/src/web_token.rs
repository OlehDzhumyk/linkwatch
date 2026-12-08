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
        FileToken::Bad(why) => Some(bad_file(why)),
        // The service user (group linkwatch) may read it; this user may not. Never advise --new:
        // it would sign out every device for a file that is good.
        FileToken::NoAccess(why) => Some(item(
            Level::Warn,
            "web token",
            why.clone(),
            Some("run the check with sudo, or as the service user: sudo -u linkwatch linkwatch check"),
        )),
    }
}

/// The reader ends a reason with `; fix: <command>` when the file content is not the problem
/// (mode, owner): that command is the fix. `--new` signs out every device, so it is only the fix
/// when the reader names none.
fn bad_file(why: &str) -> Item {
    let (why, fix) =
        why.rsplit_once("; fix: ").unwrap_or((why, "write a new file: sudo linkwatch web token --new (every device signs in again)"));
    item(Level::Fail, "web token", format!("{why}; the UI shows only the sign-in page, the measurement runs"), Some(fix))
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
            // This user may not read the file (review f1): a warning that says sudo, never --new.
            ("no permission", Config::default(), FileToken::NoAccess("cannot read: permission denied".into()), Some(Level::Warn)),
        ];
        for (case, cfg, file, want) in rows {
            let it = token_file(&cfg, &file, path);
            assert_eq!(it.as_ref().map(|i| i.level), want, "{case}");
            if let Some(i) = it {
                assert!(!i.detail.contains(SECRET) && !i.fix.as_deref().unwrap_or("").contains(SECRET), "{case}");
                assert_eq!(i.fix.is_some(), i.level != Level::Ok, "{case}: a FAIL or WARN line has a fix");
                if case == "no permission" {
                    let fix = i.fix.as_deref().unwrap_or("");
                    assert!(fix.contains("sudo") && !fix.contains("--new"), "{case}: {fix}");
                }
            }
        }
    }

    // Review 0444 follow-up: `--new` signs out every device; a wrong owner needs only `chown`.
    #[cfg(unix)]
    #[test]
    fn a_file_that_root_does_not_own_gets_the_chown_fix() {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let dir = std::env::temp_dir().join(format!("lw-owner-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("web-credentials.toml");
        let text = lw_config::credentials::render(&Secret::new(SECRET.into()), "2026-12-08T10:00:00Z");
        std::fs::write(&path, text).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        // CI may run as root: then give the file to another user.
        if std::fs::metadata(&path).unwrap().uid() == 0 {
            std::os::unix::fs::chown(&path, Some(65534), None).unwrap();
        }
        let it = token_file(&Config::default(), &lw_config::credentials::read(&path), &path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let fix = it.fix.as_deref().unwrap_or("");
        assert_eq!(it.level, Level::Fail);
        assert!(fix.contains(&format!("sudo chown root:linkwatch {}", path.display())), "{fix}");
        assert!(!fix.contains("--new") && !fix.contains(SECRET) && !it.detail.contains(SECRET), "{fix}: {}", it.detail);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_other_users_can_read_gets_the_chmod_fix() {
        use std::os::unix::fs::PermissionsExt as _;
        let path = std::env::temp_dir().join(format!("lw-mode-{}", uuid::Uuid::new_v4()));
        std::fs::write(&path, "version = 1\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        let it = token_file(&Config::default(), &lw_config::credentials::read(&path), &path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(it.level, Level::Fail);
        assert_eq!(it.fix.as_deref(), Some(format!("sudo chmod 0640 {}", path.display()).as_str()), "{}", it.detail);
    }
}
