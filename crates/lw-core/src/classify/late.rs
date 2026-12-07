//! The host was late in a tick: the one rule of the live hold (`run::tick::overrun`) and of the
//! analyzer (`analyze::ingest`); a tick that is no network evidence ([`discounted`]).

use super::limits::OVERRUN_PERIODS;
use crate::model::Sample;
use chrono::{DateTime, Utc};

/// The lateness of one tick.
///
/// Live, the hold (`run::tick::timing`) sees the long run on the monotonic clock and the
/// classifier sees it in the wall-clock gap of `Sample::t`: a wall-clock step can make them differ
/// for one tick, as in the analyzer (review 0357 Opus r1 f1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Late {
    /// The tick's own `overrun` flag (`Sample::overrun`).
    pub overrun: bool,
    /// The tick right after a long tick ([`after_long_run`]).
    pub after_long_run: bool,
}

impl Late {
    /// The host was late in this tick, or it is the tick right after a long tick: before task
    /// 0304 that tick was overrun too, and it can still fail or be slow from the stall (driver or
    /// USB recovery, lost beacons). Review 0304 f1, f6 and round 3 f1.
    pub fn host_late(self) -> bool {
        self.overrun || self.after_long_run
    }
}

/// The tick is no network evidence: our own speed test, scan or scan tail ran in it (`own`,
/// [`super::OwnActivity::any`]), or the host was late (`host_late`, [`Late::host_late`]). The one
/// rule of the loss window, the DNS memory, the outage evidence and the analyzer's episodes.
pub fn discounted(own: bool, host_late: bool) -> bool {
    own || host_late
}

/// The tick before this one on the path was a long tick: overrun (`prev_overrun`), and this tick
/// started more than [`OVERRUN_PERIODS`] ticks after it (`gap_s`), as after a long probe run. A
/// gap of any length counts: a long freeze also gives one. Without a gap (no tick times) the rule
/// never holds; the writer flagged that tick itself.
pub fn after_long_run(prev_overrun: bool, gap_s: Option<f64>, tick_s: f64) -> bool {
    prev_overrun && gap_s.is_some_and(|g| g > OVERRUN_PERIODS * tick_s)
}

/// The tick times and the last `overrun` flag of one path in one run: the input of
/// [`after_long_run`]. A new run starts a new one.
#[derive(Debug, Default, Clone)]
pub struct LateTrack {
    prev_overrun: bool,
    last_t: Option<DateTime<Utc>>,
}

impl LateTrack {
    /// Feeds the next sample of the path; call it on every tick, in time order. Returns the
    /// lateness of the tick and the seconds since the tick time before it: `None` for the first
    /// tick, after a clock step back, and in a recording without tick times (its write times are
    /// late by up to the probe timeout).
    pub fn feed(&mut self, s: &Sample, tick_s: f64) -> (Late, Option<f64>) {
        let gap = self.since_last(s.t);
        let prev_overrun = std::mem::replace(&mut self.prev_overrun, s.overrun);
        (Late { overrun: s.overrun, after_long_run: after_long_run(prev_overrun, gap, tick_s) }, gap)
    }

    fn since_last(&mut self, t: Option<DateTime<Utc>>) -> Option<f64> {
        let t = t?;
        let prev = self.last_t.replace(t)?;
        let secs = (t - prev).as_seconds_f64();
        (secs > 0.0).then_some(secs)
    }
}
