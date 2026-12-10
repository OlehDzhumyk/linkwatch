//! IPv4 probes that failed on the host (ADR 0012 rule 7, task 0500): not loss, not measured.

use super::Answers;

/// The answers of one path in a tick that the sample may record, and whether the tick can be
/// classified at all.
pub(super) struct Kept {
    pub(super) answers: Answers,
    pub(super) measured: bool,
}

/// RED stub: keeps every answer (the behaviour on master).
pub(super) fn drop_local(a: Answers) -> Kept {
    Kept { answers: a, measured: true }
}

#[cfg(test)]
#[path = "local_error_tests.rs"]
mod tests;
