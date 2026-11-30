//! linkwatch configuration (ADR 0007): the TOML file, its defaults and its validation.
//! Depends only on the shared types (lw-model).
#![forbid(unsafe_code)]

mod config;

pub use config::*;
