//! Wi-Fi tasks on blocking threads: station/survey polling, active scans, nl80211 events.

use super::*;
use crate::busy_channel::BusyChannels;

pub(super) mod limits {
    use std::time::Duration;
    /// From the trigger of our own scan to the read of its results. A full active scan of 2.4 and
    /// 5 GHz takes 2 to 10 s; the `scan` listener marks the ticks of a longer one.
    pub(crate) const OWN_SCAN_WAIT: Duration = Duration::from_secs(6);
    /// How often a Wi-Fi task with no Wi-Fi path yet looks at the path list (auto mode, task 0457).
    /// The rescan adds a path at most every 10 s, so 1 s adds little to the wait.
    pub(super) const WAIT_FOR_WIFI: Duration = Duration::from_secs(1);
    /// How often the Wi-Fi poll lists `/sys/class/devcoredump` (task 0220): one small directory
    /// listing. A dump appears up to this time before its `driver_reset` alert; the analyzer
    /// allows +5 s from the outage start.
    pub(super) const RESET_DUMPS_EVERY: Duration = Duration::from_secs(2);
}

/// The Wi-Fi paths now. In auto mode a path can join during the run (task 0457): the Wi-Fi tasks
/// read the list at each round, never a copy from the start.
pub(super) fn wifi_paths(ctx: &Ctx) -> Vec<String> {
    ctx.ifaces.get().iter().filter(|(_, r)| *r == IfaceRole::Wifi).map(|(n, _)| n.clone()).collect()
}

/// Whether the session starts the Wi-Fi tasks (task 0463, rule of task 0457). They run when a
/// Wi-Fi path exists now, or in auto mode (`hot_add`), where one can join during the run: they
/// then start with none and wait for one (`open_when_wifi`). Explicit mode with no Wi-Fi path
/// starts none: its list never grows.
pub(super) fn wifi_tasks_wanted(ctx: &Ctx) -> bool {
    !wifi_paths(ctx).is_empty() || ctx.hot_add.is_some()
}

/// Waits until the run has a Wi-Fi path, then calls `open`. `None`: the stop request came first.
/// A host with no Wi-Fi path opens no nl80211 socket, so it logs no failed open.
pub(super) fn open_when_wifi<T>(ctx: &Ctx, open: impl FnOnce() -> anyhow::Result<T>) -> anyhow::Result<Option<T>> {
    loop {
        if ctx.stopping() {
            return Ok(None);
        }
        if !wifi_paths(ctx).is_empty() {
            return open().map(Some);
        }
        if sleep_blocking_until_stop(ctx, limits::WAIT_FOR_WIFI) {
            return Ok(None);
        }
    }
}

/// Wi-Fi station and survey polling on a dedicated blocking thread (never stalls on scans).
pub(super) async fn wifi_loop(ctx: Ctx) -> anyhow::Result<()> {
    let c = ctx.clone();
    tokio::task::spawn_blocking(move || wifi_blocking(c)).await.context("wifi thread")?
}

pub(super) fn wifi_blocking(ctx: Ctx) -> anyhow::Result<()> {
    let Some(mut nl) = open_when_wifi(&ctx, || wifi::Nl80211::open().context("cannot open nl80211"))? else { return Ok(()) };
    let mut iv = ctx.intervals();
    let mut poll = WifiPoll::new(&iv);
    loop {
        if ctx.stopping() {
            return Ok(());
        }
        follow_level(&ctx, &mut iv, &mut poll);
        if poll.cycle(&ctx, &mut nl, |d| sleep_blocking_until_stop(&ctx, d)) {
            return Ok(());
        }
    }
}

/// New periods when the level in force changes them: `deep` starts or ends during the run (task 0431).
pub(super) fn follow_level(ctx: &Ctx, iv: &mut config::Intervals, poll: &mut WifiPoll) {
    let now_iv = ctx.intervals();
    if (now_iv.wifi_s, now_iv.survey_s, now_iv.scan_s) != (iv.wifi_s, iv.survey_s, iv.scan_s) {
        poll.retime(&now_iv);
        *iv = now_iv;
    }
}

/// What the Wi-Fi poll reads: nl80211 in use, a fake in tests.
pub(super) trait WifiRead {
    fn station(&mut self, iface: &str) -> anyhow::Result<WifiStation>;
    fn survey(&mut self, iface: &str) -> anyhow::Result<Vec<SurveyEntry>>;
    /// Starts an active scan (the extra scan of a busy channel, task 0558).
    fn trigger_scan(&mut self, _iface: &str) -> anyhow::Result<()> {
        anyhow::bail!("this radio starts no scan")
    }
    fn scan_results(&mut self, _iface: &str) -> anyhow::Result<Vec<ScanBss>> {
        anyhow::bail!("this radio has no scan results")
    }
}

impl WifiRead for wifi::Nl80211 {
    fn station(&mut self, iface: &str) -> anyhow::Result<WifiStation> {
        wifi::Nl80211::station(self, iface)
    }
    fn survey(&mut self, iface: &str) -> anyhow::Result<Vec<SurveyEntry>> {
        wifi::Nl80211::survey(self, iface)
    }
    fn trigger_scan(&mut self, iface: &str) -> anyhow::Result<()> {
        wifi::Nl80211::trigger_scan(self, iface)
    }
    fn scan_results(&mut self, iface: &str) -> anyhow::Result<Vec<ScanBss>> {
        wifi::Nl80211::scan_results(self, iface)
    }
}

/// The state of the station and survey poll between two rounds.
pub(super) struct WifiPoll {
    /// The pause between two rounds: the shorter of the station and survey periods.
    pub(super) base: Duration,
    station_every: u64,
    survey_every: u64,
    full_survey_s: u64,
    prev_survey: HashMap<String, SurveyEntry>,
    /// The time of the last station poll of each interface: a change the poll sees came after it.
    last_poll: HashMap<String, chrono::DateTime<chrono::Utc>>,
    last_full_survey: Option<std::time::Instant>,
    n: u64,
    /// Driver restarts that keep the interface (task 0220).
    resets: lw_sense::reset_watch::ResetWatch,
    last_dumps: Option<std::time::Instant>,
    /// The failing reads: one line per change, then a count (task 0542).
    failing: crate::log::Repeats,
    /// More reads and one scan while a channel is busy (task 0558).
    busy: BusyChannels,
    /// The monotonic time (a virtual one in tests).
    clock: Box<dyn Fn() -> Duration>,
}

impl WifiPoll {
    pub(super) fn new(iv: &config::Intervals) -> Self {
        Self::with_clock(iv, Box::new(|| Duration::from_nanos(clock::mono_ns())))
    }

    pub(super) fn with_clock(iv: &config::Intervals, clock: Box<dyn Fn() -> Duration>) -> Self {
        let mut poll = Self {
            base: Duration::from_secs(1),
            station_every: 1,
            survey_every: 1,
            full_survey_s: 300,
            prev_survey: HashMap::new(),
            last_poll: HashMap::new(),
            last_full_survey: None,
            n: 0,
            resets: lw_sense::reset_watch::ResetWatch::system(),
            last_dumps: None,
            failing: crate::log::Repeats::default(),
            busy: BusyChannels::new(clock()),
            clock,
        };
        poll.retime(iv);
        poll
    }

    /// Sets the periods from `iv`; the survey state stays (task 0431: `deep` changes them).
    pub(super) fn retime(&mut self, iv: &config::Intervals) {
        self.base = Duration::from_secs(iv.wifi_s.min(iv.survey_s).max(1));
        self.station_every = (iv.wifi_s / self.base.as_secs()).max(1);
        self.survey_every = (iv.survey_s / self.base.as_secs()).max(1);
        // Full survey (all frequencies) only rarely, to keep logs small.
        self.full_survey_s = iv.scan_s.max(300);
        self.busy.scans_on = iv.scan_s > 0;
    }

    /// One round and the pause to the next one. While a channel is busy the pause has a survey
    /// read every second (task 0558). True: `sleep` saw the stop request.
    pub(super) fn cycle(&mut self, ctx: &Ctx, nl: &mut impl WifiRead, mut sleep: impl FnMut(Duration) -> bool) -> bool {
        self.round(ctx, nl);
        let mut left = self.base;
        loop {
            let pause = self.busy.pause((self.clock)(), left);
            if sleep(pause) {
                return true;
            }
            left = left.saturating_sub(pause);
            if left.is_zero() {
                return false;
            }
            self.busy.finish(ctx, nl, (self.clock)());
            for w in &wifi_paths(ctx) {
                self.read_survey(ctx, nl, w, false);
            }
        }
    }

    /// One round over the Wi-Fi paths of now, so a path added during the run is polled in the
    /// first round that is due after the add (task 0457).
    pub(super) fn round(&mut self, ctx: &Ctx, nl: &mut impl WifiRead) {
        let paths = wifi_paths(ctx);
        self.failing.keep_only(&paths);
        self.busy.finish(ctx, nl, (self.clock)());
        for w in &paths {
            if self.n.is_multiple_of(self.station_every) {
                match nl.station(w) {
                    Ok(st) => {
                        self.failing.ok("station read", w);
                        self.station(ctx, w, st);
                    }
                    Err(e) => self.failing.failed("station read", w, &e),
                }
            }
            self.read_survey(ctx, nl, w, self.n.is_multiple_of(self.survey_every));
        }
        self.n += 1;
        if self.last_dumps.is_none_or(|t| t.elapsed() >= limits::RESET_DUMPS_EVERY) {
            ctx.emit_all(self.resets.dumps(&wifi_paths(ctx)));
            self.last_dumps = Some(std::time::Instant::now());
        }
    }

    fn station(&mut self, ctx: &Ctx, w: &str, st: WifiStation) {
        note_network(ctx, &st);
        let read = self.resets.read(w, Some(&st));
        ctx.emit_all(self.resets.soft(w, read, mlme_explains(ctx, w)).into_iter().collect());
        // The live station is the last known one; the MLME listener updates it too
        // (`mlme_change`), so a change it reported gives no second event here. A path added during
        // the run can be polled before the tick adopts it: its live row is made here then.
        let changes = ctx.live.update(|s| {
            let i = s.ifaces.entry(w.to_string()).or_insert_with(|| IfaceLive {
                name: w.to_string(),
                role: Some(IfaceRole::Wifi),
                ..Default::default()
            });
            let changes = wifi::poll_changes(w, i.wifi.as_ref(), &st);
            i.wifi = Some(st.clone());
            changes
        });
        let since = self.last_poll.insert(w.to_string(), chrono::Utc::now());
        ctx.emit_all(changes.into_iter().map(|e| e.seen_by_poll(since)).collect());
        ctx.store.send(Record::Wifi(st));
    }

    /// Reads the survey when it is `due`, or when the channel is busy: then for the raw record only.
    fn read_survey(&mut self, ctx: &Ctx, nl: &mut impl WifiRead, w: &str, due: bool) {
        if !due && !self.busy.fast(w, (self.clock)()) {
            return;
        }
        match nl.survey(w) {
            Ok(entries) => {
                self.failing.ok("survey", w);
                if due {
                    self.survey(ctx, nl, w, entries);
                } else if let Some(cur) = entries.into_iter().find(|e| e.in_use) {
                    ctx.store.send(Record::Survey { iface: w.to_string(), entries: vec![cur] });
                }
            }
            Err(e) => self.failing.failed("survey", w, &e),
        }
    }

    fn survey(&mut self, ctx: &Ctx, nl: &mut impl WifiRead, w: &str, entries: Vec<SurveyEntry>) {
        if let Some(cur) = entries.iter().find(|e| e.in_use) {
            if let Some(load) = self.prev_survey.get(w).and_then(|p| wifi::channel_load(p, cur, w)) {
                ctx.live.update(|s| {
                    if let Some(i) = s.ifaces.get_mut(w) {
                        i.channel_load = Some(load.clone());
                    }
                });
                let now = (self.clock)();
                let extra_scan = self.busy.reading(ctx, nl, now, &load);
                ctx.store.send(Record::ChannelLoad(load));
                if self.busy.fast(w, now) {
                    let cur = SurveyEntry { extra_scan, ..cur.clone() };
                    ctx.store.send(Record::Survey { iface: w.to_string(), entries: vec![cur] });
                }
            }
            self.prev_survey.insert(w.to_string(), cur.clone());
        }
        if self.last_full_survey.is_none_or(|t| t.elapsed().as_secs() >= self.full_survey_s) {
            ctx.store.send(Record::Survey { iface: w.to_string(), entries });
            self.last_full_survey = Some(std::time::Instant::now());
        }
    }
}

/// An AP disconnect, a timeout or a roam of `iface` in the last `MLME_EXPLAINS_S`: a new
/// association after it is a reconnect, not a driver restart (task 0220).
fn mlme_explains(ctx: &Ctx, iface: &str) -> bool {
    let since = chrono::Utc::now() - chrono::Duration::seconds(lw_sense::reset_watch::limits::MLME_EXPLAINS_S);
    ctx.live.read(|s| {
        s.events.iter().rev().take_while(|e| e.ts >= since).any(|e| match &e.rec {
            Record::Event(EventKind::WifiDisconnect { iface: i, by_ap, timed_out, .. }) => {
                i == iface && (*by_ap == Some(true) || *timed_out)
            }
            Record::Event(EventKind::Roam { iface: i, .. }) => i == iface,
            _ => false,
        })
    })
}

/// A new BSSID that a station poll shows enters the fingerprint. The target watch reads the SSID in
/// its own 5 s read, not from this poll (task 0442, review r2 f1).
fn note_network(ctx: &Ctx, st: &WifiStation) {
    if st.connected
        && let Some(b) = &st.bssid
    {
        ctx.update_fingerprint(|fp| {
            let new = !fp.bssids.contains(b);
            if new {
                fp.bssids.push(b.clone());
            }
            new
        });
    }
}

pub(super) struct ScanGuard {
    set: Arc<Mutex<HashSet<String>>>,
    iface: String,
}

impl ScanGuard {
    /// Marks `iface` until the guard drops. `None`: a scan of ours runs on it already. The scan
    /// thread and the poll (task 0558) both scan, and only one of them may own the mark.
    pub(super) fn try_enter(set: Arc<Mutex<HashSet<String>>>, iface: String) -> Option<Self> {
        let new = set.lock().unwrap_or_else(|e| e.into_inner()).insert(iface.clone());
        new.then(|| Self { set, iface })
    }
}

impl Drop for ScanGuard {
    fn drop(&mut self) {
        self.set.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.iface);
    }
}

/// Active Wi-Fi scan runs on its own blocking thread so the 6 s off-channel wait never blocks station/survey polling.
pub(super) async fn wifi_scan_loop(ctx: Ctx) -> anyhow::Result<()> {
    let c = ctx.clone();
    tokio::task::spawn_blocking(move || wifi_scan_blocking(c)).await.context("wifi_scan thread")?
}

/// The kernel refused an own scan of `iface`. The error can name the interface too.
pub(super) fn log_scan_denied(iface: &str, e: &anyhow::Error) {
    warn!(iface = %iface_alias(iface), "cannot trigger scan, using cached results: {}", crate::log::error_text(e));
}

pub(super) fn log_scan_failed(iface: &str, e: &anyhow::Error) {
    warn!(iface = %iface_alias(iface), "scan results failed: {}", crate::log::error_text(e));
}

/// The results of a scan of ours: the security check, the live view and the record.
pub(super) fn store_scan(ctx: &Ctx, rep: ScanReport) {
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

pub(super) fn wifi_scan_blocking(ctx: Ctx) -> anyhow::Result<()> {
    let Some(mut nl) = open_when_wifi(&ctx, || wifi::Nl80211::open().context("cannot open nl80211 for scan"))? else { return Ok(()) };
    let mut scan_denied_logged = false;
    if sleep_blocking_until_stop(&ctx, Duration::from_secs(30)) {
        return Ok(());
    }
    loop {
        if ctx.stopping() {
            return Ok(());
        }
        let scan_s = ctx.intervals().scan_s; // task 0431: faster under `deep`; 0 stays 0
        if scan_s == 0 {
            return Ok(());
        }
        // The paths of now: a Wi-Fi path added during the run is scanned too (task 0457).
        for w in &wifi_paths(&ctx) {
            if ctx.stopping() {
                return Ok(());
            }
            if ctx.speedtest.any() {
                continue;
            }
            // An extra scan runs (task 0558): its results come now, so this path needs no other.
            let Some(guard) = ScanGuard::try_enter(ctx.scanning_ifaces.clone(), w.clone()) else { continue };
            let fresh = match crate::scan_watch::trigger_own_scan(&ctx.scans, &mut nl, w, || Duration::from_nanos(clock::mono_ns())) {
                Ok(()) => {
                    if sleep_blocking_until_stop(&ctx, limits::OWN_SCAN_WAIT) {
                        return Ok(());
                    }
                    true
                }
                Err(e) => {
                    if !scan_denied_logged {
                        log_scan_denied(w, &e);
                        scan_denied_logged = true;
                    }
                    false
                }
            };
            drop(guard);
            match nl.scan_results(w) {
                Ok(bss) => store_scan(&ctx, ScanReport { iface: w.clone(), bss, fresh }),
                Err(e) => log_scan_failed(w, &e),
            }
        }
        if sleep_blocking_while(&ctx, Duration::from_secs(scan_s), || ctx.intervals().scan_s == scan_s) {
            return Ok(());
        }
    }
}

/// Kernel nl80211 MLME multicast listener: disconnect reason codes and initiator, channel switch,
/// connect and roam at the time the kernel reports them.
pub(super) async fn wifi_events_loop(ctx: Ctx) -> anyhow::Result<()> {
    let c = ctx.clone();
    tokio::task::spawn_blocking(move || wifi_events_blocking(c)).await.context("wifi_events thread")?
}

pub(super) fn build_ifindex_map(ifaces: &[(String, IfaceRole)]) -> HashMap<u32, String> {
    let mut map = HashMap::new();
    for (name, role) in ifaces {
        if *role == IfaceRole::Wifi
            && let Some(idx) = link::ifindex_sysfs(name)
        {
            map.insert(idx, name.clone());
        }
    }
    map
}

pub(super) fn wifi_events_blocking(ctx: Ctx) -> anyhow::Result<()> {
    // Opened when the first Wi-Fi path is there (auto mode starts this task with none, task 0457).
    let opened = open_when_wifi(&ctx, || wifi::Nl80211Events::open(Duration::from_millis(500)));
    let mut evs = match opened {
        Ok(Some(e)) => e,
        Ok(None) => return Ok(()),
        Err(e) => {
            warn!("wifi_events listener disabled: {e:#}");
            while !ctx.stopping() {
                std::thread::sleep(Duration::from_millis(500));
            }
            return Ok(());
        }
    };
    let mut ifmap = build_ifindex_map(&ctx.ifaces.get());
    while !ctx.stopping() {
        let batch = match evs.next_events() {
            Ok(b) => b,
            Err(e) => {
                warn!("wifi_events read failed: {e:#}");
                return Err(e);
            }
        };
        for ev in batch {
            match ev.clone() {
                wifi::MlmeEvent::Disconnect { ifindex, bssid, reason_code, by_ap, timed_out } => {
                    if !ifmap.contains_key(&ifindex) {
                        ifmap = build_ifindex_map(&ctx.ifaces.get());
                    }
                    let Some(iface) = ifmap.get(&ifindex).cloned() else { continue };
                    let reason = reason_code.map(|c| wifi::nl80211::reason_name(c).to_string());
                    ctx.emit(EventKind::WifiDisconnect { iface, bssid, reason_code, reason, by_ap, timed_out });
                }
                wifi::MlmeEvent::ChannelSwitch { ifindex, .. } | wifi::MlmeEvent::Associated { ifindex, .. } => {
                    if !ifmap.contains_key(&ifindex) {
                        ifmap = build_ifindex_map(&ctx.ifaces.get());
                    }
                    let Some(iface) = ifmap.get(&ifindex).cloned() else { continue };
                    // Under the lock of the live station, as the poll: one event per change.
                    let change =
                        ctx.live.update(|s| wifi::mlme_change(&iface, s.ifaces.get_mut(&iface).and_then(|i| i.wifi.as_mut()), &ev));
                    ctx.emit_all(change.into_iter().collect());
                }
            }
        }
    }
    Ok(())
}
