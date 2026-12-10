//! The configuration as `meta.json` stores it. The run compares it with a stored session
//! (`session_choice::same_measurement`); the web and `check` read it back.

use super::*;

/// The configuration as `meta.json` stores it.
pub fn config_json(cfg: &Config) -> serde_json::Value {
    serde_json::to_value(cfg).unwrap_or(serde_json::Value::Null)
}
