//! Property tests of the cross-path verdict (task G7). The table test `verdict_for_every_pair_of_states`
//! fixes the answers for two paths; these tests cover one to three paths and any role.

use crate::classify::verdict;
use crate::model::{IfaceRole, PathState};
use proptest::prelude::*;

/// The input space is small (27 pairs of role and state per path), so 256 cases take no time; the suite must
/// stay fast.
fn config() -> ProptestConfig {
    ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() }
}

fn any_role() -> impl Strategy<Value = IfaceRole> {
    prop_oneof![Just(IfaceRole::Wifi), Just(IfaceRole::Ethernet), Just(IfaceRole::Other)]
}

fn any_state() -> impl Strategy<Value = PathState> {
    prop_oneof![
        Just(PathState::Ok),
        Just(PathState::Degraded),
        Just(PathState::LinkDown),
        Just(PathState::NoIp),
        Just(PathState::LanDown),
        Just(PathState::IspDown),
        Just(PathState::WanDown),
        Just(PathState::DnsDown),
        Just(PathState::Unknown),
    ]
}

fn paths() -> impl Strategy<Value = Vec<(IfaceRole, PathState)>> {
    prop::collection::vec((any_role(), any_state()), 1..=3)
}

proptest! {
    #![proptest_config(config())]

    /// The verdict is defined for every combination of states and one to three paths: it never
    /// panics.
    #[test]
    fn the_verdict_is_total(states in paths(), isp_known in any::<bool>()) {
        let _ = verdict(&states, isp_known);
    }

    /// The paths have no order: the interface list may come in any order (netlink order differs
    /// between boots), and the verdict stays the same.
    #[test]
    fn the_verdict_does_not_depend_on_the_order_of_the_paths(states in paths(), isp_known in any::<bool>(), seed in any::<u64>()) {
        let mut shuffled = states.clone();
        let n = shuffled.len();
        // A seeded rotation and swap reach every order of three paths over many seeds.
        shuffled.rotate_left((seed % n as u64) as usize);
        if n > 1 && seed % 2 == 1 {
            shuffled.swap(0, n - 1);
        }
        prop_assert_eq!(verdict(&states, isp_known), verdict(&shuffled, isp_known));
    }
}
