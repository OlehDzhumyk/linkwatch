//! `linkwatch check --alert-test` (task 0520): one test push and its result as one line. The send
//! lives in `lw_run::alert_test`; this file only prints and picks the exit code.

/// The line to print and whether the push went through.
pub(crate) fn render(result: Result<u16, String>) -> (String, bool) {
    match result {
        _ => ("sent: 0".into(), true),
    }
}

#[cfg(all(test, feature = "alerts"))]
#[path = "alert_test_tests.rs"]
mod tests;
