//! The trust step of `compare` (rule M15, docs/INCIDENT-ATTRIBUTION.md section 10): a polluted
//! observer cannot confirm an incident and cannot deny one. `caution` is tolerated. The level is the
//! one of `Report::observer_trust`; a session with no sign of a host problem is `clean`.
//!
//! - An incident that only polluted observers saw is `not_confirmed`: no finding counts it and it
//!   corrects no cause (`one_path::reconcile`).
//! - A polluted point that stayed up is no witness: no incident lists it as unaffected or counts it,
//!   so it corrects no cause (`cluster::correlate`, `pack_rules::wifi_only_episodes`). Its cable
//!   names no Wi-Fi-only outage (`kind::of`).
//! - A polluted point confirms no Wi-Fi-only fault in the support pack, also not with its own cable
//!   (`pack_rules::wifi_only_episodes`).
//! - A polluted point is never ranked. Its numbers stay as measured: no real outage is hidden, and
//!   the comparison agrees with the report of the session.
//! - With no clean observer at all, the comparison also has a blind.

use super::{CompareReport, CorrelatedKind, SessionRow};
use crate::analyze::attribution::{BlindCause, Element};
use crate::analyze::{SessionBlind, SessionResult, TrustLevel};
use std::collections::BTreeSet;

/// Whether `s`, one of `points` sessions, is a polluted point: it confirms no fault and is no witness
/// for another point. One session alone is compared with nothing, so its report stands as it is.
pub(crate) fn is_polluted(s: &SessionResult, points: usize) -> bool {
    points > 1 && s.report.observer_trust.level == TrustLevel::Polluted
}

/// The detail text of a `not_confirmed` incident.
pub(super) const NOT_CONFIRMED: &str = "only polluted observer(s) failed: not confirmed by a clean observer";

/// The measured sessions with a polluted observer, by index. Empty with one session: nothing is
/// compared.
pub(super) struct Trust {
    polluted: BTreeSet<usize>,
}

impl Trust {
    pub(super) fn of(sessions: &[SessionResult]) -> Self {
        let polluted = sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| SessionRow::measures(&s.report) && is_polluted(s, sessions.len()))
            .map(|(i, _)| i)
            .collect();
        Self { polluted }
    }

    /// The session at `i` is not polluted.
    pub(super) fn is_clean(&self, i: usize) -> bool {
        !self.polluted.contains(&i)
    }

    /// One of these sessions is not polluted.
    pub(super) fn has_clean<'i>(&self, sessions: impl IntoIterator<Item = &'i usize>) -> bool {
        sessions.into_iter().any(|&i| self.is_clean(i))
    }

    /// Marks the rows of the polluted points and says what the comparison cannot claim.
    pub(super) fn apply(&self, rep: &mut CompareReport) {
        for &i in &self.polluted {
            rep.sessions[i].not_ranked = true;
        }
        if self.polluted.is_empty() {
            return;
        }
        if !rep.sessions.iter().any(|r| r.measured && !r.not_ranked) {
            no_clean_observer(rep);
            return;
        }
        for &i in &self.polluted {
            let label = rep.sessions[i].label.clone();
            let unconfirmed =
                rep.correlated.iter().filter(|c| c.kind == CorrelatedKind::NotConfirmed && c.affected.contains(&label)).count();
            rep.say(crate::msg!(
                "cf_polluted",
                "{label}: Observer Trust is polluted, so this point is not ranked. Its numbers are as measured. Incidents that no clean observer confirmed: {n}.",
                label = label,
                n = unconfirmed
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
