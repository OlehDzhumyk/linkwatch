//! linkwatch sensing adapters (ADR 0007): active probes (`probe`), interface link state (`link`),
//! Wi-Fi over nl80211 (`wifi`), measuring-host health (`host`) and LAN device counts (`lan`).
//! The crate depends only on lw-model, so an import of a service, a surface, the store or an
//! extension does not compile.
#![forbid(unsafe_code)]
#![deny(unreachable_pub)]

pub mod host;
pub mod lan;
pub mod link;
pub mod probe;
pub mod wifi;

// The shared types live in lw-model; `crate::model::..` keeps the path it had in the root crate.
use lw_model as model;
