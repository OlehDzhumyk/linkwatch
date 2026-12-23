//! The canary health mark (task 0435, docs/design/canary-mark-and-stats.md §1.3 and §2.2): is the
//! measuring host in a state to judge the network at this moment? The one place of this rule.
//!
//! The canary is the measuring host. Its answer is worth trusting only while the host is well:
//! readiness at the start was not `NO-GO`, the tick was on time, no host alert is near, and (for a
//! report) the Observer Trust is not `polluted`.
//!
//! Two inputs, one rule:
//! - [`live`]: the Now view and the outage alert. The tick never computes Observer Trust.
//! - [`report`]: the report, the statistics data (daily summary) and the mark lookup. It is
//!   [`live`] plus Observer Trust `polluted`.
//!
//! A host alert is a point event: it has no clear. It counts when it falls from
//! [`HOST_NEAR_BEFORE_S`] before the time to [`HOST_NEAR_AFTER_S`] after it, the analyzer's near
//! window (`analyze::stages::windows`), both ends included. For a span (an outage in the daily
//! summary) the window runs from before its start to after its end, as the analyzer's does for an
//! episode.
//!
//! No new verdict, cause or attribution: the mark says whether to trust an answer, never what
//! the network did. A surface that shows a [`CanaryHealth::NotHealthy`] mark blames no network.

use crate::analyze::{HOST_NEAR_AFTER_S, HOST_NEAR_BEFORE_S, TrustLevel};
use crate::model::StartReadiness;
use chrono::{DateTime, Duration, Utc};

/// Why the canary is not healthy. When several facts hold, the first of this order is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Readiness at the start of the run was `NO-GO`: the run started with a blocking item.
    ReadinessNoGo,
    /// The tick ran late or long (`LiveVerdict::host_stalled`): the probes can have timed out on
    /// the host.
    HostStalled,
    /// A host alert (driver reset, throttling, low memory, ...) is in the near window.
    HostAlert,
    /// Observer Trust of the report is `polluted` (report input only).
    ObserverPolluted,
}

impl Reason {
    /// The stable code: the key of the words in every language, and the value stored in the daily
    /// summary.
    pub const fn code(self) -> &'static str {
        match self {
            Reason::ReadinessNoGo => "readiness_no_go",
            Reason::HostStalled => "host_stalled",
            Reason::HostAlert => "host_alert",
            Reason::ObserverPolluted => "observer_polluted",
        }
    }

    /// The reason of a stored `code`; `None` for a code that this version does not know.
    pub fn from_code(code: &str) -> Option<Self> {
        [Reason::ReadinessNoGo, Reason::HostStalled, Reason::HostAlert, Reason::ObserverPolluted].into_iter().find(|r| r.code() == code)
    }
}

/// The mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanaryHealth {
    /// Readiness was `GO` or `GO WITH CAVEATS` and no fact says otherwise.
    Healthy,
    /// At least one fact says the host cannot be trusted now. Never a network blame.
    NotHealthy(Reason),
    /// No fact says otherwise, but the readiness at the start is not recorded (a session from
    /// before this event, or a level that this version does not know): neither healthy nor not
    /// healthy. A surface says "canary health unknown" and keeps its other answer as it is.
    Unknown,
}

impl CanaryHealth {
    /// The mark names a reason to distrust the answer.
    pub const fn is_not_healthy(self) -> bool {
        matches!(self, CanaryHealth::NotHealthy(_))
    }
}

/// The facts of one moment that the rule reads. Plain values: the caller finds them.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    /// The time of the answer: the tick (live), or the start of the outage (report).
    pub at: DateTime<Utc>,
    /// The end of the span that the answer covers: `at` for a tick, the end of an outage.
    pub until: DateTime<Utc>,
    /// The readiness event at the start of the run that holds `at`; `None` when none was written.
    pub readiness: Option<StartReadiness>,
    /// A tick from `at` to `until` was marked as a host stall.
    pub host_stalled: bool,
    /// The times of the `HostAlert` events of the session, any order.
    pub host_alerts: &'a [DateTime<Utc>],
}

impl<'a> Facts<'a> {
    /// The facts of one tick: the span is the tick itself.
    pub fn tick(at: DateTime<Utc>, readiness: Option<StartReadiness>, host_stalled: bool, host_alerts: &'a [DateTime<Utc>]) -> Self {
        Self { at, until: at, readiness, host_stalled, host_alerts }
    }
}

/// A host alert at `alert` is near the span `from..=to` (the analyzer's near window, ends included).
pub fn host_alert_near(alert: DateTime<Utc>, from: DateTime<Utc>, to: DateTime<Utc>) -> bool {
    alert >= from - Duration::seconds(HOST_NEAR_BEFORE_S) && alert <= to + Duration::seconds(HOST_NEAR_AFTER_S)
}

/// The mark for the Now view and the outage alert: no Observer Trust (the tick never computes it).
pub fn live(f: &Facts<'_>) -> CanaryHealth {
    judge(f, false)
}

/// The mark for a report, the statistics data and the mark lookup: [`live`], and Observer Trust
/// `polluted` is not healthy. It holds for the whole report: in a polluted session every answer
/// has the mark.
pub fn report(f: &Facts<'_>, trust: TrustLevel) -> CanaryHealth {
    judge(f, trust == TrustLevel::Polluted)
}

/// The mark of a whole session, for the report surfaces that show one mark for it: the readiness
/// at the start and Observer Trust. The facts of one moment (host alerts, a host stall) belong to
/// an answer at a time, so the daily summary and the mark lookup give them to [`report`].
pub fn session(readiness: Option<StartReadiness>, trust: TrustLevel) -> CanaryHealth {
    let at = DateTime::<Utc>::default();
    report(&Facts::tick(at, readiness, false, &[]), trust)
}

fn judge(f: &Facts<'_>, polluted: bool) -> CanaryHealth {
    let reason = if f.readiness == Some(StartReadiness::NoGo) {
        Some(Reason::ReadinessNoGo)
    } else if f.host_stalled {
        Some(Reason::HostStalled)
    } else if f.host_alerts.iter().any(|a| host_alert_near(*a, f.at, f.until)) {
        Some(Reason::HostAlert)
    } else if polluted {
        Some(Reason::ObserverPolluted)
    } else {
        None
    };
    match (reason, f.readiness) {
        (Some(r), _) => CanaryHealth::NotHealthy(r),
        (None, Some(StartReadiness::Go | StartReadiness::GoWithCaveats)) => CanaryHealth::Healthy,
        (None, _) => CanaryHealth::Unknown,
    }
}

/// Does an outage count as network-caused for the bundle budget (ADR 0018 D2 rule 3)? `verdict`:
/// the live verdict that the outage had at its end; `health`: the [`live`] mark over the outage,
/// with the span from its onset to its end.
///
/// - `Some(true)`: the verdict names one network layer and the canary is healthy.
/// - `Some(false)`: the canary is not healthy, or the verdict is `all_ok` (no layer).
/// - `None` (not known; a reader keeps it first, as network-caused): the health is unknown, or the
///   verdict names no single layer (`mixed`, `router_or_beyond`, `single_path`, `unknown`).
pub fn network_caused(verdict: crate::model::Verdict, health: CanaryHealth) -> Option<bool> {
    use crate::model::Verdict as V;
    if health.is_not_healthy() || verdict == V::AllOk {
        return Some(false);
    }
    let layer = matches!(
        verdict,
        V::WifiProblem | V::WiredProblem | V::RouterProblem | V::LineProblem | V::InternetProblem | V::UpstreamProblem | V::Dns
    );
    (layer && health == CanaryHealth::Healthy).then_some(true)
}

impl CanaryHealth {
    /// The stored form of the mark (`DailyCanary`, also the bundle `live.canary`); `None` for
    /// [`CanaryHealth::Unknown`].
    pub fn stored(self) -> Option<crate::model::daily_summary::DailyCanary> {
        match self {
            CanaryHealth::Healthy => Some(crate::model::daily_summary::DailyCanary { healthy: true, reason: None }),
            CanaryHealth::NotHealthy(r) => Some(crate::model::daily_summary::DailyCanary { healthy: false, reason: Some(r.code().into()) }),
            CanaryHealth::Unknown => None,
        }
    }
}
