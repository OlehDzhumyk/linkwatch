//! The test push of `linkwatch check --alert-test` (task 0520): one push with the configured URL,
//! token and language, and the answer as text. The binary calls this; it imports no lw-notify.

use crate::config::Config;

/// Why no push goes while `[alerts] enabled = false`: a user who runs the command wants to know.
const ALERTS_OFF: &str = "alerts.enabled = false: no test push sent (set enabled = true in [alerts])";
/// Why no push goes in a build without the cargo feature `alerts`.
#[cfg(not(feature = "alerts"))]
const NO_FEATURE: &str = "this build has no alerts feature: alerts are not built in, no test push sent";

/// Sends one test push. `Ok(status)`: the webhook accepted it. `Err(text)`: nothing was sent, or
/// the webhook refused it; the text never holds the URL or the token.
pub async fn alert_test(cfg: &Config) -> Result<u16, String> {
    if !cfg.alerts.enabled {
        return Err(ALERTS_OFF.into());
    }
    send(&cfg.alerts).await
}

#[cfg(feature = "alerts")]
async fn send(alerts: &crate::config::Alerts) -> Result<u16, String> {
    use crate::notify;
    let msg =
        notify::AlertMsg { key: "alert-test".into(), title: title(alerts.lang).into(), body: body(alerts.lang).into(), urgent: false };
    notify::post_alert(alerts, &msg).await.map_err(|e| scrub(&e.to_string(), alerts))
}

#[cfg(not(feature = "alerts"))]
async fn send(_alerts: &crate::config::Alerts) -> Result<u16, String> {
    Err(NO_FEATURE.into())
}

/// The title and the body in the language of `[alerts] lang`.
#[cfg(feature = "alerts")]
fn title(lang: crate::config::AlertLang) -> &'static str {
    match lang {
        crate::config::AlertLang::En => "linkwatch: test alert",
        crate::config::AlertLang::Uk => "linkwatch: тестове сповіщення",
    }
}

#[cfg(feature = "alerts")]
fn body(lang: crate::config::AlertLang) -> &'static str {
    match lang {
        crate::config::AlertLang::En => "This is a test push from `linkwatch check --alert-test`. If you read it, alerts work.",
        crate::config::AlertLang::Uk => {
            "Це тестове сповіщення від `linkwatch check --alert-test`. Якщо ви його бачите, сповіщення працюють."
        }
    }
}

/// `text` without the webhook URL, its path and the token: an error text of a lower layer must not
/// carry what the user keeps secret.
#[cfg(feature = "alerts")]
fn scrub(text: &str, alerts: &crate::config::Alerts) -> String {
    let mut out = text.to_string();
    if let Some(url) = alerts.webhook_url.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
        out = out.replace(url, "<webhook>");
        // The path `/` names no topic: to replace it would change each slash of the text.
        if let Some(target) = crate::config::parse_webhook_url(url).ok().filter(|t| t.path != "/") {
            out = out.replace(target.path.as_str(), "<path>");
        }
    }
    match alerts.bearer_token.as_deref().filter(|t| !t.is_empty()) {
        Some(token) => out.replace(token, "<token>"),
        None => out,
    }
}

#[cfg(all(test, feature = "alerts"))]
#[path = "alert_test_tests.rs"]
mod tests;

#[cfg(all(test, not(feature = "alerts")))]
mod no_feature_tests {
    use super::*;

    #[tokio::test]
    async fn a_build_without_alerts_sends_no_push_and_says_so() {
        let mut c = Config::default();
        c.alerts.enabled = true;
        c.alerts.webhook_url = Some("http://127.0.0.1:9/topic".into());
        let err = alert_test(&c).await.expect_err("no feature, no push");
        assert!(err.contains("alerts feature"), "{err}");
    }
}
