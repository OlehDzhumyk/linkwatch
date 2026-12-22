//! The local CVE verdict: does a known CVE affect the firmware that this router runs now?
//! Spec: `docs/CVE-ANALYZER.md`. Pure code, built in every build: no clock, no file, no socket.
//!
//! Unknown is the default. A version that the code cannot compare, or a record that it does not
//! read completely, never gives "not affected".

mod applies;
mod fix;
pub(crate) mod limits;
pub mod products;
pub mod records;
#[cfg(test)]
pub(crate) mod test_util;
pub mod types;
pub mod verdict;
pub mod version;

pub use verdict::{assess, no_product};
