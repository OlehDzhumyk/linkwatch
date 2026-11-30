//! linkwatch shared types (ADR 0007): the on-disk records, message codes and small pure helpers.
//! The lowest crate of the workspace: no IO, no clock, no other linkwatch crate.
#![forbid(unsafe_code)]

pub mod classify_cfg;
mod model;
mod msg;
mod net;
mod radio;

pub use classify_cfg::Classify;
pub use model::*;
pub use msg::{Msg, texts};
pub use net::subnet_cidr;
pub use radio::freq_to_channel;
