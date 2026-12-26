//! What our two kinds of scan share: the periodic scan (`wifi_scan_blocking`) and the extra scan
//! of a busy channel (task 0558). The mark of the ticks, the time between two scans, the record.

use super::*;

pub(crate) mod limits {
    use std::time::Duration;
    /// From the trigger of our own scan to the read of its results. A full active scan of 2.4 and
    /// 5 GHz takes 2 to 10 s; the `scan` listener marks the ticks of a longer one.
    pub(crate) const OWN_SCAN_WAIT: Duration = Duration::from_secs(6);
    /// The shortest time between the starts of two own scans of a path. The second one would tell
    /// nothing new, and a scan with its tail takes 9 s of evidence.
    pub(crate) const OWN_SCANS_APART: Duration = Duration::from_secs(60);
}

/// The mark of our scan on a path: its ticks are no evidence until the guard drops.
pub(crate) struct ScanGuard {
    set: Arc<Mutex<HashSet<String>>>,
    iface: String,
}

impl ScanGuard {
    /// `None`: a scan of ours runs on `iface` already. Two threads scan, and only one owns the mark.
    fn try_enter(set: Arc<Mutex<HashSet<String>>>, iface: String) -> Option<Self> {
        let new = set.lock().unwrap_or_else(|e| e.into_inner()).insert(iface.clone());
        new.then(|| Self { set, iface })
    }
}

impl Drop for ScanGuard {
    fn drop(&mut self) {
        self.set.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.iface);
    }
}

/// Our scan of `w` may start at `mono`: it gets the mark. `None`: another scan of ours runs, or one
/// started less than `apart` ago. The start is not noted here: a trigger can fail, and a refused
/// scan is no scan of ours. The caller calls [`note_own_start`] when the kernel took the trigger.
pub(crate) fn begin_own_scan(ctx: &Ctx, w: &str, mono: Duration, apart: Duration) -> Option<ScanGuard> {
    let due = || ctx.live.read(|s| s.scan_log.get(w).and_then(|l| l.own_start()).is_none_or(|t| mono.saturating_sub(t) >= apart));
    // The distance first: a scan that is too close gets no mark, even for a moment.
    if !due() {
        return None;
    }
    let guard = ScanGuard::try_enter(ctx.scanning_ifaces.clone(), w.to_string())?;
    // The thread that had the mark before may have noted its start just now.
    due().then_some(guard)
}

/// The kernel took the trigger of our scan on `w` at `mono`: its ticks and the next distance count.
pub(crate) fn note_own_start(ctx: &Ctx, w: &str, mono: Duration) {
    ctx.live.update(|s| s.scan_log.entry(w.to_string()).or_default().note_own_start(mono));
}

/// Whether a scan of any program was on `w` in the time `from..=to` (monotonic). Without the
/// `scan` listener only our own scans are known.
pub(super) fn scan_between(ctx: &Ctx, w: &str, from: Duration, to: Duration) -> bool {
    let ours = ctx.live.read(|s| s.scan_log.get(w).and_then(|l| l.own_start()));
    let heard = ctx.scans.of_tick(from, to);
    ours.is_some_and(|t| t <= to && t + limits::OWN_SCAN_WAIT >= from) || heard.ours(w) || heard.of(w).flatten().is_some()
}

/// The results of a scan of ours: the security check, the live view and the record.
pub(crate) fn store_scan(ctx: &Ctx, rep: ScanReport) {
    let w = &rep.iface;
    let (our_ssid, our_bssid) = ctx.live.update(|s| {
        let st = s.ifaces.get(w).and_then(|i| i.wifi.as_ref());
        (st.and_then(|x| x.ssid.clone()), st.and_then(|x| x.bssid.clone()))
    });
    let sec_evs = ctx.security.lock().unwrap_or_else(|e| e.into_inner()).check_scan(w, our_ssid.as_deref(), our_bssid.as_deref(), &rep);
    ctx.emit_all(sec_evs);
    ctx.live.update(|s| {
        s.last_scan.insert(w.clone(), rep.clone());
    });
    ctx.store.send(Record::Scan(rep));
}
