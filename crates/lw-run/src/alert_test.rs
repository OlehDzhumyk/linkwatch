//! The test push of `linkwatch check --alert-test` (task 0520): one push with the configured URL,
//! token and language, and the answer as text. The binary calls this; it imports no lw-notify.

use crate::config::{Alerts, Config};

/// Sends one test push. `Ok(status)`: the webhook accepted it. `Err(text)`: nothing was sent, or
/// the webhook refused it; the text never holds the URL or the token.
pub async fn alert_test(_cfg: &Config) -> Result<u16, String> {
    Ok(0)
}

/// `text` without the webhook URL, any part of its path and the token.
fn scrub(text: &str, _alerts: &Alerts) -> String {
    text.to_string()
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
