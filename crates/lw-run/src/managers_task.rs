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
//! The lookup is a bus call of up to 2 s, and the reader waits for it (but not for the one of a `connect_status`,
//! see below). So a signal of a device whose name is not kept makes no call, and counts as lost, when the source is at its rate bound, after `FAILED_LOOKUPS` failed
//! calls in a row in one window, or when the calls of the window took `LOOKUP_TIME`. A kept name is used only while
//! it is the name of the same interface (`Name::holds`), so a renamed interface gets its new name. A name that is
//! only too old is asked again; while no lookup works it is used, if the kernel has the same interface with this
//! name. The answer "no name" is kept for `NAME_UNSURE`: until then a signal of this device gives no event and no
//! `gap`, as at the lookup. It is not used when it is too old: the signal is lost.
//!
//! `connect_status` has its own places, window, lookups and kept names (`Share`), so it takes nothing from the other
//! events of wpa_supplicant (task 0677). Each share of a source gives its own `gap`. It also takes no time: when it
//! needs a lookup, it waits (`names::Waiting`), and the reader takes the next signals during the call. Its line has
//! the time at which the reader took its signal, so it can stand after a line with a later time (task 0845).
//!
//! An owner change of a source name gives `service_up` or `service_down` and forgets the device
//! names of that source (NetworkManager numbers its devices again after a restart). A signal about
//! an interface that is not a path of the run gives no event. A path added during the run (hot add)
//! is read from the run list at each signal.

use super::*;
use crate::store::MadeAt;
use lw_sense::managers::{self, Code, Reader, Received, SOURCES, Signal};

mod names;
mod rate;
use names::{Name, Waiting, Waits};
use rate::{Rate, Share, Who};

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
    /// The own bound of `connect_status` (`Share`): an access point that refuses each try must not take the places of
    /// the disconnect reasons. A WPA3 roam gives about 2, so 30 keep 15 roams; a loop writes about 1 MB more a day.
    pub(super) const CONNECT_PER_WINDOW: u32 = 30;
    /// Failed name lookups of one share of a source in a row, before the next ones wait for a new window. A
    /// lookup can take 2 s: for `Share::Codes` this is at most 10 s in which the reader waits, in 10 minutes. The
    /// lookups of `Share::Connect` do not hold the reader. A source that is slow for a moment (its start) gets some tries.
    pub(super) const FAILED_LOOKUPS: u32 = 5;
    /// The time that the lookups of one source, also the ones that work, can hold the reader in one
    /// window (the last one can end up to 2 s later). A normal answer takes some ms; this is 3 % of
    /// the window, and more than `FAILED_LOOKUPS` calls that hang. The lookups of `Share::Connect` do
    /// not hold the reader, so their time does not count.
    pub(super) const LOOKUP_TIME: Duration = Duration::from_secs(20);
    /// The age of an answer that can change soon: no name, or a name whose interface the kernel does
    /// not know (removed, or the source still gives the name from before a rename). Then the source
    /// is asked again.
    pub(super) const NAME_UNSURE: Duration = Duration::from_secs(10);
    /// The age of each other kept name. During a swap of two names a source can give the old name,
    /// which the kernel knows as the other interface: this ends such an error. One call for each
    /// device in 10 minutes, or two for a device of wpa_supplicant (one for each share). When the call fails, the old name is used and each next signal asks
    /// again, at most `FAILED_LOOKUPS` times in a row in one window of the share.
    pub(super) const NAME_AGE: Duration = Duration::from_secs(600);
    /// Device names kept for each share; more are forgotten at once (NetworkManager gives each new device a new
    /// path, also a re-plugged one).
    pub(super) const NAMES: usize = 256;
}

/// The bus side of the reader: [`Reader`], or a script in a test.
pub(super) trait Bus {
    /// The next signal, or a lost one. None: the connection ended.
    async fn next(&mut self) -> Option<anyhow::Result<Received>>;
    async fn health(&self, source: ManagerSource) -> Result<(), ManagerNotSeen>;
    /// The answer does not borrow the bus: the reader takes signals while a `connect_status` waits for it.
    fn device_name(&self, source: ManagerSource, path: &str) -> impl Future<Output = anyhow::Result<Option<String>>> + use<Self>;
    /// The kernel index of the interface with this name now. None: gone or not readable.
    fn index_of(&self, name: &str) -> Option<u32> {
        link::ifindex_sysfs(name).known()
    }
    /// The clocks of the host now, for an event that is stored later.
    fn now(&self) -> MadeAt {
        MadeAt { ts: chrono::Utc::now(), mono_ns: clock::mono_ns() }
    }
}

impl Bus for Reader {
    async fn next(&mut self) -> Option<anyhow::Result<Received>> {
        Reader::next(self).await
    }
    async fn health(&self, source: ManagerSource) -> Result<(), ManagerNotSeen> {
        Reader::health(self, source).await
    }
    fn device_name(&self, source: ManagerSource, path: &str) -> impl Future<Output = anyhow::Result<Option<String>>> + use<> {
        Reader::device_name(self, source, path)
    }
}

pub(super) async fn managers_loop(ctx: Ctx) -> anyhow::Result<()> {
    let list = ctx.ifaces.clone();
    let emit = |e, at| store_event(&ctx, EventKind::Manager(e), at);
    run(Reader::open, || list.get(), emit, ctx.shutdown.clone(), limits::RETRY).await;
    Ok(())
}

/// `at`: the time of an event that waited. None: the event is of now.
fn store_event(ctx: &Ctx, ev: EventKind, at: Option<MadeAt>) {
    let Some(at) = at else { return ctx.emit(ev) };
    log::event_line(&ev);
    ctx.store.send_at(Record::Event(ev), at);
}

/// Reads until the stop request, then writes the lost count of the open window. `open` connects; a
/// failed open or an ended connection gets a new try after `retry`. `emit` also gets the time of an event that waited.
async fn run<B: Bus, Fut: Future<Output = anyhow::Result<B>>>(
    open: impl FnMut() -> Fut,
    ifaces: impl Fn() -> Arc<hot_add::IfaceRoles>,
    emit: impl FnMut(ManagerEvent, Option<MadeAt>),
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
    mut emit: impl FnMut(ManagerEvent, Option<MadeAt>),
    log: Lines,
    mut stop: watch::Receiver<bool>,
    retry: Duration,
) {
    let mut st = State::new(log);
    read_until_stop(open, ifaces, &mut emit, &mut stop, retry, &mut st).await;
    st.lose_waiting(tokio::time::Instant::now(), &mut emit);
    st.drain(&mut emit);
}

async fn read_until_stop<B: Bus, Fut: Future<Output = anyhow::Result<B>>>(
    mut open: impl FnMut() -> Fut,
    ifaces: impl Fn() -> Arc<hot_add::IfaceRoles>,
    emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>),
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
                SOURCES.iter().for_each(|(s, _)| emit(ManagerEvent::new(*s, ManagerChange::Gap), None));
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
    names: HashMap<(Who, String), Name>,
    rate: HashMap<Who, Rate>,
    waiting: Waiting,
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
        Self {
            not_seen: HashSet::new(),
            refused: HashSet::new(),
            log,
            no_bus: false,
            names: HashMap::new(),
            rate: HashMap::new(),
            waiting: Waiting::new(),
        }
    }

    /// One `not_seen` for each streak of `source`, and one log line when the streak has a refusal.
    fn not_seen(&mut self, source: ManagerSource, why: ManagerNotSeen, emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>)) {
        if why == ManagerNotSeen::Permission && self.refused.insert(source) {
            (self.log)(refused_text(source));
        }
        if self.not_seen.insert(source) {
            emit(ManagerEvent::not_seen(source, why), None);
        }
    }

    fn seen(&mut self, source: ManagerSource) {
        self.not_seen.remove(&source);
        self.refused.remove(&source);
    }

    /// Stores `ev` when its share of the source is under the rate bound. `at`: its time, when it waited.
    fn store(
        &mut self,
        ev: ManagerEvent,
        at: Option<MadeAt>,
        now: tokio::time::Instant,
        emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>),
    ) {
        let who = (ev.source, Share::of(ev.change));
        if self.rate(who, now, emit).take(who.1.bound()) {
            emit(ev, at);
        }
    }

    /// Stores `ev` with the answer `name` for its device. Err: there is no name, `ev` is counted as lost.
    fn store_named(
        &mut self,
        ev: ManagerEvent,
        at: Option<MadeAt>,
        name: Result<Option<String>, ()>,
        ifaces: &impl Fn() -> Arc<hot_add::IfaceRoles>,
        now: tokio::time::Instant,
        emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>),
    ) {
        match name {
            Ok(Some(name)) => {
                // Only a path of the run is stored (privacy: no other interface name).
                let role = ifaces().iter().find(|(n, _)| *n == name).map(|(_, r)| *r);
                if role.is_some() {
                    self.store(ManagerEvent { iface: Some(name), role, ..ev }, at, now, emit);
                }
            }
            Ok(None) => {}
            Err(()) => self.lose((ev.source, Share::of(ev.change)), now, emit),
        }
    }

    /// The rate of `who` in the window of `now`; the `gap` of a window that ended is given.
    fn rate(&mut self, who: Who, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>)) -> &mut Rate {
        let rate = self.rate.entry(who).or_insert_with(|| Rate::new(now));
        if let Some(lost) = rate.roll(now) {
            emit(ManagerEvent::gap(who.0, lost), None);
        }
        rate
    }

    /// Whether a name lookup for `who` can give an event that is stored, and does not hold the reader again and again.
    fn may_ask(&mut self, who: Who, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>)) -> bool {
        let rate = self.rate(who, now, emit);
        rate.stored < who.1.bound() && rate.failed_lookups < limits::FAILED_LOOKUPS && rate.lookup_time < limits::LOOKUP_TIME
    }

    /// Counts one event of `who` that the task could not store (no device name, or the sender is
    /// not known). It is in the same count as the events over the rate bound: one `gap` line.
    fn lose(&mut self, who: Who, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>)) {
        self.rate(who, now, emit).lost += 1;
    }

    /// At the stop request: one `gap` for each share with a lost count over 0 (also in an open window).
    fn drain(&mut self, emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>)) {
        let lost = self.rate.iter_mut().map(|((source, _), rate)| (*source, std::mem::take(&mut rate.lost)));
        lost.filter(|(_, lost)| *lost > 0).for_each(|(source, lost)| emit(ManagerEvent::gap(source, lost), None));
    }

    /// The `gap` lines of the windows that ended before `now` with events over the bound.
    fn flush(&mut self, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>)) {
        let lost = self.rate.iter_mut().filter_map(|((source, _), rate)| Some((*source, rate.roll(now)?)));
        lost.for_each(|(source, lost)| emit(ManagerEvent::gap(source, lost), None));
    }
}

/// Reads one connection until it ends (`Some`) or until the stop request (`None`).
async fn follow<B: Bus>(
    mut bus: B,
    ifaces: &impl Fn() -> Arc<hot_add::IfaceRoles>,
    emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>),
    st: &mut State,
    stop: &mut watch::Receiver<bool>,
) -> Option<()> {
    st.no_bus = false;
    st.names.clear();
    st.lose_waiting(tokio::time::Instant::now(), emit);
    for (source, _) in SOURCES {
        check(&bus, source, st, emit, stop).await?;
    }
    let mut flush = tokio::time::interval(limits::WINDOW);
    // The lookup for the first event of `st.waiting`, and its start.
    let mut asked = None;
    loop {
        if st.waiting.is_empty() {
            asked = None;
        }
        if asked.is_none() {
            let now = tokio::time::Instant::now();
            asked = names::next_lookup(&bus, ifaces, now, emit, st).map(|(s, path)| (now, Box::pin(bus.device_name(s, &path))));
        }
        let answer = async {
            match &mut asked {
                Some((at, lookup)) => (*at, lookup.as_mut().await),
                None => std::future::pending().await,
            }
        };
        let msg = tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => return None,
            (at, answer) = answer => {
                asked = None;
                names::answered(&bus, at, answer, ifaces, emit, st);
                continue;
            }
            _ = flush.tick() => {
                st.flush(tokio::time::Instant::now(), emit);
                continue;
            }
            m = bus.next() => m,
        };
        match msg {
            None => return Some(()),
            Some(Err(e)) => tracing::debug!("D-Bus message not read: {e:#}"),
            Some(Ok(Received::Lost(source))) => st.lose((source, Share::Codes), tokio::time::Instant::now(), emit),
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
    emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>),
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
    emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>),
    st: &mut State,
) {
    let (now, at) = (tokio::time::Instant::now(), bus.now());
    match sig {
        Signal::Owner { source, up } => {
            st.names.retain(|((s, _), _), _| *s != source);
            // They are about a device of the program that ended.
            if st.waiting.front().is_some_and(|w| w.ev.source == source) {
                st.lose_waiting(now, emit);
            }
            for (_, rate) in st.rate.iter_mut().filter(|((s, _), _)| *s == source) {
                (rate.failed_lookups, rate.lookup_time) = (0, Duration::ZERO);
            }
            let change = if up { ManagerChange::ServiceUp } else { ManagerChange::ServiceDown };
            st.store(ManagerEvent::new(source, change), None, now, emit);
            match if up { bus.health(source).await } else { Err(ManagerNotSeen::NotRunning) } {
                Ok(()) => st.seen(source),
                Err(why) => st.not_seen(source, why, emit),
            }
        }
        Signal::Device { source, path, codes } => {
            for ev in codes.into_iter().map(|code| event(source, code)) {
                if Share::of(ev.change) == Share::Connect {
                    st.wait(Waits { path: path.clone(), ev, at }, now, emit);
                    continue;
                }
                let name = names::device_name(bus, source, &path, now, emit, st).await;
                st.store_named(ev, None, name, ifaces, now, emit);
            }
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
