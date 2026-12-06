//! The verdict of the running monitor with its one-path fact: one value from the tick to every
//! surface (ADR 0010, task 0322).

use crate::Verdict;
use serde::Serialize;

/// The verdict of the running monitor, and whether exactly one path takes part in it
/// (`classify::one_path`). The monitor decides both in the same tick and holds them together over
/// late ticks, so every surface shows the same caveat as the alert (task 0317).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LiveVerdict {
    pub verdict: Verdict,
    pub one_path: bool,
}

impl LiveVerdict {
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
            let one = LiveVerdict { verdict, one_path: true };
            assert_eq!(one.router_not_excluded(), verdict.provable_by_one_path(), "{verdict:?}");
            assert!(!LiveVerdict { verdict, one_path: false }.router_not_excluded(), "{verdict:?} of two paths");
        }
    }
}
