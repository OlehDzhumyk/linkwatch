//! Every Wi-Fi scan on the host, for the tick (task 0220 item 2, H6): the nl80211 `scan` listener
//! thread feeds the [`ScanTracker`], our scan thread notes its own triggers, and the tick reads the
//! scans of its time. The tick never waits for the listener: one short lock per tick.

use super::*;
use lw_sense::wifi::{ScanEvent, ScanTracker};

mod limits {
    use std::time::Duration;
    /// The receive timeout of the listener socket: the longest time before the thread sees a
    /// stop request or a new Wi-Fi path.
    pub(super) const RECV_TIMEOUT: Duration = Duration::from_millis(500);
}

/// Where the listener reads scan events: the nl80211 socket in use, a fake in tests.
pub(crate) trait ScanSource {
    fn next_events(&mut self) -> anyhow::Result<Vec<ScanEvent>>;
}

impl ScanSource for wifi::ScanListener {
    fn next_events(&mut self) -> anyhow::Result<Vec<ScanEvent>> {
        wifi::ScanListener::next_events(self)
    }
}

/// Where our scan thread triggers a scan: nl80211 in use, a fake in tests.
pub(crate) trait ScanTrigger {
    fn trigger_scan(&mut self, iface: &str) -> anyhow::Result<()>;
}

impl ScanTrigger for wifi::Nl80211 {
    fn trigger_scan(&mut self, iface: &str) -> anyhow::Result<()> {
        self.start_scan(iface)
    }
}

/// Our scan thread triggers a scan on `iface`: it notes the trigger at `now()` first, so the
/// kernel's start event of the scan, which can come before the call returns, is ours (task 0220).
/// A trigger that the kernel refused, or that was not sent, takes the note back, so the next scan
/// of another program is not ours (task 0593). Without an answer the scan can run: the note stays,
/// and its 2 s window ends it. When a scan of another program runs already, its results are as
/// good: `Ok`, and no scan is ours.
pub(crate) fn trigger_own_scan(
    watch: &ScanWatch,
    nl: &mut impl ScanTrigger,
    iface: &str,
    now: impl FnOnce() -> Duration,
) -> anyhow::Result<()> {
    let at = now();
    let noted = watch.own_trigger(iface, at);
    let Err(e) = nl.trigger_scan(iface) else { return Ok(()) };
    if let Some(ifindex) = noted.filter(|_| !wifi::scan_may_run(&e)) {
        watch.lock().tracker.trigger_refused(ifindex, at);
    }
    if wifi::scan_runs_already(&e) { Ok(()) } else { Err(e) }
}

/// The scan state that the listener, the scan thread and the tick share.
#[derive(Clone, Default)]
pub(crate) struct ScanWatch(Arc<Mutex<Inner>>);

#[derive(Default)]
struct Inner {
    tracker: ScanTracker,
    /// Interface name to index, of the Wi-Fi paths (from the listener's last map).
    index: HashMap<String, u32>,
    /// The listener reads now. False: before it opened, after an error, or no nl80211.
    up: bool,
    /// An event came for an index that the map does not have (a new or reset interface).
    stale: bool,
}

/// The scans of one tick per Wi-Fi interface: `None` no scan, `Some(external)`. Empty when the
/// listener is down: every path is then unknown.
#[derive(Debug, Default)]
pub(crate) struct TickScans(HashMap<String, Option<bool>>);

impl TickScans {
    /// `None`: unknown (no listener, an interface it does not map, a cable path); `Some(None)`:
    /// no scan; `Some(Some(external))`: a scan.
    pub(crate) fn of(&self, iface: &str) -> Option<Option<bool>> {
        self.0.get(iface).copied()
    }
}

impl ScanWatch {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn set_up(&self, up: bool) {
        self.lock().up = up;
    }

    /// A new index map (`build_ifindex_map`: index to name).
    pub(crate) fn reindex(&self, map: HashMap<u32, String>) {
        let mut g = self.lock();
        g.index = map.into_iter().map(|(i, n)| (n, i)).collect();
        g.stale = false;
    }

    pub(crate) fn needs_index(&self) -> bool {
        self.lock().stale
    }

    /// Our scan thread triggers a scan on `iface` at `at` (monotonic), before the trigger call.
    /// The index comes from sysfs first: after a driver reset the map can hold the old one.
    /// Returns the index that has the note; `None`: the interface is not known, nothing is noted.
    pub(crate) fn own_trigger(&self, iface: &str, at: Duration) -> Option<u32> {
        let sys = link::ifindex_sysfs(iface).known();
        let mut g = self.lock();
        let idx = sys.or_else(|| g.index.get(iface).copied())?;
        g.tracker.own_trigger(idx, at);
        Some(idx)
    }

    /// The scans of the tick that ran from `from` to `to` (monotonic).
    pub(crate) fn of_tick(&self, from: Duration, to: Duration) -> TickScans {
        let mut g = self.lock();
        if !g.up {
            return TickScans::default();
        }
        let Inner { tracker, index, .. } = &mut *g;
        TickScans(index.iter().map(|(name, &idx)| (name.clone(), tracker.during(idx, from, to))).collect())
    }
}

/// One read of the listener. The events go to the tracker at the time `now()` after the read.
/// A read error marks the listener down (the ticks are then unknown) and returns the error.
pub(crate) fn listen_once(watch: &ScanWatch, src: &mut impl ScanSource, now: impl FnOnce() -> Duration) -> anyhow::Result<()> {
    let evs = match src.next_events() {
        Ok(evs) => evs,
        Err(e) => {
            watch.set_up(false);
            return Err(e);
        }
    };
    if evs.is_empty() {
        return Ok(());
    }
    let at = now();
    let mut g = watch.lock();
    for ev in evs {
        if !g.index.values().any(|&i| i == ev.ifindex) {
            g.stale = true;
        }
        g.tracker.on_event(ev, at);
    }
    Ok(())
}

/// The nl80211 `scan` listener on a blocking thread (supervised: an error ends the task and its
/// supervisor starts it again; the ticks in between are unknown).
pub(super) async fn scan_events_loop(ctx: Ctx) -> anyhow::Result<()> {
    let c = ctx.clone();
    tokio::task::spawn_blocking(move || scan_events_blocking(c)).await.context("scan_events thread")?
}

fn scan_events_blocking(ctx: Ctx) -> anyhow::Result<()> {
    let opened = open_when_wifi(&ctx, || wifi::ScanListener::open(limits::RECV_TIMEOUT));
    let mut src = match opened {
        Ok(Some(s)) => s,
        Ok(None) => return Ok(()),
        Err(e) => {
            // As the MLME listener: no nl80211 or no `scan` group stays so; the ticks stay unknown.
            warn!("scan listener disabled: {e:#}");
            while !ctx.stopping() {
                std::thread::sleep(limits::RECV_TIMEOUT);
            }
            return Ok(());
        }
    };
    let watch = &ctx.scans;
    let mut paths = usize::MAX;
    watch.set_up(true);
    while !ctx.stopping() {
        let ifaces = ctx.ifaces.get();
        if ifaces.len() != paths || watch.needs_index() {
            watch.reindex(build_ifindex_map(&ifaces));
            paths = ifaces.len();
        }
        listen_once(watch, &mut src, || Duration::from_nanos(clock::mono_ns()))
            .inspect_err(|e| warn!("scan listener read failed: {e:#}"))?;
    }
    watch.set_up(false);
    Ok(())
}

#[cfg(test)]
mod trigger_tests;
