//! The `outage` bundle trigger of the live run (ADR 0018 D2 rule 1).
//!
//! The tick loop feeds it the ticks of an open incident; at the watch clear (end + 60 s,
//! [`crate::tick`]'s open-incident step) it gives one [`Trigger`] for the store. It reads only
//! values in memory and calls two pure lw-core rules: no file work and no analysis. A second
//! outage within the 60 s keeps the first onset, so it makes one bundle.

use crate::live::Live;
use crate::model::{EvidenceKind, EvidenceLive, LiveVerdict, StartReadiness, Verdict};
use chrono::{DateTime, TimeDelta, Utc};
use lw_core::analyze::{HOST_NEAR_AFTER_S, HOST_NEAR_BEFORE_S};
use lw_core::classify;
use lw_core::verdict::canary_health::{self, Facts};
use lw_store::evidence::{BUNDLE_MIN_OUTAGE_S, Trigger};
use std::collections::BTreeSet;

// The list leaves out an alert only when no window of a mark can see the difference. The shortest
// window is the one of a single moment: the Now mark (`tick::verdict_track`) and a person's mark
// (`mark_intake`). An outage, in its alert and in its bundle, has the same edges around a span.
const _: () = assert!(lw_live::HOST_ALERT_THIN_S <= HOST_NEAR_BEFORE_S + HOST_NEAR_AFTER_S);

/// What the ticks of one open incident showed.
#[derive(Debug, Default)]
pub(crate) struct BundleTask {
    /// The interfaces with a bad state in a failing tick.
    paths: BTreeSet<String>,
    /// The live verdict of the last failing tick: the verdict the outage had at its end.
    verdict: Option<Verdict>,
    /// A tick from the onset to the clear was a host stall.
    stalled: bool,
}

/// The facts of the run that the health mark reads at the end.
#[derive(Debug, Default)]
pub(crate) struct RunFacts {
    pub readiness: Option<StartReadiness>,
    pub host_alerts: Vec<DateTime<Utc>>,
}

impl BundleTask {
    /// One tick while an incident is open. `bad`: the interfaces with a bad state in this tick.
    pub(crate) fn see(&mut self, live: LiveVerdict, bad: impl IntoIterator<Item = String>) {
        if live.failing() {
            self.verdict = Some(live.verdict);
            self.paths.extend(bad);
        }
        self.stalled |= live.host_stalled;
    }

    /// The incident `onset..end` closed: the trigger when it lasted at least
    /// [`BUNDLE_MIN_OUTAGE_S`]. Starts empty for the next incident.
    pub(crate) fn finish(&mut self, onset: DateTime<Utc>, end: DateTime<Utc>, run: &RunFacts) -> Option<Trigger> {
        let me = std::mem::take(self);
        if end - onset < TimeDelta::seconds(BUNDLE_MIN_OUTAGE_S) {
            return None;
        }
        let facts = Facts { at: onset, until: end, readiness: run.readiness, host_stalled: me.stalled, host_alerts: &run.host_alerts };
        let health = canary_health::live(&facts);
        let network_caused = me.verdict.and_then(|v| canary_health::network_caused(v, health));
        let live = EvidenceLive { verdict: me.verdict, canary: health.stored(), network_caused };
        Some(Trigger { kind: EvidenceKind::Outage, onset, end, paths: me.paths.into_iter().collect(), network_caused, live: Some(live) })
    }
}

/// The interfaces of the live snapshot with a bad state (`classify::is_bad`) now.
pub(crate) fn bad_paths(live: &Live) -> Vec<String> {
    live.read(|s| s.ifaces.values().filter(|i| i.state.is_some_and(classify::is_bad)).map(|i| i.name.clone()).collect())
}

/// The readiness of the run (`LiveSnapshot::readiness`, the value the tick reads: task 0481 f6)
/// and the host alert times of their own list: other events cannot push one out (task 0753).
pub(crate) fn run_facts(live: &Live) -> RunFacts {
    live.read(|s| RunFacts { readiness: s.readiness, host_alerts: s.host_alerts.iter().collect() })
}

#[cfg(test)]
#[path = "bundle_task_tests.rs"]
mod tests;
