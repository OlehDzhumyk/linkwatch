//! linkwatch sensing adapters (ADR 0007): active probes (`probe`), interface link state (`link`),
//! Wi-Fi over nl80211 (`wifi`), measuring-host health (`host`), LAN device counts (`lan`) and the
//! host's monotonic and boot clocks (`clock`).
//! The crate depends only on lw-model, so an import of a service, a surface, the store or an
//! extension does not compile.
#![deny(unreachable_pub)]
// The other systems have no reads yet (docs/design/platform-seam.md), so nothing calls the parsers.
#![cfg_attr(not(target_os = "linux"), expect(dead_code, reason = "the parsers of the Linux reads have no caller on this system"))]

// Windows has no code that uses `nix` yet; the dependency stays for every system (design 3.1).
#[cfg(windows)]
use nix as _;

pub mod clock;
pub mod counters;
pub mod host;
pub mod lan;
pub mod lease;
pub mod link;
pub mod own_addrs;
pub mod peer_route;
pub mod probe;
pub mod resolvers;
pub mod resolvers6;
pub mod run_counters;
pub mod wifi;

// The shared types live in lw-model; `crate::model::..` keeps the path it had in the root crate.
use lw_model as model;

// Task 0421.
pub mod rtnl_events;

// Task 0424.
pub mod sentinels;

// Task 0423.
pub mod journal;

// Task 0220.
pub mod reset_watch;
// Task 0219.
mod power;
mod tunnel;

// Task 0752.
pub mod budget;

// Task 0426.
pub mod managers;

// Task 0662.
pub mod adapter_id;

// Task 0650.
pub mod tx_watchdog;
