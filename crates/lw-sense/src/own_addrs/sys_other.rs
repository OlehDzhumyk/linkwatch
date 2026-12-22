//! The pair of `sys.rs` for a system whose addresses linkwatch does not read yet: not known.

use super::Raw;

pub(super) fn addresses() -> Option<Vec<Raw>> {
    None
}
