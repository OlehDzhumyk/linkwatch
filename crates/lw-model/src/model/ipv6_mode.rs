//! `[targets] ipv6` (task 0228, ADR 0012 addendum).

use serde::{Deserialize, Serialize};

/// `[targets] ipv6` (task 0228, ADR 0012): probe IPv6 on a path that has a usable global IPv6
/// address (`auto`), or never send an IPv6 probe (`off`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Ipv6Mode {
    #[default]
    Auto,
    Off,
}
