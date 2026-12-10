//! linkwatch configuration (ADR 0007): the TOML file, its defaults and its validation.
//! Depends only on the shared types (lw-model).

mod config;
pub mod credentials;
pub mod guests;

pub use config::*;

#[cfg(test)]
mod compat_tests;
#[cfg(test)]
mod credentials_tests;
#[cfg(test)]
mod guests_tests;
// Task 0431.
pub mod evidence;
