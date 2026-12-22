//! The availability rule (tasks 0192, 0261): the one place for the report, the run totals
//! (`summary.json`, the session list) and the support pack.
//!
//! - A tick is measured by the one rule `classify::tick_class` (task 0470): a tick without link
//!   (`classify::is_no_link_tick`) or without a probe result is not measured, and a wired path
//!   without link is never downtime.
//! - Every bad tick counts (`classify::is_bad`), also one that the debounce of the live verdict hides.
//! - The number of a session is that of its lowest measured path. A path with 0 measured ticks
//!   never sets it; a session without a measured path has no number (`None`, never 0).
//! - The report leaves out the ticks of measuring-host (observer) episodes (stage `iface_report`).
//!   A live run cannot find them, so its totals ([`PathTicks`]) count them; the session list shows
//!   the number of the report when the web has built one (docs/ARCHITECTURE.md §3.2).

use super::{IfaceReport, Report};
use crate::classify::{TickClass, has_link, is_bad, tick_class};
use crate::model::{IfaceRole, PathState};

/// The ticks of one path in one run, as the rule counts them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PathTicks {
    /// The path had link in this run.
    pub linked: bool,
    pub measured: u64,
    pub bad: u64,
    /// Ticks without link that take no part (`classify::is_no_link_tick`): seen, not measured.
    pub no_link: u64,
    /// Ticks without a probe result (state `unknown`): seen, not measured, never good.
    pub no_result: u64,
}

impl PathTicks {
    /// One tick: the role of the path, its carrier (`classify::carrier_of`) and its instantaneous (not
    /// debounced) state.
    pub fn add(&mut self, role: IfaceRole, carrier: Option<bool>, state: PathState) {
        self.linked |= has_link(carrier, state);
        match tick_class(role, state, self.linked) {
            TickClass::NoLink => self.no_link += 1,
            TickClass::NoResult => self.no_result += 1,
            TickClass::Measured => {
                self.measured += 1;
                self.bad += u64::from(is_bad(state));
            }
        }
    }

    /// `None` for a path without a measured tick.
    pub fn pct(&self) -> Option<f64> {
        path_pct(self.measured, self.bad)
    }
}

/// The availability in percent of `measured` ticks of which `bad` were bad; `None` without a
/// measured tick.
pub fn path_pct(measured: u64, bad: u64) -> Option<f64> {
    (measured > 0).then(|| 100.0 * (1.0 - bad as f64 / measured as f64))
}

/// The number of a session from the numbers of its paths: the lowest; `None` when no path was
/// measured.
pub fn lowest(paths: impl IntoIterator<Item = Option<f64>>) -> Option<f64> {
    paths.into_iter().flatten().min_by(f64::total_cmp)
}

/// The path that a report shows first: the lowest availability of the paths with measured ticks
/// (`ticks > 0`, observer ticks left out). Of equal paths, the first Wi-Fi path: a healthy cable never
/// hides the radio beside it. The web page has the same rule (`report.ts`, `worstIface`).
pub fn lowest_path(r: &Report) -> Option<&IfaceReport> {
    lowest_of(r.ifaces.iter())
}

/// The Wi-Fi path that the radio numbers of a session come from: [`lowest_path`] of its Wi-Fi paths.
pub fn lowest_wifi_path(r: &Report) -> Option<&IfaceReport> {
    lowest_of(r.ifaces.iter().filter(|i| is_wifi(i)))
}

fn is_wifi(i: &IfaceReport) -> bool {
    i.role == Some(IfaceRole::Wifi)
}

fn lowest_of<'a>(paths: impl Iterator<Item = &'a IfaceReport>) -> Option<&'a IfaceReport> {
    let key = |i: &IfaceReport| (i.availability_pct, i.role);
    paths.filter(|i| i.measured()).min_by(|a, b| lowest_first(key(a), key(b)))
}

/// The order of measured paths by availability and role: the lowest first, and of equal paths
/// Wi-Fi first. The one tie rule of the report and of the run totals (`summary.json`, task 0599).
pub fn lowest_first(a: (f64, Option<IfaceRole>), b: (f64, Option<IfaceRole>)) -> std::cmp::Ordering {
    let not_wifi = |role| role != Some(IfaceRole::Wifi);
    a.0.total_cmp(&b.0).then_with(|| not_wifi(a.1).cmp(&not_wifi(b.1)))
}

/// The number of a report ([`lowest_path`]); `None` when no path was measured.
pub fn session_pct(r: &Report) -> Option<f64> {
    lowest_path(r).map(|i| i.availability_pct)
}

#[cfg(test)]
mod tests {
    use super::*;
    use IfaceRole::{Ethernet, Wifi};
    use PathState::{LanDown, LinkDown, Ok, Unknown, WanDown};

    fn ticks(role: IfaceRole, states: &[(bool, PathState)]) -> PathTicks {
        let mut p = PathTicks::default();
        states.iter().for_each(|&(carrier, s)| p.add(role, Some(carrier), s));
        p
    }

    /// A row: name, role, ticks as (carrier, state), and the measured, bad, no-link and no-result
    /// counts.
    type Row = (&'static str, IfaceRole, &'static [(bool, PathState)], u64, u64, u64, u64);

    #[test]
    fn a_path_is_measured_from_its_first_link_and_every_bad_tick_counts() {
        let rows: [Row; 6] = [
            ("healthy", Ethernet, &[(true, Ok), (true, Ok)], 2, 0, 0, 0),
            ("one bad tick counts", Wifi, &[(true, Ok), (true, WanDown), (true, Ok)], 3, 1, 0, 0),
            ("a Wi-Fi that joins late", Wifi, &[(false, LinkDown), (true, Ok)], 1, 0, 1, 0),
            ("a Wi-Fi that loses its link is down", Wifi, &[(true, Ok), (false, LinkDown)], 2, 1, 0, 0),
            ("a cable without link is never down", Ethernet, &[(true, Ok), (false, LinkDown), (true, LanDown)], 2, 1, 1, 0),
            ("a tick without a result is not measured (task 0470)", Ethernet, &[(true, Unknown), (true, Ok)], 1, 0, 0, 1),
        ];
        for (name, role, states, measured, bad, no_link, no_result) in rows {
            let p = ticks(role, states);
            assert_eq!((p.measured, p.bad, p.no_link, p.no_result), (measured, bad, no_link, no_result), "{name}");
        }
    }

    #[test]
    fn the_session_number_is_the_lowest_measured_path_and_none_without_one() {
        assert_eq!(path_pct(0, 0), None, "no measured tick: no number, never 0");
        assert_eq!(path_pct(4, 1), Some(75.0));
        assert_eq!(lowest([Some(99.0), None, Some(97.5)]), Some(97.5), "a path with 0 ticks does not set it");
        assert_eq!(lowest([None, None]), None);
        let path = |name: &str, ticks, pct| IfaceReport { iface: name.into(), ticks, availability_pct: pct, ..Default::default() };
        let r = Report { ifaces: vec![path("eth1", 0, 0.0), path("eth0", 100, 99.0), path("wlo1", 100, 98.0)], ..Default::default() };
        assert_eq!(lowest_path(&r).map(|i| i.iface.as_str()), Some("wlo1"));
        assert_eq!(session_pct(&r), Some(98.0), "the unmeasured eth1 with 0.0 % does not set it");
        assert_eq!(session_pct(&Report { ifaces: vec![path("eth1", 0, 0.0)], ..Default::default() }), None);
    }
}
