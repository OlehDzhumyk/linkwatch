//! Every Wi-Fi scan on the host, for the tick (task 0220 item 2, H6): the nl80211 `scan` listener
//! thread (`wifi_tasks/scan_events.rs`) feeds the [`ScanTracker`], our scan thread notes its own
//! triggers, and the tick reads the scans of its time. The tick never waits for the listener: one
//! short lock per tick, and one sysfs read of the index of each Wi-Fi path (task 0841).

use super::*;
use lw_sense::link::IfaceIndex;
use lw_sense::wifi::{ScanEvent, ScanTracker};

/// Where the listener reads scan events: the nl80211 group in use, a fake in tests.
pub(crate) trait ScanSource {
    fn next_events(&mut self) -> anyhow::Result<Vec<ScanEvent>>;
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

/// Reads the index of an interface now.
type IndexOf = Arc<dyn Fn(&str) -> IfaceIndex + Send + Sync>;

#[derive(Default)]
struct Inner {
    tracker: ScanTracker,
    /// Interface name to index, of the Wi-Fi paths (from the listener's last map).
    index: HashMap<String, u32>,
    /// How the listener reads an index. None: no listener started.
    index_of: Option<IndexOf>,
    hears: Hears,
    /// An event came for an index that the map does not have (a new or reset interface).
    stale: bool,
}

/// What the tick can learn from the listener.
#[derive(Debug, Clone, Copy, Default)]
enum Hears {
    /// It does not read: before it opened, after an error, or no nl80211. Each path is unknown.
    #[default]
    Nothing,
    /// It opened at this time (monotonic), and scans from before can still run. A scan of another program that it
    /// heard start since then is known. All else is unknown. Also in a scan of ours that it heard: an older scan of
    /// another program can run at the same time ([`TickScans::ours`]).
    Since(Duration),
    /// Each scan is known.
    All,
}

/// The scans of one tick per Wi-Fi interface: `None` no scan, `Some(external)`. An interface that is not in it
/// is unknown ([`Hears`]).
#[derive(Debug, Default)]
pub(crate) struct TickScans {
    known: HashMap<String, Option<bool>>,
    /// A scan of ours was heard, and nobody knows if another program scans too.
    only_ours: HashSet<String>,
}

impl TickScans {
    /// `None`: unknown (no listener, an interface it does not map, a cable path); `Some(None)`:
    /// no scan; `Some(Some(external))`: a scan.
    pub(crate) fn of(&self, iface: &str) -> Option<Option<bool>> {
        self.known.get(iface).copied()
    }

    /// Whether a scan of ours was heard. It is own activity also when [`Self::of`] is unknown.
    pub(crate) fn ours(&self, iface: &str) -> bool {
        self.of(iface).flatten() == Some(false) || self.only_ours.contains(iface)
    }
}

impl ScanWatch {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn set_up(&self, up: bool) {
        self.lock().hears = if up { Hears::All } else { Hears::Nothing };
    }

    /// The listener starts, and reads the index of a path with `index_of`: the tick does it too ([`Self::of_tick`]).
    pub(crate) fn check_with(&self, index_of: impl Fn(&str) -> IfaceIndex + Send + Sync + 'static) {
        self.lock().index_of = Some(Arc::new(index_of));
    }

    /// The listener opened its group at `at` (monotonic). [`Self::set_up`] says when each scan is known.
    pub(crate) fn opened(&self, at: Duration) {
        let mut g = self.lock();
        g.tracker.forget_open();
        g.hears = Hears::Since(at);
    }

    /// A new index map (index to name).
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
    ///
    /// The listener looks for a new index two times in a second only. After a reload of the driver it is deaf until
    /// then, and its map has the old index. So the tick checks the index itself: when it is another one, or the
    /// interface is gone, only a scan that was heard is known, not "no scan" (task 0841).
    pub(crate) fn of_tick(&self, from: Duration, to: Duration) -> TickScans {
        let mut g = self.lock();
        let Inner { tracker, index, hears, index_of, .. } = &mut *g;
        // Only `All` can say "no scan".
        let check = index_of.clone().filter(|_| matches!(hears, Hears::All)).map(|read| (read, index.clone()));
        let mut scans = TickScans::default();
        for (name, &idx) in index.iter() {
            match *hears {
                Hears::Nothing => {}
                Hears::Since(opened) if tracker.external_since(idx, opened, from, to) => {
                    scans.known.insert(name.clone(), Some(true));
                }
                Hears::Since(opened) => {
                    // Not at `opened` itself: a scan that ended there began before the open, and then the index can have
                    // been the one of another adapter. Only `Some(false)` is a scan of ours.
                    let after = opened + Duration::from_nanos(1);
                    if tracker.during(idx, from.max(after), to) == Some(false) {
                        scans.only_ours.insert(name.clone());
                    }
                }
                Hears::All => {
                    scans.known.insert(name.clone(), tracker.during(idx, from, to));
                }
            }
        }
        drop(g); // the listener does not wait for the reads of the index
        if let Some((read, index)) = check {
            let heard_by = |name: &String| match read(name) {
                IfaceIndex::Known(now) => index.get(name) == Some(&now),
                IfaceIndex::Gone => false,
                IfaceIndex::Unreadable => true, // it says nothing about a reload
            };
            let TickScans { known, only_ours } = &mut scans;
            known.retain(|name, scan| {
                let keep = *scan == Some(true) || heard_by(name);
                if !keep && *scan == Some(false) {
                    only_ours.insert(name.clone());
                }
                keep
            });
        }
        scans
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

#[cfg(test)]
mod trigger_tests;
