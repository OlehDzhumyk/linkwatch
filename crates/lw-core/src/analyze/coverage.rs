//! What the data of one session cannot show (docs/LIMITS.md). A limit is a note for the reader:
//! it names no cause and changes no verdict, so it is no [`SessionBlind`](super::SessionBlind).
//! The time that each path did not measure is its [`Coverage`] (task 0470).

mod line;
mod parts;

pub use line::coverage_msg;
pub(super) use line::md_section;
pub use parts::Coverage;
pub(super) use parts::{CoverageTicks, span_s};

use super::Report;
use super::limits::LONG_SESSION_DAYS;
use crate::model::Msg;
use crate::msg;

/// The limits of docs/LIMITS.md that apply to this report, for the Markdown report and the
/// support pack.
pub fn coverage_limits(r: &Report) -> Vec<Msg> {
    let mut out = Vec::new();
    // One path that measured, as the headline counts it: a path without a probe is no second one.
    if r.ifaces.iter().filter(|i| i.measured()).count() == 1 {
        out.push(msg!(
            "sb_one_path",
            "Only one path was measured: linkwatch cannot tell a fault of the router from a fault of this link (Wi-Fi radio or cable)."
        ));
    }
    if r.hours > f64::from(LONG_SESSION_DAYS) * 24.0 {
        out.push(msg!(
            "sb_long_session",
            "This session is longer than {days} days. linkwatch does not support sessions that long yet.",
            days = LONG_SESSION_DAYS
        ));
    }
    out
}
