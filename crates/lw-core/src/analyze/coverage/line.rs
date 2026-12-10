//! The words of the coverage (task 0470, docs/design/not-measured-time.md §4, §5): the finding
//! `f_coverage` and the `## Coverage` table of the Markdown report.

use super::super::Report;
use super::Coverage;
use crate::model::Msg;
use crate::msg;
use std::fmt::Write;

/// A duration as `H:MM:SS`: language-neutral and exact to the second, also past a day
/// (`240:00:00`).
fn hms(s: u64) -> String {
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The coverage line of one path: what was measured, and why the rest was not.
pub fn coverage_msg(iface: &str, c: &Coverage) -> Msg {
    msg!(
        "f_coverage",
        "{iface}: measured {measured} of {span} ({pct}%). Not measured: no link or address {no_link}, no result {no_result}, observer fault {observer}, monitor not running {no_data}.",
        iface = iface,
        measured = hms(c.measured_s),
        span = hms(c.span_s),
        pct = c.measured_pct(),
        no_link = hms(c.no_link_s),
        no_result = hms(c.no_result_s),
        observer = hms(c.observer_s),
        no_data = hms(c.no_data_s)
    )
}

/// The `## Coverage` section: one row per path, always (also with every part 0).
pub(in crate::analyze) fn md_section(r: &Report) -> String {
    let mut s = String::from(
        "## Coverage\n\nAvailability counts only measured time. Time without link, without a result, with an observer fault or without the monitor is not measured: it is neither up nor down.\n\n",
    );
    s.push_str("| iface | measured | no link or address | no result | observer fault | monitor not running | total | measured % |\n");
    s.push_str("|---|---|---|---|---|---|---|---|\n");
    for i in &r.ifaces {
        let c = &i.coverage;
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} | {} | {} | {}% |",
            super::super::markdown::cell(&i.iface),
            hms(c.measured_s),
            hms(c.no_link_s),
            hms(c.no_result_s),
            hms(c.observer_s),
            hms(c.no_data_s),
            hms(c.span_s),
            c.measured_pct()
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_are_hours_minutes_seconds_also_past_a_day() {
        for (s, want) in [(0, "0:00:00"), (59, "0:00:59"), (210, "0:03:30"), (14_400, "4:00:00"), (864_000, "240:00:00")] {
            assert_eq!(hms(s), want);
        }
    }

    #[test]
    fn the_line_names_every_part_also_a_zero_one() {
        let c = Coverage { span_s: 500, measured_s: 290, no_link_s: 210, ..Default::default() };
        assert_eq!(
            coverage_msg("eth0", &c).text,
            "eth0: measured 0:04:50 of 0:08:20 (58%). Not measured: no link or address 0:03:30, no result 0:00:00, observer fault 0:00:00, monitor not running 0:00:00."
        );
    }
}
