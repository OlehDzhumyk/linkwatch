//! The trust step of `compare` (rule M15, docs/INCIDENT-ATTRIBUTION.md section 10): a polluted
//! observer cannot confirm an incident. `caution` is tolerated. The level is the one of
//! `Report::observer_trust`; a session with no sign of a host problem is `clean`.
//!
//! - An incident that only polluted observers saw is `not_confirmed`: no finding counts it.
//! - When a clean observer measured at that time, the incident also leaves the numbers of the
//!   polluted points, and a polluted point is never ranked.
//! - With no clean observer at all, the numbers stay as measured (removing them would make a
//!   polluted point look good) and the comparison has a blind.

use super::{CompareReport, SessionRow};
use crate::analyze::attribution::{BlindCause, Element};
use crate::analyze::{Episode, Report, SessionBlind, SessionResult, TrustLevel};
use std::collections::{BTreeMap, BTreeSet};

/// The detail text of a `not_confirmed` incident.
pub(super) const NOT_CONFIRMED: &str = "only polluted observer(s) failed: not confirmed by a clean observer";

/// The polluted sessions (by index) and what a clean observer did not see.
pub(super) struct Trust<'a> {
    /// Measured sessions with a polluted observer. Empty with one session: nothing is compared.
    pub polluted: BTreeSet<usize>,
    /// Per polluted session: the number of removed incidents and their episodes.
    removed: BTreeMap<usize, (u32, Vec<&'a Episode>)>,
}

impl<'a> Trust<'a> {
    pub(super) fn of(sessions: &[SessionResult]) -> Self {
        let polluted = sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| sessions.len() > 1 && SessionRow::measures(&s.report) && s.report.observer_trust.level == TrustLevel::Polluted)
            .map(|(i, _)| i)
            .collect();
        Self { polluted, removed: BTreeMap::new() }
    }

    /// One of these sessions is not polluted.
    pub(super) fn has_clean<'i>(&self, sessions: impl IntoIterator<Item = &'i usize>) -> bool {
        sessions.into_iter().any(|i| !self.polluted.contains(i))
    }

    /// Takes one incident, which a clean observer measured and did not see, out of its points.
    pub(super) fn remove(&mut self, items: &[(usize, &'a Episode)]) {
        let points: BTreeSet<usize> = items.iter().map(|(i, _)| *i).collect();
        for i in points {
            let (incidents, episodes) = self.removed.entry(i).or_default();
            *incidents += 1;
            episodes.extend(items.iter().filter(|(j, _)| *j == i).map(|(_, ep)| *ep));
        }
    }

    /// Corrects the rows of the polluted points and says what the comparison cannot claim.
    pub(super) fn apply(&self, rep: &mut CompareReport, sessions: &[SessionResult]) {
        if self.polluted.is_empty() {
            return;
        }
        if !rep.sessions.iter().enumerate().any(|(i, r)| r.measured && !self.polluted.contains(&i)) {
            no_clean_observer(rep);
            return;
        }
        for &i in &self.polluted {
            let mut incidents = 0;
            if let Some((n, episodes)) = self.removed.get(&i) {
                incidents = *n;
                discount(&mut rep.sessions[i], &sessions[i].report, episodes);
            }
            rep.say(crate::msg!(
                "cf_polluted",
                "{label}: Observer Trust is polluted, so this point is not ranked. {n} incident(s) that a clean observer did not see are not confirmed and not counted.",
                label = sessions[i].label,
                n = incidents
            ));
        }
    }
}

fn no_clean_observer(rep: &mut CompareReport) {
    let msg = crate::msg!(
        "sb_no_clean_observer",
        "No clean observer: Observer Trust is polluted on every point. The comparison names no worse point and no network fault."
    );
    rep.blinds.push(SessionBlind { element: Element::Network, by: BlindCause::ObserverPolluted, share_pct: 100.0, msg: msg.clone() });
    rep.say(msg);
}

/// Removes `episodes` from the numbers of the row's path, as the analyzer removes the episodes that
/// the host explains: from the counts, and their ticks from the measured and the bad ticks.
fn discount(row: &mut SessionRow, report: &Report, episodes: &[&Episode]) {
    let Some(path) = report.ifaces.iter().find(|i| i.iface == row.iface) else { return };
    let (mut outages, mut micro, mut ticks) = (0, 0, 0u64);
    for ep in episodes.iter().filter(|e| e.iface == row.iface) {
        if ep.duration_s <= report.micro_max_s {
            micro += 1;
        } else {
            outages += 1;
        }
        ticks += u64::from(ep.ticks);
    }
    row.outages = row.outages.saturating_sub(outages);
    row.micro_drops = row.micro_drops.saturating_sub(micro);
    if row.hours > 1e-4 {
        row.outages_per_h = f64::from(row.outages) / row.hours;
        row.micro_per_h = f64::from(row.micro_drops) / row.hours;
    }
    if ticks > 0 {
        let bad = path.ticks as f64 * (1.0 - path.availability_pct / 100.0);
        let left = path.ticks.saturating_sub(ticks);
        row.availability_pct = if left > 0 { 100.0 * (1.0 - (bad - ticks as f64).max(0.0) / left as f64) } else { 100.0 };
    }
}
