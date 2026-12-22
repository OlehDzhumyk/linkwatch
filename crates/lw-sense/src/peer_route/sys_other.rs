//! The pair of `sys.rs` for a system whose routes linkwatch does not read yet: no answer, so no access.

pub(super) fn ask(_request: &[u8]) -> Option<Vec<u8>> {
    None
}

pub(super) fn name_of(_index: u32) -> Option<String> {
    None
}
