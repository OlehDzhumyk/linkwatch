//! The network manager reader (task 0426): D-Bus signals of NetworkManager, wpa_supplicant, iwd
//! and systemd-networkd, stored as codes. It runs at every evidence level: it waits for signals and
//! costs a few calls for each new device. It shares only the store queue with the 1 s tick, and a
//! send to that queue never blocks. Each wait also ends at the stop request, so the task stops at
//! once, also while a bus call hangs.
//!
//! The states of one source (each gives at most one `not_seen` until it is read again):
//!
//! | Bus | Source name | Policy | Stored |
//! |---|---|---|---|
//! | no connection | - | - | `not_seen` `no_bus` (or `not_linux`), a new try each `RETRY` |
//! | connected | no owner | - | `not_seen` `not_running` |
//! | connected | owner | `AccessDenied` | `not_seen` `permission` |
//! | connected | owner | allowed | the codes of each monitored interface |
//! | connection ended | - | - | `gap`, then as "no connection" |
//!
//! A device signal whose name lookup fails (timeout, `AccessDenied`) is lost: it is counted with
//! the events over the rate bound, and each window and the stop request write that count as one
//! `gap` (lost > 0 only). Nothing is lost without a mark.
//!
//! An owner change of a source name gives `service_up` or `service_down` and forgets the device
//! names of that source (NetworkManager numbers its devices again after a restart). A signal about
//! an interface that is not a path of the run gives no event. A path added during the run (hot add)
//! is read from the run list at each signal.

use super::*;
use lw_sense::managers::{self, Code, Message, Reader, SOURCES, Signal};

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
    /// Device names kept; more are forgotten at once (NetworkManager gives each new device a new
    /// path, also a re-plugged one).
    pub(super) const NAMES: usize = 256;
}

/// The bus side of the reader: [`Reader`], or a script in a test.
pub(super) trait Bus {
    /// The next signal. None: the connection ended.
    async fn next(&mut self) -> Option<anyhow::Result<Message>>;
    async fn health(&self, source: ManagerSource) -> Result<(), ManagerNotSeen>;
    async fn device_name(&self, source: ManagerSource, path: &str) -> anyhow::Result<Option<String>>;
}

impl Bus for Reader {
    async fn next(&mut self) -> Option<anyhow::Result<Message>> {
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
    mut emit: impl FnMut(ManagerEvent),
    mut stop: watch::Receiver<bool>,
    retry: Duration,
) {
    let mut st = State::default();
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
    while !stop_wanted(&stop) {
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
#[derive(Default)]
struct State {
    /// The sources that gave `not_seen` and were not read since.
    not_seen: Vec<ManagerSource>,
    /// The last open failed (its `not_seen` lines were given).
    no_bus: bool,
    /// The interface name of each device path; None: the source does not know one.
    names: HashMap<(ManagerSource, String), Option<String>>,
    rate: HashMap<ManagerSource, Rate>,
}

impl State {
    /// One `not_seen` for each streak of `source`.
    fn not_seen(&mut self, source: ManagerSource, why: ManagerNotSeen, emit: &mut impl FnMut(ManagerEvent)) {
        if !self.not_seen.contains(&source) {
            self.not_seen.push(source);
            emit(ManagerEvent::not_seen(source, why));
        }
    }

    fn seen(&mut self, source: ManagerSource) {
        self.not_seen.retain(|s| *s != source);
    }

    /// Stores `ev` when its source is under the rate bound.
    fn store(&mut self, ev: ManagerEvent, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent)) {
        let rate = self.rate.entry(ev.source).or_insert_with(|| Rate::new(now));
        if let Some(lost) = rate.roll(now) {
            emit(ManagerEvent { lost: Some(lost), ..ManagerEvent::new(ev.source, ManagerChange::Gap) });
        }
        if rate.take() {
            emit(ev);
        }
    }

    /// Counts one event of `source` that the task could not store (a failed device name lookup). It
    /// is in the same count as the events over the rate bound: one `gap` line.
    fn lose(&mut self, source: ManagerSource, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent)) {
        let rate = self.rate.entry(source).or_insert_with(|| Rate::new(now));
        if let Some(lost) = rate.roll(now) {
            emit(ManagerEvent { lost: Some(lost), ..ManagerEvent::new(source, ManagerChange::Gap) });
        }
        rate.lost += 1;
    }

    /// At the stop request: one `gap` for each source with a lost count over 0 (also in an open window).
    fn drain(&mut self, emit: &mut impl FnMut(ManagerEvent)) {
        for (source, rate) in &mut self.rate {
            let lost = std::mem::take(&mut rate.lost);
            if lost > 0 {
                emit(ManagerEvent { lost: Some(lost), ..ManagerEvent::new(*source, ManagerChange::Gap) });
            }
        }
    }

    /// The `gap` lines of the windows that ended before `now` with events over the bound.
    fn flush(&mut self, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent)) {
        for (source, rate) in &mut self.rate {
            if let Some(lost) = rate.roll(now) {
                emit(ManagerEvent { lost: Some(lost), ..ManagerEvent::new(*source, ManagerChange::Gap) });
            }
        }
    }
}

/// The events of one source in the window that started at `start`.
struct Rate {
    start: tokio::time::Instant,
    stored: u32,
    lost: u64,
}

impl Rate {
    fn new(now: tokio::time::Instant) -> Self {
        Self { start: now, stored: 0, lost: 0 }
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
    /// Counts one event: true when it is under the bound.
    fn take(&mut self) -> bool {
        self.stored += 1;
        if self.stored > limits::PER_WINDOW {
            self.lost += 1;
        }
        self.stored <= limits::PER_WINDOW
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
            Some(Ok(m)) => {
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
            let change = if up { ManagerChange::ServiceUp } else { ManagerChange::ServiceDown };
            st.store(ManagerEvent::new(source, change), now, emit);
            match if up { bus.health(source).await } else { Err(ManagerNotSeen::NotRunning) } {
                Ok(()) => st.seen(source),
                Err(why) => st.not_seen(source, why, emit),
            }
        }
        Signal::Device { source, path, code } => {
            let name = match device_name(bus, source, path, st).await {
                Ok(Some(name)) => name,
                Ok(None) => return,
                Err(()) => return st.lose(source, now, emit),
            };
            // Only a path of the run is stored (privacy: no other interface name).
            let Some(role) = ifaces().iter().find(|(n, _)| *n == name).map(|(_, r)| *r) else { return };
            let ev = ManagerEvent { iface: Some(name), role: Some(role), ..event(source, code) };
            st.store(ev, now, emit);
        }
    }
}

/// The interface name of the device at `path`, from the names kept or from the source. Err: the
/// lookup failed (not kept, the next signal asks again); the caller counts the event as lost.
async fn device_name<B: Bus>(bus: &B, source: ManagerSource, path: String, st: &mut State) -> Result<Option<String>, ()> {
    if let Some(name) = st.names.get(&(source, path.clone())) {
        return Ok(name.clone());
    }
    match bus.device_name(source, &path).await {
        Ok(name) => {
            if st.names.len() >= limits::NAMES {
                st.names.clear();
            }
            st.names.insert((source, path), name.clone());
            Ok(name)
        }
        Err(e) => {
            tracing::debug!("D-Bus device name not read: {e:#}");
            Err(())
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
