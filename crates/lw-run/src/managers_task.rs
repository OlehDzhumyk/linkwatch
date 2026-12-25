//! The network manager reader (task 0426): D-Bus signals of NetworkManager, wpa_supplicant, iwd and systemd-networkd,
//! stored as codes. It runs at every evidence level: it waits for signals and costs a few calls for each new device. It
//! shares only the store queue with the 1 s tick, and a send to that queue never blocks. Each wait also ends at the
//! stop request, so the task stops at once, also while a bus call hangs.
//!
//! The states of one source (each gives at most one `not_seen` until it is read again):
//!
//! | Bus | Source name | Policy | Stored |
//! |---|---|---|---|
//! | no connection | - | - | `not_seen` `no_bus` (or `not_linux`), a new try each `RETRY` |
//! | connected | no owner | - | `not_seen` `not_running` |
//! | connected | owner | `AccessDenied` | `not_seen` `permission` |
//! | connected | owner, no answer | - | `not_seen` `other` |
//! | connected | owner | allowed | the codes of each monitored interface |
//! | connection ended | - | - | `gap`, then as "no connection" |
//!
//! `not_seen` is about the source, not about its signals: the check is a `Peer.Ping`, and only an answer counts as
//! seen. A bus policy can refuse the Ping and allow `Properties.Get`, as the one of NetworkManager does; so a refused
//! Ping is `permission` only when a `Get` is refused too. A source with a `not_seen` mark is read like each other one.
//! The `why` of a mark is the first reason of its streak: a refusal that comes later (linkwatch started before the
//! program) gives no second mark. The log gives a refusal at any point of the streak, one time (task 0534).
//!
//! A device signal whose name lookup fails (timeout, `AccessDenied`) is lost: it is counted with
//! the events over the rate bound, and each window and the stop request write that count as one
//! `gap` (lost > 0 only). The interface of such a signal is not known, so the count can include
//! signals of interfaces that are no path of the run.
//!
//! In the same count: a signal whose sender is not known, while the bus does not say who owns the
//! name of the source (`Received::Lost`). It can come from the source or from another user. A signal
//! of a sender that is known not to be the owner is dropped and not counted.
//!
//! The lookup is a bus call of up to 2 s, and the reader waits for it. So a signal of a device whose name is not
//! kept makes no call, and counts as lost, when the source is at its rate bound, after `FAILED_LOOKUPS` failed
//! calls in a row in one window, or when the calls of the window took `LOOKUP_TIME`. A kept name is used only while
//! it is the name of the same interface (`Name::holds`), so a renamed interface gets its new name. A name that is
//! only too old is asked again; while no lookup works it is used, if the kernel has the same interface with this
//! name. The answer "no name" is kept for `NAME_UNSURE`: until then a signal of this device gives no event and no
//! `gap`, as at the lookup. It is not used when it is too old: the signal is lost.
//!
//! An owner change of a source name gives `service_up` or `service_down` and forgets the device
//! names of that source (NetworkManager numbers its devices again after a restart). A signal about
//! an interface that is not a path of the run gives no event. A path added during the run (hot add)
//! is read from the run list at each signal.

use super::*;
use lw_sense::managers::{self, Code, Reader, Received, SOURCES, Signal};

mod limits {
    use std::time::Duration;

    /// The pause before a new connection, after a bus that did not answer or a connection that
    /// ended.
    pub(super) const RETRY: Duration = Duration::from_secs(60);
    /// The rate bound of one source: events over it in one window are counted, not stored (a
    /// state flip loop). A NetworkManager connect is about 8 state changes, so 60 in 10 minutes
    /// keeps about 7 connects; a flip loop of all 4 sources writes about 9 MB a day.
    pub(super) const WINDOW: Duration = Duration::from_secs(600);
    pub(super) const PER_WINDOW: u32 = 60;
    /// The own bound of `connect_status`: an access point that refuses each try must not take the places of the
    /// disconnect reasons. A WPA3 roam gives about 2, so 30 keep 15 roams; a loop writes about 1 MB more a day.
    pub(super) const CONNECT_PER_WINDOW: u32 = 30;
    /// Failed name lookups of one source in a row, before the next ones wait for a new window. A
    /// lookup can take 2 s: this is at most 10 s of waits in 10 minutes, and a source that is slow
    /// for a moment (its start) gets some tries.
    pub(super) const FAILED_LOOKUPS: u32 = 5;
    /// The time that the lookups of one source, also the ones that work, can hold the reader in one
    /// window (the last one can end up to 2 s later). A normal answer takes some ms; this is 3 % of
    /// the window, and more than `FAILED_LOOKUPS` calls that hang.
    pub(super) const LOOKUP_TIME: Duration = Duration::from_secs(20);
    /// The age of an answer that can change soon: no name, or a name whose interface the kernel does
    /// not know (removed, or the source still gives the name from before a rename). Then the source
    /// is asked again.
    pub(super) const NAME_UNSURE: Duration = Duration::from_secs(10);
    /// The age of each other kept name. During a swap of two names a source can give the old name,
    /// which the kernel knows as the other interface: this ends such an error. One call for each
    /// device in 10 minutes. When the call fails, the old name is used and each next signal asks
    /// again, at most `FAILED_LOOKUPS` times in a row in one window of the source.
    pub(super) const NAME_AGE: Duration = Duration::from_secs(600);
    /// Device names kept; more are forgotten at once (NetworkManager gives each new device a new
    /// path, also a re-plugged one).
    pub(super) const NAMES: usize = 256;
}

/// The bus side of the reader: [`Reader`], or a script in a test.
pub(super) trait Bus {
    /// The next signal, or a lost one. None: the connection ended.
    async fn next(&mut self) -> Option<anyhow::Result<Received>>;
    async fn health(&self, source: ManagerSource) -> Result<(), ManagerNotSeen>;
    async fn device_name(&self, source: ManagerSource, path: &str) -> anyhow::Result<Option<String>>;
    /// The kernel index of the interface with this name now. None: gone or not readable.
    fn index_of(&self, name: &str) -> Option<u32> {
        link::ifindex_sysfs(name).known()
    }
}

impl Bus for Reader {
    async fn next(&mut self) -> Option<anyhow::Result<Received>> {
        Reader::next(self).await
    }
    async fn health(&self, source: ManagerSource) -> Result<(), ManagerNotSeen> {
        Reader::health(self, source).await
    }
    async fn device_name(&self, source: ManagerSource, path: &str) -> anyhow::Result<Option<String>> {
        Reader::device_name(self, source, path).await
    }
}

pub(super) async fn managers_loop(ctx: Ctx) -> anyhow::Result<()> {
    let list = ctx.ifaces.clone();
    let emit = |e| ctx.emit(EventKind::Manager(e));
    run(Reader::open, || list.get(), emit, ctx.shutdown.clone(), limits::RETRY).await;
    Ok(())
}

/// Reads until the stop request, then writes the lost count of the open window. `open` connects; a
/// failed open or an ended connection gets a new try after `retry`.
async fn run<B: Bus, Fut: Future<Output = anyhow::Result<B>>>(
    open: impl FnMut() -> Fut,
    ifaces: impl Fn() -> Arc<hot_add::IfaceRoles>,
    emit: impl FnMut(ManagerEvent),
    stop: watch::Receiver<bool>,
    retry: Duration,
) {
    run_with_log(open, ifaces, emit, Box::new(|line| info!("{line}")), stop, retry).await;
}

/// Where the lines about a refused source go: the log, or a list in a test.
type Lines = Box<dyn FnMut(String) + Send>;

async fn run_with_log<B: Bus, Fut: Future<Output = anyhow::Result<B>>>(
    open: impl FnMut() -> Fut,
    ifaces: impl Fn() -> Arc<hot_add::IfaceRoles>,
    mut emit: impl FnMut(ManagerEvent),
    log: Lines,
    mut stop: watch::Receiver<bool>,
    retry: Duration,
) {
    let mut st = State::new(log);
    read_until_stop(open, ifaces, &mut emit, &mut stop, retry, &mut st).await;
    st.drain(&mut emit);
}

async fn read_until_stop<B: Bus, Fut: Future<Output = anyhow::Result<B>>>(
    mut open: impl FnMut() -> Fut,
    ifaces: impl Fn() -> Arc<hot_add::IfaceRoles>,
    emit: &mut impl FnMut(ManagerEvent),
    stop: &mut watch::Receiver<bool>,
    retry: Duration,
    st: &mut State,
) {
    while !stop_wanted(stop) {
        match until_stop(stop, open()).await {
            None => return,
            Some(Ok(bus)) => {
                if follow(bus, &ifaces, emit, st, stop).await.is_none() {
                    return;
                }
                info!("D-Bus connection ended, a new try in {} s", retry.as_secs());
                SOURCES.iter().for_each(|(s, _)| emit(ManagerEvent::new(*s, ManagerChange::Gap)));
            }
            Some(Err(e)) if !st.no_bus => {
                info!("D-Bus system bus not read, retry every {} s: {e:#}", retry.as_secs());
                let why = if cfg!(target_os = "linux") { ManagerNotSeen::NoBus } else { ManagerNotSeen::NotLinux };
                SOURCES.iter().for_each(|(s, _)| st.not_seen(*s, why, emit));
                st.no_bus = true;
            }
            Some(Err(e)) => tracing::debug!("D-Bus system bus still not read: {e:#}"),
        }
        if sleep_or_stop(stop, retry).await {
            return;
        }
    }
}

/// What the reader keeps between signals and connections.
struct State {
    /// The sources that gave `not_seen` and were not read since.
    not_seen: HashSet<ManagerSource>,
    /// The sources whose refusal is in the log and that were not read since.
    refused: HashSet<ManagerSource>,
    log: Lines,
    /// The last open failed (its `not_seen` lines were given).
    no_bus: bool,
    /// The answer of the source for each device path.
    names: HashMap<(ManagerSource, String), Name>,
    rate: HashMap<ManagerSource, Rate>,
}

/// The answer of a source for a device path.
struct Name {
    /// None: the source has no name for it.
    name: Option<String>,
    /// The kernel index of the interface with this name at the lookup.
    index: Option<u32>,
    at: tokio::time::Instant,
}

impl Name {
    /// Whether the answer is still true. After a rename the kernel has no interface with the old
    /// name, or another one (a swap of two names). `index`: the interface with the name now.
    fn holds(&self, index: Option<u32>, now: tokio::time::Instant) -> bool {
        let age = if index.is_some() { limits::NAME_AGE } else { limits::NAME_UNSURE };
        self.index == index && now.duration_since(self.at) < age
    }

    /// Whether the kernel has the same interface with this name, at any age of the answer.
    fn same_interface(&self, index: Option<u32>) -> bool {
        index.is_some() && self.index == index
    }
}

/// The log line for a source that refuses this user. It gives the reason and names the part of the
/// guide; it does not tell the reader to add the group, because the group has a risk (owner decision
/// 2026-12-22, task 0534).
fn refused_text(source: ManagerSource) -> String {
    let (name, group) = match source {
        ManagerSource::NetworkManager => ("NetworkManager", false),
        ManagerSource::WpaSupplicant => ("wpa_supplicant", true),
        ManagerSource::Iwd => ("iwd", true),
        ManagerSource::Networkd => ("systemd-networkd", false),
        ManagerSource::Other => ("a network manager", false),
    };
    let guide = if group { "; the choice and its risk: the installation guide of linkwatch, part \"The group netdev\"" } else { "" };
    format!("{name} not read: the D-Bus policy of this system refuses the user of linkwatch. Its codes are unknown, not absent{guide}")
}

impl State {
    fn new(log: Lines) -> Self {
        Self { not_seen: HashSet::new(), refused: HashSet::new(), log, no_bus: false, names: HashMap::new(), rate: HashMap::new() }
    }

    /// One `not_seen` for each streak of `source`, and one log line when the streak has a refusal.
    fn not_seen(&mut self, source: ManagerSource, why: ManagerNotSeen, emit: &mut impl FnMut(ManagerEvent)) {
        if why == ManagerNotSeen::Permission && self.refused.insert(source) {
            (self.log)(refused_text(source));
        }
        if self.not_seen.insert(source) {
            emit(ManagerEvent::not_seen(source, why));
        }
    }

    fn seen(&mut self, source: ManagerSource) {
        self.not_seen.remove(&source);
        self.refused.remove(&source);
    }

    /// Stores `ev` when its source is under the rate bound.
    fn store(&mut self, ev: ManagerEvent, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent)) {
        if self.rate(ev.source, now, emit).take(ev.change) {
            emit(ev);
        }
    }

    /// The rate of `source` in the window of `now`; the `gap` of a window that ended is given.
    fn rate(&mut self, source: ManagerSource, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent)) -> &mut Rate {
        let rate = self.rate.entry(source).or_insert_with(|| Rate::new(now));
        if let Some(lost) = rate.roll(now) {
            emit(ManagerEvent::gap(source, lost));
        }
        rate
    }

    /// Whether a name lookup for `events` can give one that is stored, and does not hold the reader again and again.
    fn may_ask(&mut self, events: &[ManagerEvent], now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent)) -> bool {
        events.iter().any(|ev| {
            let rate = self.rate(ev.source, now, emit);
            let (stored, bound) = rate.places(ev.change);
            *stored < bound && rate.failed_lookups < limits::FAILED_LOOKUPS && rate.lookup_time < limits::LOOKUP_TIME
        })
    }

    /// Counts one event of `source` that the task could not store (no device name, or the sender is
    /// not known). It is in the same count as the events over the rate bound: one `gap` line.
    fn lose(&mut self, source: ManagerSource, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent)) {
        self.rate(source, now, emit).lost += 1;
    }

    /// At the stop request: one `gap` for each source with a lost count over 0 (also in an open window).
    fn drain(&mut self, emit: &mut impl FnMut(ManagerEvent)) {
        let lost = self.rate.iter_mut().map(|(source, rate)| (*source, std::mem::take(&mut rate.lost)));
        lost.filter(|(_, lost)| *lost > 0).for_each(|(source, lost)| emit(ManagerEvent::gap(source, lost)));
    }

    /// The `gap` lines of the windows that ended before `now` with events over the bound.
    fn flush(&mut self, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent)) {
        let lost = self.rate.iter_mut().filter_map(|(source, rate)| Some((*source, rate.roll(now)?)));
        lost.for_each(|(source, lost)| emit(ManagerEvent::gap(source, lost)));
    }
}

/// The events of one source in the window that started at `start`.
///
/// Not `lw_sense::budget` (task 0752): that one gives back one event each period, this one gives
/// back all `PER_WINDOW` when the window of 10 minutes ends, so a flip loop would store other
/// events. The window is also the one of the name lookups, and `lost` counts signals that never
/// asked for a place (`State::lose`).
struct Rate {
    start: tokio::time::Instant,
    stored: u32,
    /// The `connect_status` events, which have their own bound.
    connect: u32,
    lost: u64,
    /// Name lookups that failed since the last one that worked.
    failed_lookups: u32,
    /// The time that the reader waited for name lookups.
    lookup_time: Duration,
}

impl Rate {
    fn new(now: tokio::time::Instant) -> Self {
        Self { start: now, stored: 0, connect: 0, lost: 0, failed_lookups: 0, lookup_time: Duration::ZERO }
    }
    /// Starts a new window when the old one ended; returns its lost count when it is not 0.
    fn roll(&mut self, now: tokio::time::Instant) -> Option<u64> {
        if now.duration_since(self.start) < limits::WINDOW {
            return None;
        }
        let lost = std::mem::take(&mut self.lost);
        *self = Self::new(now);
        (lost > 0).then_some(lost)
    }
    /// The count and the bound for an event of this kind.
    fn places(&mut self, change: ManagerChange) -> (&mut u32, u32) {
        if change == ManagerChange::ConnectStatus {
            return (&mut self.connect, limits::CONNECT_PER_WINDOW);
        }
        (&mut self.stored, limits::PER_WINDOW)
    }
    /// Counts one event: true when it is under the bound.
    fn take(&mut self, change: ManagerChange) -> bool {
        let (stored, bound) = self.places(change);
        *stored += 1;
        let free = *stored <= bound;
        self.lost += u64::from(!free);
        free
    }
}

/// Reads one connection until it ends (`Some`) or until the stop request (`None`).
async fn follow<B: Bus>(
    mut bus: B,
    ifaces: &impl Fn() -> Arc<hot_add::IfaceRoles>,
    emit: &mut impl FnMut(ManagerEvent),
    st: &mut State,
    stop: &mut watch::Receiver<bool>,
) -> Option<()> {
    st.no_bus = false;
    st.names.clear();
    for (source, _) in SOURCES {
        check(&bus, source, st, emit, stop).await?;
    }
    let mut flush = tokio::time::interval(limits::WINDOW);
    loop {
        let msg = tokio::select! {
            m = bus.next() => m,
            _ = flush.tick() => {
                st.flush(tokio::time::Instant::now(), emit);
                continue;
            }
            _ = stop.wait_for(|v| *v) => return None,
        };
        match msg {
            None => return Some(()),
            Some(Err(e)) => tracing::debug!("D-Bus message not read: {e:#}"),
            Some(Ok(Received::Lost(source))) => st.lose(source, tokio::time::Instant::now(), emit),
            Some(Ok(Received::Signal(m))) => {
                if let Some(sig) = managers::parse(&m) {
                    until_stop(stop, handle(&bus, sig, ifaces, emit, st)).await?;
                }
            }
        }
    }
}

/// Gives `not_seen` for a source that cannot be read, once for each streak.
async fn check<B: Bus>(
    bus: &B,
    source: ManagerSource,
    st: &mut State,
    emit: &mut impl FnMut(ManagerEvent),
    stop: &mut watch::Receiver<bool>,
) -> Option<()> {
    match until_stop(stop, bus.health(source)).await? {
        Ok(()) => st.seen(source),
        Err(why) => st.not_seen(source, why, emit),
    }
    Some(())
}

async fn handle<B: Bus>(
    bus: &B,
    sig: Signal,
    ifaces: &impl Fn() -> Arc<hot_add::IfaceRoles>,
    emit: &mut impl FnMut(ManagerEvent),
    st: &mut State,
) {
    let now = tokio::time::Instant::now();
    match sig {
        Signal::Owner { source, up } => {
            st.names.retain(|(s, _), _| *s != source);
            let rate = st.rate(source, now, emit);
            (rate.failed_lookups, rate.lookup_time) = (0, Duration::ZERO);
            let change = if up { ManagerChange::ServiceUp } else { ManagerChange::ServiceDown };
            st.store(ManagerEvent::new(source, change), now, emit);
            match if up { bus.health(source).await } else { Err(ManagerNotSeen::NotRunning) } {
                Ok(()) => st.seen(source),
                Err(why) => st.not_seen(source, why, emit),
            }
        }
        Signal::Device { source, path, codes } => {
            let events: Vec<ManagerEvent> = codes.into_iter().map(|code| event(source, code)).collect();
            let name = match device_name(bus, source, path, &events, now, emit, st).await {
                Ok(Some(name)) => name,
                Ok(None) => return,
                Err(()) => return events.iter().for_each(|_| st.lose(source, now, emit)),
            };
            // Only a path of the run is stored (privacy: no other interface name).
            let Some(role) = ifaces().iter().find(|(n, _)| *n == name).map(|(_, r)| *r) else { return };
            for ev in events {
                st.store(ManagerEvent { iface: Some(name.clone()), role: Some(role), ..ev }, now, emit);
            }
        }
    }
}

/// The interface name of the device at `path` for `events`, from the answers kept or from the source. Err: the
/// lookup failed or may not run (not kept, the next signal asks again), and there is no old name of
/// the same interface; the caller counts the event as lost.
async fn device_name<B: Bus>(
    bus: &B,
    source: ManagerSource,
    path: String,
    events: &[ManagerEvent],
    now: tokio::time::Instant,
    emit: &mut impl FnMut(ManagerEvent),
    st: &mut State,
) -> Result<Option<String>, ()> {
    let key = (source, path);
    let index_now = |n: &Name| n.name.as_deref().and_then(|n| bus.index_of(n));
    if let Some(kept) = st.names.get(&key).filter(|n| n.holds(index_now(n), now)) {
        return Ok(kept.name.clone());
    }
    // Without a new answer, a name that is only too old is still the best one.
    let old = |st: &State| st.names.get(&key).filter(|n| n.same_interface(index_now(n))).map(|n| n.name.clone()).ok_or(());
    if !st.may_ask(events, now, emit) {
        return old(st);
    }
    let answer = bus.device_name(source, &key.1).await;
    let rate = st.rate(source, now, emit);
    rate.lookup_time += now.elapsed();
    match answer {
        Ok(name) => {
            rate.failed_lookups = 0;
            if st.names.len() >= limits::NAMES {
                st.names.clear();
            }
            let index = name.as_deref().and_then(|n| bus.index_of(n));
            st.names.insert(key, Name { name: name.clone(), index, at: now });
            Ok(name)
        }
        Err(e) => {
            rate.failed_lookups += 1;
            tracing::debug!("D-Bus device name not read: {e:#}");
            old(st)
        }
    }
}

/// The event of the codes of one device signal, without its interface.
fn event(source: ManagerSource, code: Code) -> ManagerEvent {
    match code {
        Code::DeviceState { new, old, reason } => ManagerEvent {
            new_state: Some(new),
            old_state: Some(old),
            reason: Some(reason),
            ..ManagerEvent::new(source, ManagerChange::DeviceState)
        },
        Code::Disconnect(r) => ManagerEvent { disconnect_reason: Some(r), ..ManagerEvent::new(source, ManagerChange::Disconnect) },
        Code::ConnectStatus { auth, assoc, roam_ms } => {
            ManagerEvent { auth_status: auth, assoc_status: assoc, roam_ms, ..ManagerEvent::new(source, ManagerChange::ConnectStatus) }
        }
        Code::Station(s) => ManagerEvent { state: Some(s), ..ManagerEvent::new(source, ManagerChange::StationState) },
        Code::Link(s) => ManagerEvent { state: Some(s), ..ManagerEvent::new(source, ManagerChange::LinkState) },
    }
}

/// `fut`, or None at the stop request (also a run dropped without one).
async fn until_stop<T>(stop: &mut watch::Receiver<bool>, fut: impl Future<Output = T>) -> Option<T> {
    tokio::select! {
        r = fut => Some(r),
        _ = stop.wait_for(|v| *v) => None,
    }
}

#[cfg(test)]
#[path = "managers_task_tests.rs"]
mod tests;

#[cfg(test)]
mod names_tests;
