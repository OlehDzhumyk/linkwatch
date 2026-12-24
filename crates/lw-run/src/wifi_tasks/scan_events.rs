//! The nl80211 `scan` listener on a blocking thread (task 0220 item 2): it feeds the [`ScanWatch`] that the tick
//! reads. The watch is down while the group is not open: a tick then has no `scan_external`, which is "not
//! known", never "no scan". That is the stored gap of this listener.
//!
//! The watch stays down for [`known_from`] after each open, also the first one: the start or the end of a scan can
//! be from before the open, and nobody heard it.
//!
//! The group is opened again when an adapter is back (the rule and its reason: `group`, task 0825):
//!
//! | what happened | the watch |
//! |---|---|
//! | an adapter is away | not known for its path; the other paths go on |
//! | an adapter is back, or a path is new | down for all paths, until the group is open again and [`known_from`] |
//! | the same, and the open fails | down; the listener ends, and the supervisor starts it again |
//! | the first open fails | down; one more try each minute |

use super::group::{self, GroupSource, Look, Paths, Rule};
use super::*;
use crate::scan_watch::{ScanSource, ScanWatch, listen_once};
use lw_sense::link::IfaceIndex;
use wifi::{ScanEdge, ScanEvent};

mod limits {
    use std::time::Duration;
    /// How often the index of each path is looked at. A tick (1 s) that ends before the look can say "no scan"
    /// after a reload, so the look comes at each receive that gave nothing.
    pub(super) const LOOK: Duration = Duration::from_millis(500);
}

/// No reader state names this listener: the tick says "not known".
const RULE: Rule = Rule { task: "scan_events", readers: &[], look: limits::LOOK };

/// Supervised: an error ends the task and its supervisor starts it again.
pub(crate) async fn scan_events_loop(ctx: Ctx) -> anyhow::Result<()> {
    let c = ctx.clone();
    tokio::task::spawn_blocking(move || scan_events_blocking(c)).await.context("scan_events thread")?
}

impl GroupSource for wifi::ScanListener {
    type Event = ScanEvent;
    fn next_events(&mut self) -> anyhow::Result<Option<Vec<ScanEvent>>> {
        wifi::ScanListener::next_events(self)
    }
    fn reopen(&mut self) -> anyhow::Result<()> {
        *self = Self::open(group::limits::RECV_TIMEOUT)?;
        Ok(())
    }
}

fn scan_events_blocking(ctx: Ctx) -> anyhow::Result<()> {
    let open = || wifi::ScanListener::open(group::limits::RECV_TIMEOUT);
    match start(&ctx, link::ifindex_sysfs, open, |d| sleep_blocking_until_stop(&ctx, d), clock::mono_ns) {
        Some(listener) => listen(&ctx, listener, clock::mono_ns),
        None => Ok(()),
    }
}

/// The listener with its open group. `None`: the stop request came first. `now_ns`: the monotonic time, read after
/// the open.
fn start<I: Fn(&str) -> IfaceIndex, S: GroupSource<Event = ScanEvent>>(
    ctx: &Ctx,
    index: I,
    open: impl FnMut() -> anyhow::Result<S>,
    sleep: impl FnMut(Duration) -> bool,
    now_ns: impl Fn() -> u64,
) -> Option<Listener<I, S>> {
    let (paths, from) = group::start(ctx, RULE, index, open, sleep)?;
    let named = paths.present();
    ctx.scans.reindex(named.clone());
    let known_from = Some(known_from(ctx, now_ns()));
    Some(Listener { paths, src: Heard { from, idle: false }, named, known_from, _down: DownAtEnd(ctx.scans.clone()) })
}

/// Listens until the stop request or an error.
fn listen<I: Fn(&str) -> IfaceIndex>(
    ctx: &Ctx,
    mut listener: Listener<I, impl GroupSource<Event = ScanEvent>>,
    now_ns: impl Fn() -> u64,
) -> anyhow::Result<()> {
    while !ctx.stopping() {
        listener.round(ctx, &now_ns)?;
    }
    Ok(())
}

/// The group as the source of [`listen_once`]. It keeps whether the last receive gave nothing.
struct Heard<S> {
    from: S,
    idle: bool,
}

impl<S: GroupSource<Event = ScanEvent>> ScanSource for Heard<S> {
    fn next_events(&mut self) -> anyhow::Result<Vec<ScanEvent>> {
        let got = self.from.next_events()?;
        self.idle = got.is_none();
        Ok(got.unwrap_or_default())
    }
}

/// The watch is down when the listener ends: at the stop, after an error and after a panic.
struct DownAtEnd(ScanWatch);

impl Drop for DownAtEnd {
    fn drop(&mut self) {
        self.0.set_up(false);
    }
}

struct Listener<I, S> {
    paths: Paths<I>,
    src: Heard<S>,
    /// The paths by index that the watch has.
    named: HashMap<u32, String>,
    /// The time of [`known_from`] of the last open. Until then the watch stays down. None: the watch can be up.
    known_from: Option<u64>,
    _down: DownAtEnd,
}

impl<I: Fn(&str) -> IfaceIndex, S: GroupSource<Event = ScanEvent>> Listener<I, S> {
    /// One receive. `now_ns`: the monotonic time, read after it.
    fn round(&mut self, ctx: &Ctx, now_ns: impl Fn() -> u64) -> anyhow::Result<()> {
        let watch = &ctx.scans;
        listen_once(watch, &mut self.src, || Duration::from_nanos(now_ns())).inspect_err(|e| warn!("scan listener read failed: {e:#}"))?;
        let now = now_ns();
        if watch.needs_index() {
            // An event of an index that no path has: the names are read again, also when no look is due.
            self.paths.learn(ctx);
            self.name(watch, now)?;
        }
        let look = self.paths.look(ctx, self.src.idle, now);
        if look != Look::NotDue {
            self.name(watch, now)?;
        }
        match look {
            Look::NotDue => {}
            Look::Wait => watch.set_up(false),
            Look::Reopen => {
                watch.set_up(false);
                self.paths.reopen(&mut self.src.from).inspect_err(|e| warn!("scan listener not open again: {e:#}"))?;
                self.known_from = Some(known_from(ctx, now_ns()));
            }
            Look::Seen(_) => {
                if self.known_from.is_none_or(|from| now >= from) {
                    self.known_from = None;
                    watch.set_up(true);
                }
            }
        }
        Ok(())
    }

    /// Gives the paths of now to the watch. The scan of an adapter that is away has ended: the kernel can give its
    /// index to another path.
    fn name(&mut self, watch: &ScanWatch, now: u64) -> anyhow::Result<()> {
        let named = self.paths.present();
        let away = self.named.iter().filter(|(ifindex, name)| named.get(ifindex) != Some(name));
        let ends = away.map(|(&ifindex, _)| ScanEvent { ifindex, edge: ScanEdge::End }).collect();
        listen_once(watch, &mut Ends(ends), || Duration::from_nanos(now))?;
        watch.reindex(named.clone());
        self.named = named;
        Ok(())
    }
}

/// Ends of scans that the kernel did not send.
struct Ends(Vec<ScanEvent>);

impl ScanSource for Ends {
    fn next_events(&mut self) -> anyhow::Result<Vec<ScanEvent>> {
        Ok(std::mem::take(&mut self.0))
    }
}

/// The time from which the scans of a tick are known after an open at `opened` (monotonic). Each tick that ends then
/// began [`EXTERNAL_SCAN_MAX_S`](wifi::scan_limits::EXTERNAL_SCAN_MAX_S) or more after the open. So a scan that nobody
/// heard start is over, and a scan that nobody heard end is closed in the tracker.
fn known_from(ctx: &Ctx, opened: u64) -> u64 {
    let iv = &ctx.cfg.intervals;
    // The longest tick: a probe waits for its timeout, and one period more for a busy host.
    let tick = Duration::from_millis(iv.probe_ms.saturating_add(iv.probe_timeout_ms));
    let wait = tick.saturating_add(wifi::scan_limits::EXTERNAL_SCAN_MAX_S);
    opened.saturating_add(u64::try_from(wait.as_nanos()).unwrap_or(u64::MAX))
}

#[cfg(test)]
#[path = "scan_events_tests.rs"]
mod tests;
