//! linkwatch alerts extension (ADR 0007). With the feature `alerts`: an optional non-blocking
//! HTTP/HTTPS ntfy alert dispatcher with a cooldown (`on.rs`). Without it: the same API
//! that drops the alerts (`off.rs`), so `run` has one code path.

// `crate::config::..` and `crate::tls::..` keep the paths they had in the root crate.
use lw_config as config;
#[cfg(feature = "alerts")]
use lw_tls as tls;

#[cfg(feature = "alerts")]
mod limits;
#[cfg(feature = "alerts")]
mod local_prefixes;
#[cfg(not(feature = "alerts"))]
mod off;
#[cfg(feature = "alerts")]
mod on;
#[cfg(feature = "alerts")]
mod redact;
#[cfg(feature = "alerts")]
mod title;
#[cfg(feature = "alerts")]
mod tls_host;

#[cfg(not(feature = "alerts"))]
pub use off::*;
#[cfg(feature = "alerts")]
pub use on::*;
#[cfg(feature = "alerts")]
#[cfg(test)]
mod log_tests;
#[cfg(feature = "alerts")]
#[cfg(test)]
mod push_tests;
