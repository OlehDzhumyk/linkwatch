//! The interface names of the device paths: the kept answers, the lookups, and the `connect_status` events that wait
//! for one (task 0677). A status code must not delay a disconnect, so the reader does not wait for its lookup.

use super::*;
use std::collections::VecDeque;

/// The `connect_status` events without a name yet, oldest first. At most one lookup runs, and it is for the first
/// one. Only wpa_supplicant sends such events.
pub(super) type Waiting = VecDeque<Waits>;

/// An event that waits for the name of the device at `path`.
pub(super) struct Waits {
    pub(super) path: String,
    pub(super) ev: ManagerEvent,
    /// When the reader took its signal.
    pub(super) at: MadeAt,
}

/// The answer of a source for a device path.
pub(super) struct Name {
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

/// The kept answer for `path` that `who` may use and that is `good`.
fn kept(st: &State, who: Who, path: &str, good: impl Fn(&Name) -> bool) -> Option<Option<String>> {
    let mut names = who.1.names().iter().filter_map(|share| st.names.get(&((who.0, *share), path.to_string())));
    names.find(|n| good(n)).map(|n| n.name.clone())
}

/// The kernel index of the interface with the name `n` now.
fn index_now<B: Bus>(bus: &B, n: &Name) -> Option<u32> {
    n.name.as_deref().and_then(|n| bus.index_of(n))
}

/// The answer that is still true.
fn current<B: Bus>(bus: &B, who: Who, path: &str, now: tokio::time::Instant, st: &State) -> Option<Option<String>> {
    kept(st, who, path, |n| n.holds(index_now(bus, n), now))
}

/// Without a new answer, a name that is only too old is still the best one.
fn old<B: Bus>(bus: &B, who: Who, path: &str, st: &State) -> Result<Option<String>, ()> {
    kept(st, who, path, |n| n.same_interface(index_now(bus, n))).ok_or(())
}

/// The interface name of the device at `path` for an event of `Share::Codes`, from the answers kept or from the source.
/// Err: the lookup failed or may not run (not kept, the next signal asks again), and there is no old name of
/// the same interface; the caller counts the event as lost.
pub(super) async fn device_name<B: Bus>(
    bus: &B,
    source: ManagerSource,
    path: &str,
    now: tokio::time::Instant,
    emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>),
    st: &mut State,
) -> Result<Option<String>, ()> {
    let who = (source, Share::Codes);
    if let Some(name) = current(bus, who, path, now, st) {
        return Ok(name);
    }
    if !st.may_ask(who, now, emit) {
        return old(bus, who, path, st);
    }
    let answer = bus.device_name(source, path).await;
    st.rate(who, now, emit).lookup_time += now.elapsed();
    keep(bus, who, path, now, answer, emit, st)
}

/// Keeps the answer of a lookup that started at `at`, and gives the name to use.
fn keep<B: Bus>(
    bus: &B,
    who: Who,
    path: &str,
    at: tokio::time::Instant,
    answer: anyhow::Result<Option<String>>,
    emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>),
    st: &mut State,
) -> Result<Option<String>, ()> {
    let rate = st.rate(who, at, emit);
    match answer {
        Ok(name) => {
            rate.failed_lookups = 0;
            if st.names.keys().filter(|((_, share), _)| *share == who.1).count() >= limits::NAMES {
                st.names.retain(|((_, share), _), _| *share != who.1);
            }
            let index = name.as_deref().and_then(|n| bus.index_of(n));
            st.names.insert((who, path.to_string()), Name { name: name.clone(), index, at });
            Ok(name)
        }
        Err(e) => {
            rate.failed_lookups += 1;
            tracing::debug!("D-Bus device name not read: {e:#}");
            old(bus, who, path, st)
        }
    }
}

/// Stores or counts the first waiting events that need no lookup. Returns the device to ask for the next one.
pub(super) fn next_lookup<B: Bus>(
    bus: &B,
    ifaces: &impl Fn() -> Arc<hot_add::IfaceRoles>,
    now: tokio::time::Instant,
    emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>),
    st: &mut State,
) -> Option<(ManagerSource, String)> {
    while let Some(Waits { path, ev, at }) = st.waiting.pop_front() {
        let who = (ev.source, Share::Connect);
        let name = match current(bus, who, &path, now, st) {
            Some(name) => Ok(name),
            None if st.may_ask(who, now, emit) => {
                let ask = (ev.source, path.clone());
                st.waiting.push_front(Waits { path, ev, at });
                return Some(ask);
            }
            None => old(bus, who, &path, st),
        };
        st.store_named(ev, Some(at), name, ifaces, now, emit);
    }
    None
}

/// The answer of the lookup for the first waiting event. It is for each event of the same device, also when it is an
/// error: so a source that hangs makes them late by one call, not by one call for each.
pub(super) fn answered<B: Bus>(
    bus: &B,
    at: tokio::time::Instant,
    answer: anyhow::Result<Option<String>>,
    ifaces: &impl Fn() -> Arc<hot_add::IfaceRoles>,
    emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>),
    st: &mut State,
) {
    let Some((path, source)) = st.waiting.front().map(|w| (w.path.clone(), w.ev.source)) else { return };
    let name = keep(bus, (source, Share::Connect), &path, at, answer, emit, st);
    let (same, others) = std::mem::take(&mut st.waiting).into_iter().partition(|w| w.path == path);
    st.waiting = others;
    let same: Waiting = same;
    for Waits { ev, at, .. } in same {
        st.store_named(ev, Some(at), name.clone(), ifaces, tokio::time::Instant::now(), emit);
    }
}

impl State {
    /// Adds a `connect_status` that has no name yet. More than one window stores cannot wait: it is counted as lost.
    pub(super) fn wait(&mut self, waits: Waits, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>)) {
        if self.waiting.len() < limits::CONNECT_PER_WINDOW as usize {
            self.waiting.push_back(waits);
        } else {
            self.lose((waits.ev.source, Share::Connect), now, emit);
        }
    }

    /// Counts each waiting event as lost: the connection, the source or the run ended before its name came.
    pub(super) fn lose_waiting(&mut self, now: tokio::time::Instant, emit: &mut impl FnMut(ManagerEvent, Option<MadeAt>)) {
        for waits in std::mem::take(&mut self.waiting) {
            self.lose((waits.ev.source, Share::Connect), now, emit);
        }
    }
}
