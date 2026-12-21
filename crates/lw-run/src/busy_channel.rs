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
//! | any | another channel, no channel in use, no link, a failed survey | `Calm`, no scan is due |
//! | any | our own speed test or a scan in its time | no change |
//! | any | none | no change; `FAST_MAX` still ends `Busy` |

use super::*;
use crate::scan_watch::{ScanTrigger, trigger_own_scan};
use crate::wifi_tasks::{WifiRead, log_scan_failed};
use own_scan::limits::{OWN_SCAN_WAIT, OWN_SCANS_APART};
use own_scan::{ScanGuard, begin_own_scan, note_own_start, scan_between, store_scan};

pub(super) mod own_scan;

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
    /// A run toward the other phase ends when its last reading is older than this number of survey
    /// periods: one reading may be missing or between the two limits, an old one proves nothing.
    pub(crate) const RUN_PERIODS: u32 = 3;
    /// The survey period in the fast mode: the tick of the probes, so each bad tick has a load.
    pub(crate) const FAST_READ: Duration = Duration::from_secs(1);
    /// The longest fast mode: the recorded bad time was half an hour. After it a channel that is
    /// always busy is read at the normal period until it is calm once.
    pub(crate) const FAST_MAX: Duration = Duration::from_secs(30 * 60);
    /// The shortest time between two extra scans of a path, and from its first reading to its first
    /// one (a task that restarts again and again must not scan at each start). It is the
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

/// One moment on two clocks.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Now {
    /// With the time in suspend: the busy times.
    pub(super) boot: Duration,
    /// Without it: the clock of the scan events (`ScanWatch`).
    pub(super) mono: Duration,
}

impl Now {
    pub(super) fn read() -> Self {
        Self { boot: Duration::from_nanos(clock::boot_ns()), mono: Duration::from_nanos(clock::mono_ns()) }
    }
}

/// One channel load of the normal survey period.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reading {
    pub(super) freq_mhz: u32,
    pub(super) busy_pct: f64,
    /// Our own speed test, or a scan of any program, was on the interface in the time of the load.
    pub(super) own: bool,
}

/// Readings that point to the other phase: the first and the last one.
#[derive(Debug, Clone, Copy)]
struct Run {
    first: Duration,
    last: Duration,
}

/// The busy state of one path. Times are `Now::boot`.
#[derive(Debug)]
pub(super) struct BusyWatch {
    phase: Phase,
    /// The start of the phase.
    since: Duration,
    turning: Option<Run>,
    /// The channel in use. `None`: no reading yet, or none is in use.
    freq_mhz: Option<u32>,
    scan_due: bool,
    /// The last extra scan that we tried; at first the first reading of the path.
    last_scan: Duration,
}

impl BusyWatch {
    pub(super) fn new(start: Duration) -> Self {
        Self { phase: Phase::Calm, since: start, turning: None, freq_mhz: None, scan_due: false, last_scan: start }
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

    /// The channel in use at `now`. Another one, or none, ends the busy time.
    pub(super) fn on_channel(&mut self, now: Duration, freq_mhz: Option<u32>) {
        if self.freq_mhz != freq_mhz {
            self.freq_mhz = freq_mhz;
            self.enter(Phase::Calm, now);
        }
    }

    /// One reading at `now`; `every` is the survey period. True: an extra scan may start now.
    pub(super) fn reading(&mut self, now: Duration, every: Duration, r: Reading) -> bool {
        self.fast(now);
        if r.own {
            return false;
        }
        self.on_channel(now, Some(r.freq_mhz));
        let (busy, calm) = (r.busy_pct >= limits::BUSY_PCT, r.busy_pct < limits::CALM_PCT);
        let (next, toward, away, hold) = match self.phase {
            Phase::Calm => (Phase::Busy, busy, calm, limits::BUSY_FOR),
            Phase::Busy | Phase::Spent => (Phase::Calm, calm, busy, limits::CALM_FOR),
        };
        if away {
            self.turning = None;
        } else if toward {
            let old = (every * limits::RUN_PERIODS).max(hold);
            let first = self.turning.filter(|run| now.saturating_sub(run.last) <= old).map_or(now, |run| run.first);
            self.turning = Some(Run { first, last: now });
            if now.saturating_sub(first) >= hold {
                self.enter(next, now);
            }
        }
        self.scan_due && busy && now.saturating_sub(self.last_scan) >= limits::EXTRA_SCAN_GAP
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
#[derive(Default)]
pub(super) struct BusyChannels {
    /// The normal survey period.
    pub(super) every: Duration,
    /// `scan_s = 0` turns our scans off, the extra ones too.
    pub(super) scans_on: bool,
    paths: HashMap<String, BusyWatch>,
    /// The last reading of each path, and whether our speed test ran on it then.
    last: HashMap<String, (Now, bool)>,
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
    pub(super) fn fast(&mut self, w: &str, now: Now) -> bool {
        self.paths.get_mut(w).is_some_and(|p| p.fast(now.boot))
    }

    /// The next pause of the poll when `left` remains to its next round.
    pub(super) fn pause(&mut self, now: Now, left: Duration) -> Duration {
        let fast = self.paths.values_mut().any(|p| p.fast(now.boot));
        if fast || !self.running.is_empty() { left.min(limits::FAST_READ) } else { left }
    }

    /// The channel that a survey showed in use; `None` also for a failed survey. A path without link
    /// is on no channel. In a scan the radio is on other channels: that says nothing.
    pub(super) fn seen(&mut self, ctx: &Ctx, w: &str, now: Now, freq_mhz: Option<u32>) {
        let Some(watch) = self.paths.get_mut(w) else { return };
        if !scan_between(ctx, w, now.mono.saturating_sub(limits::FAST_READ), now.mono) {
            watch.on_channel(now.boot, freq_mhz.filter(|_| linked(ctx, w)));
        }
    }

    /// Whether the load of `w` up to `now` holds our own speed test, or a scan.
    fn own_load(&mut self, ctx: &Ctx, w: &str, now: Now) -> bool {
        let testing = ctx.speedtest.iface().as_deref() == Some(w);
        let (from, tested) = self.last.insert(w.to_string(), (now, testing)).unwrap_or((now, false));
        // A test that started and ended between the two readings: its result is there.
        let since = chrono::Utc::now() - chrono::Duration::from_std(now.boot.saturating_sub(from.boot)).unwrap_or_default();
        let short = || ctx.live.read(|s| s.speed.iter().any(|(at, r)| r.iface == w && *at >= since));
        testing || tested || short() || scan_between(ctx, w, from.mono, now.mono)
    }

    /// One reading of the normal period. It can start an extra scan.
    pub(super) fn reading(&mut self, ctx: &Ctx, nl: &mut impl WifiRead, now: Now, load: &ChannelLoad) {
        let w = load.iface.as_str();
        let own = self.own_load(ctx, w, now);
        if !linked(ctx, w) {
            return;
        }
        let watch = self.paths.entry(w.to_string()).or_insert_with(|| BusyWatch::new(now.boot));
        let may_scan = watch.reading(now.boot, self.every, Reading { freq_mhz: load.freq_mhz, busy_pct: load.busy_pct, own });
        // As the periodic scan: a speed test on any path goes first. The scan stays due.
        if !may_scan || !self.scans_on || ctx.speedtest.any() {
            return;
        }
        let Some(guard) = begin_own_scan(ctx, w, now.mono, OWN_SCANS_APART) else { return };
        watch.scan_tried(now.boot);
        match trigger_own_scan(&ctx.scans, &mut Trigger(nl), w, || now.mono) {
            Ok(()) => {
                note_own_start(ctx, w, now.mono);
                self.failing.ok("extra scan", w);
                self.running.insert(w.to_string(), Running { until: now.boot + OWN_SCAN_WAIT, guard });
            }
            Err(e) => self.failing.failed("extra scan", w, &e),
        }
    }

    /// Stores the results of the extra scans that are ready.
    pub(super) fn finish(&mut self, ctx: &Ctx, nl: &mut impl WifiRead, now: Now) {
        let ready: Vec<String> = self.running.iter().filter(|(_, r)| r.until <= now.boot).map(|(w, _)| w.clone()).collect();
        for w in ready {
            if let Some(r) = self.running.remove(&w) {
                drop(r.guard);
            }
            match nl.scan_results(&w) {
                Ok(bss) => store_scan(ctx, ScanReport { iface: w, bss, fresh: true, reason: Some(ScanReport::BUSY_CHANNEL.into()) }),
                Err(e) => log_scan_failed(&w, &e),
            }
        }
    }
}

/// Whether `w` is associated, from its last station read. Before the first one it counts as linked.
fn linked(ctx: &Ctx, w: &str) -> bool {
    ctx.live.read(|s| s.ifaces.get(w).and_then(|i| i.wifi.as_ref()).is_none_or(|st| st.connected))
}

#[cfg(test)]
#[path = "busy_channel/tests.rs"]
mod tests;
