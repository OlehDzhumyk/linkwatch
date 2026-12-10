//! The config as `linkwatch config` shows it (release security review should 4): every secret
//! value replaced, so a pasted output gives away no token.

use crate::Config;

/// The text that takes the place of a secret value.
pub const HIDDEN: &str = "<hidden>";

impl Config {
    /// A copy with each secret that is set replaced by [`HIDDEN`]. An absent secret stays absent.
    pub fn redacted(&self) -> Self {
        let mut c = self.clone();
        let secrets = [&mut c.web.token, &mut c.alerts.bearer_token, &mut c.alerts.webhook_url, &mut c.router.nvd_api_key];
        for value in secrets.into_iter().flatten() {
            *value = HIDDEN.into();
        }
        c
    }
}
