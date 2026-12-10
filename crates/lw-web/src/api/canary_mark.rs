//! The canary health mark of a report, as the web API sends it (task 0435). The rule is
//! `verdict::canary_health`; this type only names its answer for the UI. `cargo test` writes its
//! TypeScript declarations to `src/web/ui/src/api/`.

use crate::verdict::canary_health::{self, CanaryHealth};
use serde::Serialize;

/// Whether the measuring host (the canary) could be trusted for this session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub(crate) enum CanaryState {
    Healthy,
    NotHealthy,
    /// No fact against the host, but the readiness at the start is not recorded.
    Unknown,
}

/// The mark. A surface that shows `not_healthy` blames no network.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct CanaryMark {
    pub state: CanaryState,
    /// Why the canary is not healthy: a code of `canary_health::Reason`. The UI says it in its own
    /// language (`report.canary.reason.<code>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reason: Option<String>,
}

impl CanaryMark {
    /// The mark of a whole session: the readiness at its start and its Observer Trust.
    pub(crate) fn of_session(rep: &crate::analyze::Report) -> Self {
        Self::from(canary_health::session(rep.readiness, rep.observer_trust.level))
    }
}

impl From<CanaryHealth> for CanaryMark {
    fn from(h: CanaryHealth) -> Self {
        match h {
            CanaryHealth::Healthy => Self { state: CanaryState::Healthy, reason: None },
            CanaryHealth::NotHealthy(r) => Self { state: CanaryState::NotHealthy, reason: Some(r.code().into()) },
            CanaryHealth::Unknown => Self { state: CanaryState::Unknown, reason: None },
        }
    }
}
