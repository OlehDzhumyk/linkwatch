//! The pair of `sys.rs` for a system whose sentinels linkwatch does not read yet: nothing is there,
//! so each state is unknown and in `not_seen`.

use std::path::{Path, PathBuf};

pub(crate) fn text(_file: &Path) -> Option<String> {
    None
}

pub(super) fn entries(_dir: &Path) -> Option<Vec<PathBuf>> {
    None
}

pub(crate) fn exists(_file: &Path) -> bool {
    false
}

pub(crate) fn link_name(_link: &Path) -> Option<String> {
    None
}

/// Unknown, not "no interface": the kernel is not asked.
pub(crate) fn egress() -> Option<Vec<String>> {
    None
}

/// Portable code, so the Linux CI runs this test, on a host that has all of these.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_read_gives_a_value() {
        let lo = Path::new("/sys/class/net/lo");
        assert_eq!((entries(lo), exists(lo), link_name(lo)), (None, false, None));
        assert_eq!((text(&lo.join("operstate")), egress()), (None, None), "the kernel is not asked: not an empty list");
    }
}
