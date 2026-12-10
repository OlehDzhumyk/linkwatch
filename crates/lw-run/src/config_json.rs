//! The configuration as `meta.json` stores it. The run compares it with a stored session
//! (`session_choice::same_measurement`); the web and `check` read it back.

use super::*;

/// The configuration as `meta.json` stores it: each secret replaced by `<hidden>`
/// ([`Config::redacted`], task 0497 f3), so a session folder sent for a bug report sends no token.
/// The secrets are in no measurement key, so a stored session still compares as before.
pub fn config_json(cfg: &Config) -> serde_json::Value {
    serde_json::to_value(cfg.redacted()).unwrap_or(serde_json::Value::Null)
}
