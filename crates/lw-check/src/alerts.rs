//! The `check` line of the push alerts (task 0520, docs/design/canary-mark-and-stats.md §2.3). It
//! reads the config only: it sends nothing. It names the host of `webhook_url` and never the path
//! (an ntfy topic can be the only secret of a push) and never the token.

use super::{Level, Line, item};
use crate::text::alerts as t;
use lw_config::{AlertDigest, Alerts, Config, parse_webhook_url};

/// The alerts item of `cfg`.
pub(crate) fn item_of(cfg: &Config) -> Line {
    line(&cfg.alerts)
}

fn line(a: &Alerts) -> Line {
    let name = || t::ALERTS_NAME.p();
    if !a.enabled {
        let digest = match a.digest {
            AlertDigest::Off => return item(Level::Info, name(), t::ALERTS_OFF.p(), None),
            AlertDigest::Weekly => "weekly",
            AlertDigest::Monthly => "monthly",
        };
        return item(Level::Warn, name(), t::ALERTS_DIGEST_OFF.arg("digest", digest), Some(t::ALERTS_DIGEST_OFF_FIX.p()));
    }
    let url = a.webhook_url.as_deref().map(str::trim).filter(|u| !u.is_empty());
    let Some(url) = url else {
        return item(Level::Warn, name(), t::ALERTS_NO_URL.p(), Some(t::ALERTS_NO_URL_FIX.p()));
    };
    match parse_webhook_url(url) {
        Ok(target) => item(Level::Ok, name(), t::ALERTS_ON.arg("host", target.host), None),
        Err(_) => item(Level::Warn, name(), t::ALERTS_BAD_URL.p(), Some(t::ALERTS_BAD_URL_FIX.p())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lang, render};

    /// Fixture values: a topic path and a token that must never reach a line.
    const PATH: &str = "topic-path-fixture";
    const TOKEN: &str = "token-fixture-value";

    fn alerts(enabled: bool, url: Option<&str>, digest: AlertDigest) -> Alerts {
        Alerts { enabled, webhook_url: url.map(Into::into), bearer_token: Some(TOKEN.into()), digest, ..Alerts::default() }
    }

    /// One row of the table: the name of the row, the config, the level, a text of the detail
    /// and a text of the fix (`None`: no fix line).
    type Row<'a> = (&'a str, Alerts, Level, &'a str, Option<&'a str>);

    #[test]
    fn the_alerts_line_per_state() {
        let ok_url = format!("https://ntfy.example.com:8443/{PATH}");
        let ip_url = format!("http://192.0.2.7:9000/{PATH}");
        let wrong_scheme = format!("ftp://ntfy.example.com/{PATH}");
        let with_login = format!("https://user:{TOKEN}@ntfy.example.com/{PATH}");
        let invalid = "not a valid http:// or https:// address";
        let rows: Vec<Row> = vec![
            ("off", alerts(false, None, AlertDigest::Off), Level::Info, "off: no push is sent", None),
            ("off with a url set", alerts(false, Some(&ok_url), AlertDigest::Off), Level::Info, "off: no push is sent", None),
            ("on", alerts(true, Some(&ok_url), AlertDigest::Off), Level::Ok, "on: pushes go to ntfy.example.com", None),
            ("on, plain address", alerts(true, Some(&ip_url), AlertDigest::Weekly), Level::Ok, "on: pushes go to 192.0.2.7", None),
            (
                "digest weekly while off",
                alerts(false, Some(&ok_url), AlertDigest::Weekly),
                Level::Warn,
                "digest = \"weekly\"",
                Some("alerts.enabled = true"),
            ),
            (
                "digest monthly while off, no url",
                alerts(false, None, AlertDigest::Monthly),
                Level::Warn,
                "digest = \"monthly\"",
                Some("alerts.digest = \"off\""),
            ),
            ("on, no url", alerts(true, None, AlertDigest::Off), Level::Warn, "alerts.webhook_url is not set", Some("ntfy topic")),
            ("on, blank url", alerts(true, Some("  "), AlertDigest::Weekly), Level::Warn, "is not set", Some("alerts.webhook_url")),
            ("on, wrong scheme", alerts(true, Some(&wrong_scheme), AlertDigest::Off), Level::Warn, invalid, Some("https://<host>/<topic>")),
            ("on, login in the url", alerts(true, Some(&with_login), AlertDigest::Off), Level::Warn, invalid, Some("without a login")),
        ];
        for (row, a, level, text, fix) in rows {
            let l = line(&a);
            assert_eq!(l.level, level, "{row}");
            assert!(l.detail.contains(text), "{row}: {}", l.detail);
            assert_eq!(l.name, "alerts", "{row}");
            match fix {
                Some(f) => assert!(l.fix.as_deref().is_some_and(|x| x.contains(f)), "{row}: {:?}", l.fix),
                None => assert!(l.fix.is_none(), "{row}: {:?}", l.fix),
            }
        }
    }

    /// The path of the URL and the token are in no language, no line and no fix.
    #[test]
    fn a_line_never_shows_the_path_or_the_token() {
        let urls = [
            format!("https://ntfy.example.com/{PATH}"),
            format!("http://ntfy.example.com:8080/{PATH}?auth={TOKEN}"),
            format!("ftp://ntfy.example.com/{PATH}"),
            format!("https://user:{TOKEN}@ntfy.example.com/{PATH}"),
            PATH.to_string(),
        ];
        let states = [(true, AlertDigest::Off), (true, AlertDigest::Weekly), (false, AlertDigest::Monthly), (false, AlertDigest::Off)];
        for url in &urls {
            for (enabled, digest) in states {
                let l = line(&alerts(enabled, Some(url), digest));
                for lang in [Lang::En, Lang::Uk] {
                    let out = render(&[l.localized(lang)], lang);
                    for secret in [PATH, TOKEN] {
                        assert!(!out.contains(secret), "enabled {enabled}, {lang:?}: a secret in the line\n{out}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_line_reads_in_ukrainian() {
        let uk = line(&alerts(false, None, AlertDigest::Weekly)).localized(Lang::Uk);
        assert_eq!(uk.name, "сповіщення");
        assert!(uk.detail.contains("дайджест не надсилається") && uk.detail.contains("digest = \"weekly\""), "{}", uk.detail);
        let out = render(&[uk], Lang::Uk);
        assert!(out.starts_with("WARN "), "the level tags stay: {out}");
        assert!(out.contains("виправлення: задайте alerts.enabled = true"), "{out}");
        let on = line(&alerts(true, Some("https://ntfy.example.com/x"), AlertDigest::Off)).localized(Lang::Uk);
        assert_eq!(on.detail, "увімкнено: push надсилається на ntfy.example.com");
    }
}
