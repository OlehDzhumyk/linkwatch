//! The commands of the binary that are more than one call: they load sessions through
//! `lw_session::load`, call a library crate and print. They hold no rule.

pub(crate) mod calibrate;
pub(crate) mod reports;
#[cfg_attr(not(test), expect(dead_code, reason = "red test commit: main calls it in the next commits"))]
pub(crate) mod web_approve;
pub(crate) mod web_token;
pub(crate) mod wire;
