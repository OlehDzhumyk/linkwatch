//! The local CVE verdict: does a known CVE affect the firmware that this router runs now?
//! Spec: `docs/CVE-ANALYZER.md`. Pure code, built in every build: no clock, no file, no socket.
//!
//! Unknown is the default. A version that the code cannot compare, or a record that it does not
//! read completely, never gives "not affected".

pub mod products;
pub mod records;
pub mod types;
pub mod version;
