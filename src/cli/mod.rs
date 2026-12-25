//! The commands of the binary that are more than one call: they load sessions through
//! `lw_session::load`, call a library crate and print. They hold no rule.

pub(crate) mod alert_test;
pub(crate) mod calibrate;
pub(crate) mod reports;
pub(crate) mod service_config;
pub(crate) mod start_check;
#[cfg(test)]
pub(crate) mod test_log;
pub(crate) mod web_approve;
pub(crate) mod web_down;
pub(crate) mod web_guests;
pub(crate) mod web_home;
pub(crate) mod web_open;
pub(crate) mod web_token;
pub(crate) mod wire;
// Task 0431.
pub(crate) mod level;
// Task 0427 part b.
pub(crate) mod evidence;
// Task 0428.
pub(crate) mod mark;
