//! The report commands on the synthetic sessions of the repository: what a person reads first.

use super::{analyze_text, compare_text, support_report_text};
use lw_config::Config;
use lw_support_report::{SupportFormat, SupportOpts};

/// The headline of `synthetic-dual-path`.
const HEADLINE: &str =
    "All paths reached the router but failed beyond it — the ISP hop was not seen, so the line and the internet cannot be told apart.";

/// The synthetic sessions as the data folder: a session argument is then a session id.
fn config() -> Config {
    Config { data_dir: concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/golden").into(), ..Default::default() }
}

fn first_lines(text: &str, n: usize) -> Vec<&str> {
    text.lines().take(n).collect()
}

#[test]
fn analyze_starts_with_the_period_and_the_headline() {
    let out = analyze_text(&config(), Some("synthetic-dual-path".into()), None, false, false).unwrap();
    let period = "Period: 2026-01-15 10:00:00 – 2026-01-15 10:09:59 (0.2 h, times in UTC)";
    assert_eq!(first_lines(&out, 5), ["# linkwatch report", "", period, "", HEADLINE]);
}

/// ADR 0010: one Wi-Fi path names a layer, and the sentence says what it cannot exclude.
#[test]
fn analyze_of_one_path_names_the_layer_and_keeps_the_router_open() {
    let out = analyze_text(&config(), Some("one-path-wifi".into()), None, false, false).unwrap();
    let headline = "On the one path the router and the provider answered, but internet targets timed out. \
                    With one path, the router itself is not excluded.";
    assert_eq!(out.lines().nth(4), Some(headline));
}

#[test]
fn compare_starts_with_the_network_match() {
    let sessions = vec!["synthetic-dual-path".into(), "synthetic-three-paths".into()];
    let out = compare_text(&config(), sessions, 2.0, false, false).unwrap();
    let network = "- Network match confirmed across all 2 sessions (same gateway IP, subnet (gateway MAC unknown)).";
    assert_eq!(first_lines(&out, 5), ["# linkwatch comparison report", "", "## Findings", "", network]);
}

#[test]
fn support_report_starts_with_the_recipient_the_readiness_and_the_headline() {
    let sessions = vec!["synthetic-dual-path".into()];
    let out = support_report_text(&config(), sessions, &SupportOpts::default(), SupportFormat::Text, None, false).unwrap();
    let title = "Network Connection Diagnostic Report — ISP Escalation";
    let readiness = "Evidence readiness: Low confidence / preliminary (ISP Support)";
    assert_eq!(first_lines(&out, 4), [title, readiness, "", HEADLINE]);
}
