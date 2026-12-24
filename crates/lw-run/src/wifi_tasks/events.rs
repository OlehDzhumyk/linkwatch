//! The nl80211 `mlme` listener on a blocking thread: disconnects with their reason, channel switches, connects,
//! roams, and the notices of the kernel about the radio link (task 0649), at the time the kernel reports them.
//!
//! The reader state `wifi_notices` says for each Wi-Fi path that the group is open. It never says that the
//! driver sends a notice: `radio_notice_support` keeps the two apart.

use super::*;
use crate::model::{RadioNotice, RadioNoticeEvent};
use lw_sense::link::IfaceIndex;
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
    let c = ctx.clone();
    tokio::task::spawn_blocking(move || wifi_events_blocking(c)).await.context("wifi_events thread")?
}

/// The kernel indexes of the Wi-Fi paths.
pub(crate) fn build_ifindex_map(ifaces: &[(String, IfaceRole)]) -> HashMap<u32, String> {
    index_map(ifaces, link::ifindex_sysfs)
}

fn index_map(ifaces: &[(String, IfaceRole)], index: impl Fn(&str) -> IfaceIndex) -> HashMap<u32, String> {
    let wifi = ifaces.iter().filter(|(_, role)| *role == IfaceRole::Wifi);
    wifi.filter_map(|(name, _)| Some((index(name).known()?, name.clone()))).collect()
}

/// What the listener reads: the nl80211 group in use, a script in tests.
trait MlmeSource {
    fn next_events(&mut self) -> anyhow::Result<Vec<MlmeEvent>>;
}

impl MlmeSource for wifi::Nl80211Events {
    fn next_events(&mut self) -> anyhow::Result<Vec<MlmeEvent>> {
        wifi::Nl80211Events::next_events(self)
    }
}

fn wifi_events_blocking(ctx: Ctx) -> anyhow::Result<()> {
    let open = || wifi::Nl80211Events::open(limits::RECV_TIMEOUT);
    let Some(mut src) = open_source(&ctx, open, |d| sleep_blocking_until_stop(&ctx, d)) else { return Ok(()) };
    let mut listener = Listener::new(link::ifindex_sysfs);
    let mut end = Ok(());
    while end.is_ok() && !ctx.stopping() {
        end = listener.round(&ctx, &mut src, clock::mono_ns);
    }
    listener.finish(&ctx);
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

struct Listener<I> {
    /// The kernel index of an interface name.
    index: I,
    /// The Wi-Fi paths by index. An index that is not in it makes a new map: a path that joined, or an adapter
    /// that came back with a new index.
    paths: HashMap<u32, String>,
    bound: NoticeBound,
    /// The time and the count of the paths of the last look.
    looked: Option<(u64, usize)>,
}

impl<I: Fn(&str) -> IfaceIndex> Listener<I> {
    fn new(index: I) -> Self {
        Self { index, paths: HashMap::new(), bound: NoticeBound::default(), looked: None }
    }

    /// One receive. `now_ns`: the monotonic time, read after it. An error ends the listener: what comes until the
    /// next one is open is missing, so there is a `gap`.
    fn round(&mut self, ctx: &Ctx, src: &mut impl MlmeSource, now_ns: impl Fn() -> u64) -> anyhow::Result<()> {
        let got = src.next_events();
        let now = now_ns();
        for gap in self.bound.due(now) {
            ctx.emit(EventKind::RadioNotice(gap));
        }
        let events = got.inspect_err(|e| {
            warn!("wifi_events read failed: {e:#}");
            self.store(ctx, RadioNoticeEvent::new(RadioNotice::Gap, None), now);
            ctx.note_wifi_closed(&[ReaderName::WifiNotices], e);
        })?;
        // Only after a receive that worked: an open socket alone proves nothing.
        self.look(ctx, now);
        for ev in events {
            self.take(ctx, ev, now);
        }
        Ok(())
    }

    /// The counts of the notices over the bound that no event has yet.
    fn finish(&mut self, ctx: &Ctx) {
        for gap in self.bound.flush() {
            ctx.emit(EventKind::RadioNotice(gap));
        }
    }

    /// Says for each Wi-Fi path that the source is open, or that its adapter is away.
    fn look(&mut self, ctx: &Ctx, now: u64) {
        let paths = wifi_paths(ctx);
        let every = u64::try_from(limits::LOOK.as_nanos()).unwrap_or(u64::MAX);
        if self.looked.is_some_and(|(at, count)| count == paths.len() && now.saturating_sub(at) < every) {
            return;
        }
        self.looked = Some((now, paths.len()));
        for w in &paths {
            let read = match (self.index)(w) {
                IfaceIndex::Known(_) => Read::Good,
                IfaceIndex::Gone => Read::Bad(ReaderWhy::NoSource),
                IfaceIndex::Unreadable => Read::Bad(ReaderWhy::Unreadable),
            };
            ctx.note_read(ReaderName::WifiNotices, Some(w), read);
        }
    }

    /// The Wi-Fi path of a kernel index. None: an interface that is not measured.
    fn path(&mut self, ctx: &Ctx, ifindex: u32) -> Option<String> {
        if !self.paths.contains_key(&ifindex) {
            self.paths = index_map(&ctx.ifaces.get(), &self.index);
        }
        self.paths.get(&ifindex).cloned()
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
            MlmeEvent::Lost => self.store(ctx, RadioNoticeEvent::new(RadioNotice::Gap, None), now),
        }
    }
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
