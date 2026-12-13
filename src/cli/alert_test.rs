//! `linkwatch check --alert-test` (task 0520): one test push and its result as one line. The send
//! lives in `lw_run::alert_test`; this file only prints and picks the exit code.

/// The line to print and whether the push went through.
pub(crate) fn render(result: Result<u16, String>) -> (String, bool) {
    match result {
        Ok(status) => (format!("sent: {status}"), true),
        Err(text) => (format!("failed: {text}"), false),
    }
}

/// Sends the push, prints one line. `false`: the push failed (the exit code of `check` is 1).
pub(crate) async fn run(cfg: &lw_config::Config) -> bool {
    let (line, ok) = render(lw_run::alert_test(cfg).await);
    println!("{line}");
    ok
}

#[cfg(all(test, feature = "alerts"))]
#[path = "alert_test_tests.rs"]
mod tests;
