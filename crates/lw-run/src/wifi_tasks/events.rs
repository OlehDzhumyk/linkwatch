//! The nl80211 `mlme` listener on a blocking thread: disconnects with their reason, channel switches, connects,
//! roams, and the notices of the kernel about the radio link (task 0649), at the time the kernel reports them.
//!
//! The reader state `wifi_notices` says for each Wi-Fi path that the group is open. It never says that the
//! driver sends a notice: `radio_notice_support` keeps the two apart.
//!
//! When the module cfg80211 is loaded again, the kernel takes each open socket out of its group and sets no
//! error: the socket is silent for ever. A reload makes each Wi-Fi interface again, so a path with another
//! kernel index than at the open is the sign, and the group is opened again:
//!
//! | what happened | the listener |
//! |---|---|
//! | an adapter is back, without or with a reload | opens the group again and stores a `gap`; `on` after the next receive |
//! | the same, and the open fails | stores a `gap`, ends, and the supervisor starts it again; never `on` until the group is open |
//! | two adapters, one is back | as the first row; the other path is `not_here` |
//! | a reload while no Wi-Fi adapter is there | nothing until one is there; then as the first row |
//! | a path that was not there at the open | as the first row: a reload before it cannot be excluded |
//!
//! The session has a second `on` only when the state changed between: without a change, the `gap` (and a
//! `task_restart`, when the open failed) marks the time.

use super::*;
use crate::model::{RadioNotice, RadioNoticeEvent};
use lw_sense::link::IfaceIndex;
use std::collections::BTreeMap;
use wifi::{MlmeEvent, NoticeBound};

mod limits {
    use std::time::Duration;
    /// Longest wait of one receive: the task sees a stop request at least this often.
    pub(super) const RECV_TIMEOUT: Duration = Duration::from_millis(500);
    /// The time between two tries to open the group. A fault that stays costs one try a minute, and the reader
    /// state is `failed` after three tries.
    pub(super) const RETRY_OPEN: Duration = Duration::from_secs(60);
    /// How often the state of each path is looked at: one small file for each path. An adapter that is away for
    /// three looks (30 s) has no open source.
    pub(super) const LOOK: Duration = Duration::from_secs(10);
}

pub(crate) async fn wifi_events_loop(ctx: Ctx) -> anyhow::Result<()> {
    on_thread(ctx, wifi_events_blocking).await
}

/// Runs the listener on a blocking thread. A panic of it leaves a `gap`: its counts are lost with it.
async fn on_thread(ctx: Ctx, listen: impl FnOnce(Ctx) -> anyhow::Result<()> + Send + 'static) -> anyhow::Result<()> {
    let c = ctx.clone();
    let end = tokio::task::spawn_blocking(move || listen(c)).await;
    if end.as_ref().is_err_and(|e| e.is_panic()) {
        ctx.emit(EventKind::RadioNotice(RadioNoticeEvent::new(RadioNotice::Gap, None)));
    }
    end.context("wifi_events thread")?
}

/// The kernel indexes of the Wi-Fi paths.
pub(crate) fn build_ifindex_map(ifaces: &[(String, IfaceRole)]) -> HashMap<u32, String> {
    let wifi = ifaces.iter().filter(|(_, role)| *role == IfaceRole::Wifi);
    wifi.filter_map(|(name, _)| Some((link::ifindex_sysfs(name).known()?, name.clone()))).collect()
}

/// What the listener reads: the nl80211 group in use, a script in tests.
trait MlmeSource {
    /// None: nothing arrived.
    fn next_events(&mut self) -> anyhow::Result<Option<Vec<MlmeEvent>>>;
    /// Joins the group of now with a new socket.
    fn reopen(&mut self) -> anyhow::Result<()>;
}

impl MlmeSource for wifi::Nl80211Events {
    fn next_events(&mut self) -> anyhow::Result<Option<Vec<MlmeEvent>>> {
        wifi::Nl80211Events::next_events(self)
    }
    fn reopen(&mut self) -> anyhow::Result<()> {
        *self = Self::open(limits::RECV_TIMEOUT)?;
        Ok(())
    }
}

fn wifi_events_blocking(ctx: Ctx) -> anyhow::Result<()> {
    let open = || wifi::Nl80211Events::open(limits::RECV_TIMEOUT);
    match start(&ctx, link::ifindex_sysfs, open, |d| sleep_blocking_until_stop(&ctx, d)) {
        Some((listener, src)) => listen(&ctx, listener, src, clock::mono_ns),
        None => Ok(()),
    }
}

/// A listener that knows the index of each path, with its open group. The index is read before the open: a
/// reload between the two then shows as a new index. `None`: the stop request came first.
fn start<I: Fn(&str) -> IfaceIndex, S>(
    ctx: &Ctx,
    index: I,
    mut open: impl FnMut() -> anyhow::Result<S>,
    sleep: impl FnMut(Duration) -> bool,
) -> Option<(Listener<I>, S)> {
    let mut listener = Listener::new(index);
    let learn_and_open = || {
        listener.learn(ctx);
        open()
    };
    let src = open_source(ctx, learn_and_open, sleep)?;
    listener.opened();
    Some((listener, src))
}

/// Listens until the stop request or an error.
fn listen<I: Fn(&str) -> IfaceIndex>(
    ctx: &Ctx,
    mut listener: Listener<I>,
    mut src: impl MlmeSource,
    now_ns: impl Fn() -> u64,
) -> anyhow::Result<()> {
    let mut end = Ok(());
    while end.is_ok() && !ctx.stopping() {
        end = listener.round(ctx, &mut src, &now_ns);
    }
    listener.finish(ctx);
    end
}

/// Opens the group, and tries again each [`limits::RETRY_OPEN`]. `None`: the stop request came first (`sleep`
/// returns true then).
fn open_source<S>(ctx: &Ctx, mut open: impl FnMut() -> anyhow::Result<S>, mut sleep: impl FnMut(Duration) -> bool) -> Option<S> {
    let mut warned = false;
    loop {
        // Opened when the first Wi-Fi path is there (auto mode starts this task with none, task 0457).
        match open_when_wifi(ctx, &mut open) {
            Ok(src) => return src,
            Err(e) => {
                if !warned {
                    warn!("wifi_events listener not open, retry every {} s: {e:#}", limits::RETRY_OPEN.as_secs());
                    warned = true;
                }
                ctx.note_wifi_closed(&[ReaderName::WifiNotices], &e);
            }
        }
        if sleep(limits::RETRY_OPEN) {
            return None;
        }
    }
}

/// The kernel indexes of one path.
#[derive(Debug)]
struct Known {
    /// The last one that was read. It stays when the adapter goes away: the kernel's last messages about the
    /// adapter come after its files are gone.
    now: u32,
    before: Option<u32>,
    /// `now` at the time of the open. None: the path had no index then.
    at_open: Option<u32>,
}

struct Listener<I> {
    /// The kernel index of an interface name.
    index: I,
    /// The Wi-Fi paths that had an index since the start. An index, also one from before, is at one path only.
    paths: BTreeMap<String, Known>,
    bound: NoticeBound,
    /// The time and the count of the paths of the last look.
    looked: Option<(u64, usize)>,
}

impl<I: Fn(&str) -> IfaceIndex> Listener<I> {
    fn new(index: I) -> Self {
        Self { index, paths: BTreeMap::new(), bound: NoticeBound::default(), looked: None }
    }

    /// Reads the index of each Wi-Fi path. A rename keeps the index: it then belongs to the new name.
    fn learn(&mut self, ctx: &Ctx) -> Vec<(String, IfaceIndex)> {
        let read: Vec<_> = wifi_paths(ctx).into_iter().map(|w| (w.clone(), (self.index)(&w))).collect();
        for (w, idx) in read.iter().filter_map(|(w, i)| Some((w, i.known()?))) {
            self.paths.retain(|name, k| {
                if name != w {
                    k.before = k.before.filter(|b| *b != idx);
                }
                name == w || k.now != idx
            });
            let k = self.paths.entry(w.clone()).or_insert(Known { now: idx, before: None, at_open: None });
            if k.now != idx {
                (k.before, k.now) = (Some(k.now), idx);
            }
        }
        read
    }

    /// The group was opened after the last [`Self::learn`].
    fn opened(&mut self) {
        self.paths.values_mut().for_each(|k| k.at_open = Some(k.now));
    }

    /// One receive. `now_ns`: the monotonic time, read after it. An error ends the listener: what comes until the
    /// next one is open is missing, so there is a `gap`.
    fn round(&mut self, ctx: &Ctx, src: &mut impl MlmeSource, now_ns: impl Fn() -> u64) -> anyhow::Result<()> {
        let got = src.next_events();
        let now = now_ns();
        for gap in self.bound.due(now) {
            ctx.emit(EventKind::RadioNotice(gap));
        }
        let events = got.inspect_err(|e| self.failed(ctx, e, now))?;
        // Only after a receive that worked: an open socket alone proves nothing.
        if self.look(ctx, events.is_none(), now) {
            src.reopen().inspect_err(|e| self.failed(ctx, e, now))?;
            info!("wifi_events: a Wi-Fi interface is new, the group is open again");
            self.opened();
            self.lost(ctx, now);
        }
        for ev in events.into_iter().flatten() {
            self.take(ctx, ev, now);
        }
        Ok(())
    }

    fn failed(&mut self, ctx: &Ctx, e: &anyhow::Error, now: u64) {
        warn!("wifi_events listener failed: {e:#}");
        self.lost(ctx, now);
        ctx.note_wifi_closed(&[ReaderName::WifiNotices], e);
    }

    /// Messages of the group can be missing before this time.
    fn lost(&mut self, ctx: &Ctx, now: u64) {
        self.store(ctx, RadioNoticeEvent::new(RadioNotice::Gap, None), now);
    }

    /// The counts of the notices over the bound that no event has yet.
    fn finish(&mut self, ctx: &Ctx) {
        for gap in self.bound.flush() {
            ctx.emit(EventKind::RadioNotice(gap));
        }
    }

    /// Says for each Wi-Fi path that the source is open, or that its adapter is away. True: the group must be
    /// opened again first, so nothing was said. That waits for an `idle` receive: a socket that still gives
    /// messages is in its group, and what waits in it must not be lost.
    fn look(&mut self, ctx: &Ctx, idle: bool, now: u64) -> bool {
        let count = wifi_paths(ctx).len();
        let every = u64::try_from(limits::LOOK.as_nanos()).unwrap_or(u64::MAX);
        if self.looked.is_some_and(|(at, before)| before == count && now.saturating_sub(at) < every) {
            return false;
        }
        let paths = self.learn(ctx);
        if self.paths.values().any(|k| k.at_open != Some(k.now)) {
            return idle;
        }
        self.looked = Some((now, count));
        for (w, index) in &paths {
            let read = match index {
                IfaceIndex::Known(_) => Read::Good,
                IfaceIndex::Gone => Read::Bad(ReaderWhy::NoSource),
                IfaceIndex::Unreadable => Read::Bad(ReaderWhy::Unreadable),
            };
            ctx.note_read(ReaderName::WifiNotices, Some(w), read);
        }
        false
    }

    /// The Wi-Fi path of a kernel index. None: an interface that is not measured. It reads the names of now: a
    /// rename since the last look must not give the message to another adapter.
    fn path(&mut self, ctx: &Ctx, ifindex: u32) -> Option<String> {
        self.learn(ctx);
        let mut paths = self.paths.iter();
        paths.find(|(_, k)| k.now == ifindex || k.before == Some(ifindex)).map(|(name, _)| name.clone())
    }

    fn store(&mut self, ctx: &Ctx, ev: RadioNoticeEvent, now: u64) {
        if let Some(ev) = self.bound.admit(ev, now) {
            ctx.emit(EventKind::RadioNotice(ev));
        }
    }

    fn take(&mut self, ctx: &Ctx, ev: MlmeEvent, now: u64) {
        match ev {
            MlmeEvent::Disconnect { ifindex, bssid, reason_code, by_ap, timed_out } => {
                let Some(iface) = self.path(ctx, ifindex) else { return };
                let reason = reason_code.map(|c| wifi::nl80211::reason_name(c).to_string());
                ctx.emit(EventKind::WifiDisconnect { iface, bssid, reason_code, reason, by_ap, timed_out });
            }
            MlmeEvent::ChannelSwitch { ifindex, .. } | MlmeEvent::Associated { ifindex, .. } => {
                let Some(iface) = self.path(ctx, ifindex) else { return };
                // Under the lock of the live station, as the poll: one event per change.
                let change = ctx.live.update(|s| wifi::mlme_change(&iface, s.ifaces.get_mut(&iface).and_then(|i| i.wifi.as_mut()), &ev));
                ctx.emit_all(change.into_iter().collect());
            }
            MlmeEvent::Notice { ifindex, notice, packets } => {
                let Some(iface) = self.path(ctx, ifindex) else { return };
                self.store(ctx, RadioNoticeEvent { packets, ..RadioNoticeEvent::new(notice, Some(&iface)) }, now);
            }
            MlmeEvent::Lost => self.lost(ctx, now),
        }
    }
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
