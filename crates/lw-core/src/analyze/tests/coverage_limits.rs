//! The limits of docs/LIMITS.md that the Markdown report shows (task 0313). Synthetic data only.
use super::*;

const ONE_PATH: &str = "- Only one path was measured:";
const LONG: &str = "- This session is longer than 30 days.";
const THIRTY_DAYS_S: i64 = 30 * 24 * 3600;

/// Interface name, role and the state of all its samples.
type Path = (&'static str, IfaceRole, PathState);

/// The report of these paths, each with one sample at the start and one `span_s` later.
fn markdown(paths: &[Path], span_s: i64) -> String {
    let t0 = Utc.with_ymd_and_hms(2026, 3, 2, 0, 0, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for ts in [t0, t0 + Duration::seconds(span_s)] {
        for (iface, role, state) in paths {
            a.push(&env(ts, samp(iface, *role, *state, 2.0)));
        }
    }
    to_markdown(&a.finish(&[]))
}

#[test]
fn the_report_shows_only_the_limits_that_apply() {
    let wifi = ("wlo1", IfaceRole::Wifi, PathState::Ok);
    let cable = ("eth0", IfaceRole::Ethernet, PathState::Ok);
    // A configured cable that was never connected measured nothing: it is no second path.
    let no_cable = ("eth0", IfaceRole::Ethernet, PathState::LinkDown);
    // (name, paths, span, one-path line, long-session line)
    let rows: [(&str, &[Path], i64, bool, bool); 7] = [
        ("one path", &[wifi], 60, true, false),
        ("two paths", &[wifi, cable], 60, false, false),
        ("one path and an unplugged cable", &[wifi, no_cable], 60, true, false),
        ("no samples", &[], 0, false, false),
        ("exactly 30 days", &[wifi, cable], THIRTY_DAYS_S, false, false),
        ("30 days and 1 s", &[wifi, cable], THIRTY_DAYS_S + 1, false, true),
        ("one path, 31 days", &[wifi], THIRTY_DAYS_S + 86_400, true, true),
    ];
    for (name, paths, span_s, one_path, long) in rows {
        let md = markdown(paths, span_s);
        assert_eq!(md.contains(ONE_PATH), one_path, "{name}:\n{md}");
        assert_eq!(md.contains(LONG), long, "{name}:\n{md}");
        if one_path || long {
            assert!(md.contains("## Session-wide limits"), "{name}:\n{md}");
        }
    }
}
