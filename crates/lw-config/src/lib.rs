//! linkwatch configuration (ADR 0007): the TOML file, its defaults and its validation.
//! Depends only on the shared types (lw-model).

mod config;
pub mod credentials;
pub mod guests;
pub mod home;
mod redacted;
mod service_file;
pub mod toml_text;

pub use config::*;
pub use redacted::HIDDEN;

#[cfg(test)]
mod compat_tests;
#[cfg(test)]
mod config_error_tests;
#[cfg(test)]
mod credentials_tests;
#[cfg(test)]
mod example_tests;
#[cfg(test)]
mod guests_tests;
#[cfg(test)]
mod home_tests;
// Task 0431.
pub mod evidence;
