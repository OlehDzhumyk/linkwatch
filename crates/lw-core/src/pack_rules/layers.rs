//! The network incidents of a pack by the layer they blame (task 0380).

use crate::analyze::{Episode, SessionResult, network_incidents};
use crate::compare::{SessionRow, is_polluted};
use crate::model::Verdict;

/// The sessions that the pack counts: no polluted point, the rule of [`counted_episodes`]. For what
/// reads more than the episodes of a session: the pack headline, the evening signs (task 0413), the
/// load drops, the RTT inputs and the cable of the evening ask (task 0415), and the cable and its
/// health for the fault rules and the readiness (task 0416).
pub fn counted_sessions(sessions: &[SessionResult]) -> impl Iterator<Item = &SessionResult> {
    sessions.iter().filter(move |s| !is_polluted(s, sessions.len()))
}

/// The pack has sessions and [`counted_sessions`] keeps none: the pack headline says that no point
/// can confirm a fault (task 0414).
#[must_use]
pub fn every_point_polluted(sessions: &[SessionResult]) -> bool {
    !sessions.is_empty() && counted_sessions(sessions).next().is_none()
}

/// Some point is polluted (so it measured: `is_polluted`), and the sessions that [`counted_sessions`]
/// keeps measured nothing: the pack headline says that only busy or faulty points measured, not
/// that no path was measured (task 0453). False when no point is polluted, when every point is
/// (`every_point_polluted` has its own sentence), and when a counted point has data.
#[must_use]
pub fn only_polluted_measured(sessions: &[SessionResult]) -> bool {
    let polluted = sessions.iter().any(|s| is_polluted(s, sessions.len()));
    polluted && !every_point_polluted(sessions) && !counted_sessions(sessions).any(|s| SessionRow::measures(&s.report))
}

/// The episodes of each session that the pack counts, in session order (the position stays the
/// index of the session): none of a polluted point (`compare::is_polluted`, rule M15, task 0412).
/// A polluted point neither confirms nor denies, so no layer count and no ask quotes its outages.
/// Feed [`LayerIncidents::from_sessions`] and [`super::AskTimes::from_sessions`] from here.
pub fn counted_episodes(sessions: &[SessionResult]) -> impl Iterator<Item = &[Episode]> {
    sessions.iter().map(move |s| if is_polluted(s, sessions.len()) { &[][..] } else { s.report.episodes.as_slice() })
}

/// How many network incidents of all sessions blame each layer. The source is the one list
/// `analyze::network_incidents` of the final episodes, which the ask evidence
/// ([`super::AskTimes`]) reads too. So a rule and the text of an ask cannot count two sets. The
/// counts of the report are not read: they come from before the last stages, and the one-path
/// correction (`compare::one_path`) moves them per episode, not per incident. An incident of the
/// measuring host, of our own load or with no network-caused episode is not here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayerIncidents([u32; Verdict::ALL.len()]);

/// The causes of network incidents, one value per incident.
impl FromIterator<Verdict> for LayerIncidents {
    fn from_iter<I: IntoIterator<Item = Verdict>>(causes: I) -> Self {
        let mut out = Self::default();
        causes.into_iter().for_each(|v| out.0[v as usize] += 1);
        out
    }
}

impl LayerIncidents {
    /// `sessions`: all episodes of each session, sorted by start, as the report keeps them.
    pub fn from_sessions<'a>(sessions: impl IntoIterator<Item = &'a [Episode]>) -> Self {
        sessions.into_iter().flat_map(network_incidents).map(|(cause, _)| cause).collect()
    }

    /// The incidents that blame `v`.
    #[must_use]
    pub fn of(&self, v: Verdict) -> u32 {
        self.0[v as usize]
    }

    /// All network incidents.
    #[must_use]
    pub fn total(&self) -> u32 {
        self.0.iter().sum()
    }

    /// The incidents beyond the router that the provider's ask covers. Not `internet_problem`:
    /// the ISP hop answered.
    #[must_use]
    pub fn isp(&self) -> u32 {
        self.of(Verdict::LineProblem) + self.of(Verdict::UpstreamProblem)
    }

    /// The incidents of every layer beyond the router (`Verdict::is_beyond_router`).
    #[must_use]
    pub fn beyond_router(&self) -> u32 {
        Verdict::ALL.into_iter().filter(|v| v.is_beyond_router()).map(|v| self.of(v)).sum()
    }
}
