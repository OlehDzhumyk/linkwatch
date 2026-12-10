//! linkwatch shared types (ADR 0007): the on-disk records, message codes and small pure helpers.
//! The lowest crate of the workspace: no IO, no clock, no other linkwatch crate.

pub mod classify_cfg;
mod dns_class;
pub mod limits;
mod live_verdict;
mod model;
mod msg;
mod net;
mod radio;
pub mod storage_cfg;
pub mod stored_line;

pub use classify_cfg::Classify;
pub use dns_class::{ClassTally, DnsAnswer, DnsClass, DnsClassCounts};
pub use live_verdict::LiveVerdict;
pub use model::*;
pub use msg::{Msg, texts};
pub use net::{as_v4, subnet_cidr};
pub use radio::freq_to_channel;
pub use storage_cfg::Storage;
pub use stored_line::{LineHead, Unread};

// Task 0326 (ADR 0013).
pub mod retention_cfg;
pub use retention_cfg::{Retention, RetentionClock, RetentionDeletion, RetentionEvent, RetentionRule};

// Task 0326 round 2c (ADR 0013 D6).
pub mod daily_summary;
pub use daily_summary::{DailyRead, DailySummary};

// Task 0428: the mark request and its one check. Declared here so `model.rs` keeps its lines.
#[path = "model/mark.rs"]
pub mod mark;
pub use mark::{Mark, MarkRefusal, MarkRequest, MarkSource, check_mark_input, mark_id, mark_limits};
