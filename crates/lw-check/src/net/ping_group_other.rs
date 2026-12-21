//! Another OS than Linux has no ping group range. The check reads nothing and says nothing.

/// Always `None`: nothing was read.
pub(super) fn read() -> Option<(String, u32, bool)> {
    None
}
