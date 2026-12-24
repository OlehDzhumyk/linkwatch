//! The nl80211 `mlme` listener on a blocking thread: disconnects with their reason, channel switches, connects,
//! roams, and the notices of the kernel about the radio link (task 0649), at the time the kernel reports them.
//!
//! The reader state `wifi_notices` says for each Wi-Fi path that the group is open. It never says that the
//! driver sends a notice: `radio_notice_support` keeps the two apart.
//!
//! The group is opened again when an adapter is back (the rule and its reason: `group`):
//!
//! | what happened | the listener |
//! |---|---|
//! | an adapter is back, or a path is new | opens the group again and stores a `gap`; `on` after the next receive |
//! | the same, and the open fails | stores a `gap`, ends, and the supervisor starts it again; never `on` until the group is open |
//! | two adapters, one is back | as the first row; the other path is `not_here` |
//!
//! The session has a second `on` only when the state changed between: without a change, the `gap` (and a
//! `task_restart`, when the open failed) marks the time.

use super::group::{self, GroupSource, Look, Paths, Rule};
use super::*;
use crate::model::{RadioNotice, RadioNoticeEvent};
use lw_sense::link::IfaceIndex;
use wifi::{MlmeEvent, NoticeBound};

mod limits {
    use std::time::Duration;
    /// How often the state of each path is looked at. An adapter that is away for three looks (30 s) has no open
    /// source.
    pub(super) const LOOK: Duration = Duration::from_secs(10);
}

const RULE: Rule = Rule { task: "wifi_events", readers: &[ReaderName::WifiNotices], look: limits::LOOK };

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

impl GroupSource for wifi::Nl80211Events {
    type Event = MlmeEvent;
    fn next_events(&mut self) -> anyhow::Result<Option<Vec<MlmeEvent>>> {
        wifi::Nl80211Events::next_events(self)
    }
    fn reopen(&mut self) -> anyhow::Result<()> {
        *self = Self::open(group::limits::RECV_TIMEOUT)?;
        Ok(())
    }
}

fn wifi_events_blocking(ctx: Ctx) -> anyhow::Result<()> {
    let open = || wifi::Nl80211Events::open(group::limits::RECV_TIMEOUT);
    match start(&ctx, link::ifindex_sysfs, open, |d| sleep_blocking_until_stop(&ctx, d)) {
        Some((listener, src)) => listen(&ctx, listener, src, clock::mono_ns),
        None => Ok(()),
    }
}

/// The listener with its open group. `None`: the stop request came first.
fn start<I: Fn(&str) -> IfaceIndex, S>(
    ctx: &Ctx,
    index: I,
    open: impl FnMut() -> anyhow::Result<S>,
    sleep: impl FnMut(Duration) -> bool,
) -> Option<(Listener<I>, S)> {
    let (paths, src) = group::start(ctx, RULE, index, open, sleep)?;
    Some((Listener { paths, bound: NoticeBound::default() }, src))
}

/// Listens until the stop request or an error.
fn listen<I: Fn(&str) -> IfaceIndex>(
    ctx: &Ctx,
    mut listener: Listener<I>,
    mut src: impl GroupSource<Event = MlmeEvent>,
    now_ns: impl Fn() -> u64,
) -> anyhow::Result<()> {
    let mut end = Ok(());
    while end.is_ok() && !ctx.stopping() {
        end = listener.round(ctx, &mut src, &now_ns);
    }
    listener.finish(ctx);
    end
}

struct Listener<I> {
    paths: Paths<I>,
    bound: NoticeBound,
}

impl<I: Fn(&str) -> IfaceIndex> Listener<I> {
    /// One receive. `now_ns`: the monotonic time, read after it. An error ends the listener: what comes until the
    /// next one is open is missing, so there is a `gap`.
    fn round(&mut self, ctx: &Ctx, src: &mut impl GroupSource<Event = MlmeEvent>, now_ns: impl Fn() -> u64) -> anyhow::Result<()> {
        let got = src.next_events();
        let now = now_ns();
        for gap in self.bound.due(now) {
            ctx.emit(EventKind::RadioNotice(gap));
        }
        let events = got.inspect_err(|e| self.failed(ctx, e, now))?;
        let look = self.paths.look(ctx, events.is_none(), now);
        if let Look::Seen(read) = &look {
            note_open(ctx, read);
        }
        // Before the open: the messages are from before it.
        for ev in events.into_iter().flatten() {
            self.take(ctx, ev, now);
        }
        if look == Look::Reopen {
            self.paths.reopen(src).inspect_err(|e| self.failed(ctx, e, now))?;
            self.lost(ctx, now);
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

    fn store(&mut self, ctx: &Ctx, ev: RadioNoticeEvent, now: u64) {
        if let Some(ev) = self.bound.admit(ev, now) {
            ctx.emit(EventKind::RadioNotice(ev));
        }
    }

    fn take(&mut self, ctx: &Ctx, ev: MlmeEvent, now: u64) {
        match ev {
            MlmeEvent::Disconnect { ifindex, bssid, reason_code, by_ap, timed_out } => {
                let Some(iface) = self.paths.path(ctx, ifindex) else { return };
                let reason = reason_code.map(|c| wifi::nl80211::reason_name(c).to_string());
                ctx.emit(EventKind::WifiDisconnect { iface, bssid, reason_code, reason, by_ap, timed_out });
            }
            MlmeEvent::ChannelSwitch { ifindex, .. } | MlmeEvent::Associated { ifindex, .. } => {
                let Some(iface) = self.paths.path(ctx, ifindex) else { return };
                // Under the lock of the live station, as the poll: one event per change.
                let change = ctx.live.update(|s| wifi::mlme_change(&iface, s.ifaces.get_mut(&iface).and_then(|i| i.wifi.as_mut()), &ev));
                ctx.emit_all(change.into_iter().collect());
            }
            MlmeEvent::Notice { ifindex, notice, packets } => {
                let Some(iface) = self.paths.path(ctx, ifindex) else { return };
                self.store(ctx, RadioNoticeEvent { packets, ..RadioNoticeEvent::new(notice, Some(&iface)) }, now);
            }
            MlmeEvent::Lost => self.lost(ctx, now),
        }
    }
}

/// Says for each Wi-Fi path that the source is open, or that its adapter is away.
fn note_open(ctx: &Ctx, paths: &[(String, IfaceIndex)]) {
    for (w, index) in paths {
        let read = match index {
            IfaceIndex::Known(_) => Read::Good,
            IfaceIndex::Gone => Read::Bad(ReaderWhy::NoSource),
            IfaceIndex::Unreadable => Read::Bad(ReaderWhy::Unreadable),
        };
        ctx.note_read(ReaderName::WifiNotices, Some(w), read);
    }
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
