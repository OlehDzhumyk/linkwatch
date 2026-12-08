//! The open run of bad ticks of one path and who owns it, as the monitor decides it in the tick
//! (task 0379). The web never decides an origin; it only chooses which origins it lists
//! (`isListed` in the UI file `now.ts`).

use lw_model::HostAlertCause;
use serde::Serialize;

/// Who owns an open run of bad ticks of one path. Only `network` is a network incident:
/// `observer` is the measuring host (a host stall, a driver reset, the interface gone),
/// `own_load` is our own speed test or scan on this path, and `not_in_verdict` is a path that
/// takes no part in the verdict (a cable that is not plugged in) or a live verdict that names no
/// failing layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RunOrigin {
    Network,
    Observer,
    OwnLoad,
    NotInVerdict,
}

/// The open run of bad ticks of one path: its origin and the time that origin began. A change of
/// origin starts a new run, so a run of another origin never hides the network run after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OpenRun {
    pub since: chrono::DateTime<chrono::Utc>,
    pub origin: RunOrigin,
}

impl OpenRun {
    /// The run after a tick whose run has the origin `origin` (`None`: the path is not bad). The
    /// start stays while the origin stays.
    pub fn next(prev: Option<OpenRun>, origin: Option<RunOrigin>, at: chrono::DateTime<chrono::Utc>) -> Option<OpenRun> {
        let origin = origin?;
        Some(match prev {
            Some(p) if p.origin == origin => p,
            _ => OpenRun { since: at, origin },
        })
    }
}

/// The current run of bad ticks of one path by their instant states. It starts earlier than the
/// debounced state turns bad, and a change from one bad state to another does not restart it, as
/// for an episode of the report.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BadRun {
    /// The first bad tick of the run.
    pub start: chrono::DateTime<chrono::Utc>,
    /// The last bad tick with link; a tick without link neither extends nor ends the run.
    pub last_bad: chrono::DateTime<chrono::Utc>,
    /// The run has a bad tick with link, so the report has an episode for it. A wired path
    /// without link has none.
    pub linked: bool,
    /// The first driver reset of the path that counts for this run: its time and cause. Kept, so
    /// a long run does not lose it when the event list drops old events.
    pub reset: Option<(chrono::DateTime<chrono::Utc>, Option<HostAlertCause>)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_moves_only_when_the_origin_changes() {
        let t = |s: i64| chrono::DateTime::from_timestamp(s, 0).unwrap();
        let own = OpenRun::next(None, Some(RunOrigin::OwnLoad), t(10));
        assert_eq!(own, Some(OpenRun { since: t(10), origin: RunOrigin::OwnLoad }));
        assert_eq!(OpenRun::next(own, Some(RunOrigin::OwnLoad), t(11)), own, "same origin: same start");
        let net = OpenRun::next(own, Some(RunOrigin::Network), t(12));
        assert_eq!(net, Some(OpenRun { since: t(12), origin: RunOrigin::Network }), "own load -> network: the start moves");
        assert_eq!(OpenRun::next(net, None, t(13)), None, "the path is fine: no run");
    }
}
