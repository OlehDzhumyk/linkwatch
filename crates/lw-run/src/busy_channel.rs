//! More measurement while a Wi-Fi channel is busy (task 0558): one extra scan and a survey read
//! every second. The readings of the normal survey period decide; the 1 s readings are data only.
//!
//! The analyzer takes medians over the count of `ChannelLoad` records. So the 1 s readings are raw
//! `Survey` records of the channel in use: more reads in a busy time do not move a median.
//!
//! | phase | reading | next |
//! |---|---|---|
//! | `Calm` | at or above the busy limit for `BUSY_FOR` | `Busy`, a scan is due |
//! | `Busy` | below the calm limit for `CALM_FOR` | `Calm` |
//! | `Busy` | any, `FAST_MAX` after the start | `Spent` |
//! | `Spent` | below the calm limit for `CALM_FOR` | `Calm` |
//! | any | another channel | `Calm`, no scan is due |
//! | any | our own speed test or scan in it | no change (`Calm`: the busy time starts again) |
//! | any | none (no survey, no link) | no change; `FAST_MAX` still ends `Busy` |

use super::*;
use crate::scan_watch::{ScanTrigger, trigger_own_scan};
use crate::wifi_tasks::{ScanGuard, WifiRead, limits::OWN_SCAN_WAIT, log_scan_failed, store_scan};

pub(super) mod limits {
    use std::time::Duration;
    /// A reading at or above this share of busy airtime (percent) starts a busy time. The same
    /// floor as the report, which calls no lower value an anomaly. One recorded home: 0.4 % on a
    /// normal day, a mean of 20 % and a peak of 62 % in a bad half hour.
    pub(crate) const BUSY_PCT: f64 = lw_core::analyze::limits::BUSY_ANOMALY_FLOOR_PCT;
    /// A reading below this share (percent) starts the way back to calm. Half of the busy limit:
    /// a load that moves around the limit does not switch the mode at each reading.
    pub(crate) const CALM_PCT: f64 = BUSY_PCT / 2.0;
    /// The channel stays busy for this time before the extra work starts: with the default survey
    /// period of 10 s that is a second reading, so one burst starts nothing.
    pub(crate) const BUSY_FOR: Duration = Duration::from_secs(10);
    /// The channel stays calm for this time before the extra work ends (as [`BUSY_FOR`]).
    pub(crate) const CALM_FOR: Duration = Duration::from_secs(10);
    /// The survey period in the fast mode: the tick of the probes, so each bad tick has a load.
    pub(crate) const FAST_READ: Duration = Duration::from_secs(1);
    /// The longest fast mode: the recorded bad time was half an hour. After it a channel that is
    /// always busy is read at the normal period until it is calm once.
    pub(crate) const FAST_MAX: Duration = Duration::from_secs(30 * 60);
    /// The shortest time between two extra scans of a path, and from the start of the poll to its
    /// first one (a task that restarts again and again must not scan at each start). It is the
    /// default scan period, so the extra scans at most double the scans. A scan and its tail take
    /// 9 s of evidence: at most 1 % of the time.
    pub(crate) const EXTRA_SCAN_GAP: Duration = Duration::from_secs(15 * 60);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Calm,
    Busy,
    /// Still busy after `FAST_MAX`.
    Spent,
}

/// One channel load of the normal survey period.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reading {
    pub(super) freq_mhz: u32,
    pub(super) busy_pct: f64,
    /// Our own speed test or scan uses the interface now.
    pub(super) own: bool,
}

/// The busy state of one path. Times are monotonic.
#[derive(Debug)]
pub(super) struct BusyWatch {
    phase: Phase,
    /// The start of the phase.
    since: Duration,
    /// The first reading of the run that would change the phase.
    turning: Option<Duration>,
    freq_mhz: Option<u32>,
    /// The last reading had our own load: a part of it is in the next one too.
    was_own: bool,
    scan_due: bool,
    /// The last extra scan that we tried; at first the start of the poll.
    last_scan: Duration,
}

impl BusyWatch {
    pub(super) fn new(start: Duration) -> Self {
        Self { phase: Phase::Calm, since: start, turning: None, freq_mhz: None, was_own: false, scan_due: false, last_scan: start }
    }

    fn enter(&mut self, phase: Phase, now: Duration) {
        (self.phase, self.since, self.turning, self.scan_due) = (phase, now, None, phase == Phase::Busy);
    }

    /// Whether the readings go on at `FAST_READ`.
    pub(super) fn fast(&mut self, now: Duration) -> bool {
        if self.phase == Phase::Busy && now.saturating_sub(self.since) >= limits::FAST_MAX {
            self.enter(Phase::Spent, now);
        }
        self.phase == Phase::Busy
    }

    /// One reading at `now`. True: an extra scan may start now.
    pub(super) fn reading(&mut self, now: Duration, r: Reading) -> bool {
        self.fast(now);
        if std::mem::replace(&mut self.was_own, r.own) || r.own {
            if self.phase == Phase::Calm {
                self.turning = None;
            }
            return false;
        }
        if self.freq_mhz.replace(r.freq_mhz).is_some_and(|f| f != r.freq_mhz) {
            self.enter(Phase::Calm, now);
        }
        let (busy, calm) = (r.busy_pct >= limits::BUSY_PCT, r.busy_pct < limits::CALM_PCT);
        let (next, turned) = match self.phase {
            Phase::Calm => (Phase::Busy, self.turned(now, busy, calm, limits::BUSY_FOR)),
            Phase::Busy | Phase::Spent => (Phase::Calm, self.turned(now, calm, busy, limits::CALM_FOR)),
        };
        if turned {
            self.enter(next, now);
        }
        self.scan_due && busy && now.saturating_sub(self.last_scan) >= limits::EXTRA_SCAN_GAP
    }

    /// Whether the readings point `toward` the other phase for `hold`. A reading `away` ends the
    /// run; one between the two limits does not.
    fn turned(&mut self, now: Duration, toward: bool, away: bool, hold: Duration) -> bool {
        if away {
            self.turning = None;
        } else if toward {
            return now.saturating_sub(*self.turning.get_or_insert(now)) >= hold;
        }
        false
    }

    /// An extra scan was tried at `now`, also one that the driver refused.
    pub(super) fn scan_tried(&mut self, now: Duration) {
        (self.scan_due, self.last_scan) = (false, now);
    }
}

/// An extra scan whose results come at `until`. The guard marks the ticks of the path until then.
struct Running {
    until: Duration,
    guard: ScanGuard,
}

/// The busy state of all Wi-Fi paths and their extra scans.
pub(super) struct BusyChannels {
    start: Duration,
    /// `scan_s = 0` turns our scans off, the extra ones too.
    pub(super) scans_on: bool,
    paths: HashMap<String, BusyWatch>,
    running: HashMap<String, Running>,
    failing: crate::log::Repeats,
}

/// The trigger of a [`WifiRead`] for [`trigger_own_scan`].
struct Trigger<'a, R>(&'a mut R);

impl<R: WifiRead> ScanTrigger for Trigger<'_, R> {
    fn trigger_scan(&mut self, iface: &str) -> anyhow::Result<()> {
        self.0.trigger_scan(iface)
    }
}

impl BusyChannels {
    pub(super) fn new(start: Duration) -> Self {
        Self { start, scans_on: false, paths: HashMap::new(), running: HashMap::new(), failing: Default::default() }
    }

    pub(super) fn fast(&mut self, w: &str, now: Duration) -> bool {
        self.paths.get_mut(w).is_some_and(|p| p.fast(now))
    }

    /// The next pause of the poll when `left` remains to its next round.
    pub(super) fn pause(&mut self, now: Duration, left: Duration) -> Duration {
        let fast = self.paths.values_mut().any(|p| p.fast(now));
        if fast || !self.running.is_empty() { left.min(limits::FAST_READ) } else { left }
    }

    /// One reading of the normal period. Returns why an extra scan started with it, if one did.
    pub(super) fn reading(&mut self, ctx: &Ctx, nl: &mut impl WifiRead, now: Duration, load: &ChannelLoad) -> Option<String> {
        let w = load.iface.as_str();
        let scanning = ctx.scanning_ifaces.lock().unwrap_or_else(|e| e.into_inner()).contains(w);
        let own = scanning || ctx.speedtest.iface().as_deref() == Some(w);
        let watch = self.paths.entry(w.to_string()).or_insert_with(|| BusyWatch::new(self.start));
        let may_scan = watch.reading(now, Reading { freq_mhz: load.freq_mhz, busy_pct: load.busy_pct, own });
        // As the periodic scan: a speed test on any path goes first. The scan stays due.
        if !may_scan || !self.scans_on || ctx.speedtest.any() {
            return None;
        }
        let guard = ScanGuard::try_enter(ctx.scanning_ifaces.clone(), w.to_string())?;
        watch.scan_tried(now);
        let mono = || Duration::from_nanos(clock::mono_ns());
        if let Err(e) = trigger_own_scan(&ctx.scans, &mut Trigger(nl), w, mono) {
            self.failing.failed("extra scan", w, &e);
            return None;
        }
        self.failing.ok("extra scan", w);
        self.running.insert(w.to_string(), Running { until: now + OWN_SCAN_WAIT, guard });
        Some(SurveyEntry::SCAN_BUSY_CHANNEL.to_string())
    }

    /// Stores the results of the extra scans that are ready.
    pub(super) fn finish(&mut self, ctx: &Ctx, nl: &mut impl WifiRead, now: Duration) {
        let ready: Vec<String> = self.running.iter().filter(|(_, r)| r.until <= now).map(|(w, _)| w.clone()).collect();
        for w in ready {
            if let Some(r) = self.running.remove(&w) {
                drop(r.guard);
            }
            match nl.scan_results(&w) {
                Ok(bss) => store_scan(ctx, ScanReport { iface: w, bss, fresh: true }),
                Err(e) => log_scan_failed(&w, &e),
            }
        }
    }
}

#[cfg(test)]
#[path = "busy_channel/tests.rs"]
mod tests;
