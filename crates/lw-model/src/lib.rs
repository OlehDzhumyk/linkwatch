//! linkwatch shared types (ADR 0007): the on-disk records, message codes and small pure helpers.
//! The lowest crate of the workspace: no IO, no clock, no other linkwatch crate.

pub mod catalogue;
pub mod classify_cfg;
mod dns_class;
mod iface_alias;
mod ipv4_scope;
pub mod limits;
mod live_verdict;
mod model;
mod msg;
mod net;
mod radio;
mod redact;
mod redact_ip;
mod redact_mac;
mod redact_scope;
mod redact_shown;
mod redact_ssid;
#[cfg(test)]
mod redact_tests;
pub mod storage_cfg;
pub mod stored_line;

pub use classify_cfg::Classify;
pub use dns_class::{ClassTally, DnsAnswer, DnsClass, DnsClassCounts};
pub use iface_alias::{alias_mac_names, alias_names, iface_alias, mac_form_prefix};
pub use ipv4_scope::Ipv4Scope;
pub use live_verdict::LiveVerdict;
pub use model::*;
// Review 0226 f7: re-exports of `model` modules that are not about evidence; here, as model.rs is at
// its line limit.
pub use model::{ipv6_mode::Ipv6Mode, log_fact::LogFact, log_fact::LogNotSeen, log_fact::LogTemplate};
pub use model::{probe::ProbeResult, probe::host_ms_step, readiness::StartReadiness};
pub use msg::{Msg, texts};
pub use net::{as_v4, fill_mac, group_mac, known_mac, mac_octets, mac_text, names_device, subnet_cidr};
pub use radio::freq_to_channel;
pub use redact::{Audience, MaskedValue, mask_text, masked_values};
pub use redact_scope::Ipv6Scope;
pub use storage_cfg::Storage;
pub use stored_line::{LineHead, Unread};

// Task 0326 (ADR 0013).
pub mod retention_cfg;
pub use retention_cfg::{Retention, RetentionClock, RetentionDeletion, RetentionEvent, RetentionRule};

// Task 0326 round 2c (ADR 0013 D6).
pub mod daily_summary;
pub use daily_summary::{DailyRead, DailySummary};

// Task 0426: network manager signals (D-Bus).
mod manager_event;
pub use manager_event::{ManagerChange, ManagerEvent, ManagerNotSeen, ManagerSource, ManagerState};
// Task 0225: the public address of a path as a salted hash.
mod public_addr;
pub use public_addr::{PublicAddrClass, PublicAddrEvent, PublicAddrSource};
// Task 0570: the record and the facts of home mode.
mod home;
pub use home::{HomeFacts, HomePath, HomeRecord, MAX_DECLINED, MAX_HOME_SSIDS, OwnAddr, PeerRoute, WifiPassword};
// Task 0626: which signals the platform of a session gives (ADR 0024).
mod signals;
pub use signals::{Platform, Signal, SignalMissing, SignalSet};
// Task 0662: which adapter, driver and kernel measured a path.
mod adapter_id;
pub use adapter_id::AdapterId;
// Task 0184: the base `Sample` of the tests of every crate.
#[cfg(any(test, feature = "test-util"))]
pub mod test_util;
