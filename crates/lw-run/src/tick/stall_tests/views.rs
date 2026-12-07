//! Task 0364: the rows of the views table (`tasks/0364-stall-mark-in-the-live-verdict.md`,
//! "Views per tick"). The headline of each tick (`verdict::headline` of the live verdict) is the
//! stall view exactly on the ticks of the row; the alerts stay as in the 0343 table. Debounce 3,
//! `min_outage_s` 10.

use super::table::{alerts, seq};
use super::*;

/// The ticks that show the stall view: `[from, to)` ranges. Every other tick shows its layer or
/// `AllOk`. On every tick the stall view is the mark with a failing verdict (one rule).
fn views(id: &str, run: &Run, stalled: &[(usize, usize)]) {
    for (i, ((verdict, mark), view)) in run.shown.iter().zip(&run.stall_view).enumerate() {
        let want = stalled.iter().any(|(from, to)| (*from..*to).contains(&i));
        assert_eq!(*view, want, "{id}: tick {i}: {:?}", run.shown);
        let failing = !matches!(verdict, Verdict::AllOk | Verdict::Unknown);
        assert_eq!(*view, *mark && failing, "{id}: tick {i}: the view is not the mark of a failing verdict");
    }
}

const END: usize = usize::MAX;
const WIFI_HS: &str = "outage:wifi_problem:host_stalled";

#[test]
fn h1_a_pinned_wifi_layer_shows_the_stall_view() {
    let run = live(3, &seq(&[(&[WIFI_DEAD], 3), (&[STALL], 3), (&[WIFI_DEAD, WIFI_DEAD, STALL], 10)]));
    views("H1", &run, &[(12, END)]);
    alerts("H1", &run, &[(12, WIFI_HS, false)]);
}

#[test]
fn h1b_a_long_stall_in_a_confirmed_outage_shows_the_stall_view_until_the_mark_clears() {
    let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL], 8), (&[DEAD], 20)]));
    views("H1b", &run, &[(10, 17)]);
    alerts("H1b", &run, &[(12, "outage:router_problem:host_stalled", false), (27, "outage:router_problem", true)]);
}

/// Q3: `AllOk` at 36 with the mark still set has no caveat.
#[test]
fn h2_all_ok_with_the_mark_still_set_has_no_caveat() {
    let run = live(3, &seq(&[(&[STALL, STALL, STALL, OK, OK], 6), (&[STALL], 3), (&[DEAD], 1), (&[OK], 10)]));
    views("H2", &run, &[(9, 36)]);
    assert!(run.shown[36].1, "H2: the mark is still set at 36");
}

#[test]
fn h2b_a_late_recovery_ends_the_stall_view() {
    let run = live(3, &seq(&[(&[WIFI_DEAD], 3), (&[STALL], 3), (&[WIFI_DEAD, WIFI_DEAD, STALL], 2), (&[WIFI_DEAD], 1), (&[LATE_OK], 100)]));
    views("H2b", &run, &[(12, 18)]);
    alerts("H2b", &run, &[(12, WIFI_HS, false), (18, "outage:recovery", false)]);
}

/// The 0363 row (R31): since task 0363 the flapping outage has no mark, so no stall view.
#[test]
fn h3_a_flapping_outage_on_time_shows_its_layer() {
    let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL, DEAD, OK, DEAD, OK], 10)]));
    views("H3", &run, &[]);
}

#[test]
fn h4_a_stall_with_paths_up_or_with_probes_timed_out_on_the_host() {
    let run = live(3, &[LATE_OK; 20]);
    views("H4a", &run, &[]);
    assert!(run.alerts.is_empty(), "H4a: {:?}", run.alerts);
    let run = live(3, &seq(&[(&[STALL], 6), (&[OK], 10)]));
    views("H4b", &run, &[(5, 8)]);
    assert!(run.alerts.is_empty(), "H4b: {:?}", run.alerts);
}

/// A session of one path (`wlo1`). `UP1`: the gateway answers, the internet is dead.
#[test]
fn h5_one_path_shows_the_stall_view_without_the_router_caveat() {
    const UP1: T = T { wifi: false, gw_only: true, ..OK };
    let one = [("wlo1", IfaceRole::Wifi)];
    let run = live_on(&one, 3, &seq(&[(&[UP1], 3), (&[STALL], 3), (&[UP1, UP1, STALL], 10)]), 10);
    assert_eq!(run.shown[2], (Verdict::UpstreamProblem, false), "H5: {:?}", run.shown);
    views("H5", &run, &[(12, END)]);
    alerts("H5", &run, &[(12, "outage:upstream_problem:host_stalled", false)]);
    let run = live_on(&one, 3, &seq(&[(&[STALL], 6), (&[OK], 10)]), 10);
    assert_eq!(run.shown[5], (Verdict::SinglePath, true), "H5b: {:?}", run.shown);
    views("H5b", &run, &[(5, 8)]);
}

/// Invariant 2: a real outage on on-time ticks shows its layer with no caveat on any tick.
#[test]
fn i2_an_outage_on_time_with_sparse_late_ticks_has_no_caveat() {
    let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL, DEAD, DEAD, DEAD, DEAD], 10)]));
    views("I2", &run, &[]);
    alerts("I2", &run, &[(12, "outage:router_problem", true)]);
    let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL], 1), (&[DEAD], 4), (&[STALL], 1), (&[DEAD], 20)]));
    views("I2b", &run, &[]);
    alerts("I2b", &run, &[(12, "outage:router_problem", true)]);
}
