//! The verdict of the running monitor with its one-path fact and its host-stall mark: one value
//! from the tick to every surface (ADR 0010, tasks 0322, 0364).

use crate::Verdict;
use serde::Serialize;

/// The verdict of the running monitor, and whether exactly one path takes part in it
/// (`classify::one_path`). The monitor decides both in the same tick and holds them together over
/// late ticks, so every surface shows the same caveat as the alert (task 0317).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LiveVerdict {
    pub verdict: Verdict,
    pub one_path: bool,
    /// The host-stall mark of the same tick (`OverrunHold::host_stalled` in `lw-run`): the
    /// verdict can come from a stall of the measuring host. The same fact as the alert that names
    /// the host (task 0364). A surface reads [`LiveVerdict::host_stall_caveat`], not this field.
    pub host_stalled: bool,
    /// Only some of the failing paths prove the layer (`classify::part_proven`, ADR 0027).
    pub part_proven: bool,
}

impl LiveVerdict {
    /// A verdict of a tick without the host-stall mark.
    pub const fn new(verdict: Verdict, one_path: bool) -> Self {
        Self { verdict, one_path, host_stalled: false, part_proven: false }
    }

    /// The verdict names a failure ([`Verdict::names_failure`]).
    pub fn failing(self) -> bool {
        self.verdict.names_failure()
    }

    /// A surface that shows this verdict shows the stall view: the measuring host stalled, and
    /// the layer is not confirmed as a network fault (task 0364). Only a failing verdict: a good
    /// verdict cannot be faked by a late tick (owner Q3). The one place of this rule.
    pub fn host_stall_caveat(self) -> bool {
        self.host_stalled && self.failing()
    }

    /// The verdict is a layer that one path alone proves: a surface that shows it says that the
    /// router itself is not excluded (ADR 0010). The one place of this rule.
    pub fn router_not_excluded(self) -> bool {
        self.one_path && self.verdict.provable_by_one_path()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_layer_that_one_path_proves_alone_does_not_exclude_the_router() {
        for verdict in Verdict::ALL {
            let one = LiveVerdict::new(verdict, true);
            assert_eq!(one.router_not_excluded(), verdict.provable_by_one_path(), "{verdict:?}");
            assert!(!LiveVerdict::new(verdict, false).router_not_excluded(), "{verdict:?} of two paths");
        }
    }

    /// Task 0364: the stall view only for a failing verdict with the mark.
    #[test]
    fn only_a_failing_verdict_with_the_mark_has_the_stall_caveat() {
        for verdict in Verdict::ALL {
            let failing = verdict.names_failure();
            let marked = LiveVerdict { host_stalled: true, ..LiveVerdict::new(verdict, false) };
            assert_eq!(marked.host_stall_caveat(), failing, "{verdict:?}");
            assert!(!LiveVerdict::new(verdict, true).host_stall_caveat(), "{verdict:?} without the mark");
        }
    }
}
