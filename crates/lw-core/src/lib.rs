//! linkwatch pure core (ADR 0001, 0007): per-tick path states (`classify`), the session analysis
//! (`analyze`), what a person reads first (`verdict`), the multi-session comparison
//! (`compare`) and the rules of a support pack (`pack_rules`). No IO, no clock, no tokio: time and
//! data come in as arguments. The crate depends only on lw-model, so an import of a service,
//! adapter or extension does not compile.
#![deny(unreachable_pub)]

pub mod analyze;
pub mod classify;
pub mod compare;
pub mod home_network;
pub mod limits;
pub mod locale;
pub mod pack_rules;
pub mod target_network;
pub mod verdict;

// The shared types live in lw-model; `crate::model::..` and `crate::msg!` keep the paths they had
// in the root crate.
use lw_model as model;
use lw_model::msg;

// Task 0428: the mark lookup. Declared here (append-only root) so `analyze/mod.rs` keeps its lines;
// the file stays in `analyze/`.
#[path = "analyze/marks.rs"]
pub mod marks;
// Review 0428 r1 f3: the "Marks" table of the Markdown report; root-declared for the same reason.
#[path = "analyze/markdown/marks.rs"]
pub mod report_marks;
// Task 0432: the escalation rule of the readiness advisor (docs/ADVISOR.md, "after incidents").
pub mod advisor;
