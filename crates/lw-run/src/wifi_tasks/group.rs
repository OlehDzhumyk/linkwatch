//! When a listener of an nl80211 multicast group opens its group again (tasks 0649, 0825). The one place of
//! this rule: `events` (group `mlme`) and `scan_events` (group `scan`) use it.
//!
//! When the module cfg80211 is loaded again, the kernel takes each open socket out of its group and sets no
//! error: the socket is silent for ever. A reload makes each Wi-Fi interface again, so a path with another
//! kernel index than at the open is the sign, and the group is opened again:
//!
//! | what happened | [`Look`] |
//! |---|---|
//! | an adapter is back, without or with a reload | `Reopen` |
//! | the same, and messages still come | `Wait`, then `Reopen` after a receive that gave nothing, or after one period |
//! | a reload while no Wi-Fi adapter is there | `Seen` until one is there; then as the first row |
//! | a path that was not there at the open | as the first row: a reload before it cannot be excluded |
//!
//! Messages can be missing before a `Reopen`: the listener says so in its own records.

use super::*;
use lw_sense::link::IfaceIndex;
use std::collections::BTreeMap;

pub(super) mod limits {
    use std::time::Duration;
    /// Longest wait of one receive: the task sees a stop request at least this often.
    pub(in crate::wifi_tasks) const RECV_TIMEOUT: Duration = Duration::from_millis(500);
    /// The time between two tries to open a group. A fault that stays costs one try a minute, and a reader state
    /// is `failed` after three tries.
    pub(in crate::wifi_tasks) const RETRY_OPEN: Duration = Duration::from_secs(60);
}

/// What differs between the listeners.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rule {
    /// The task, for the log.
    pub(super) task: &'static str,
    /// The readers that do not read while the group is not open.
    pub(super) readers: &'static [ReaderName],
    /// The time between two looks at the index of each path: one small file for each path. It is also the
    /// longest wait for a pause in the messages before the group is opened again.
    pub(super) look: Duration,
}

/// What a listener reads: an nl80211 group in use, a script in tests.
pub(super) trait GroupSource {
    type Event;
    /// None: nothing arrived.
    fn next_events(&mut self) -> anyhow::Result<Option<Vec<Self::Event>>>;
    /// Joins the group of now with a new socket.
    fn reopen(&mut self) -> anyhow::Result<()>;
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
    /// False: the last read found no adapter. A read that failed changes nothing.
    there: bool,
}

/// What a look at the paths found.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Look {
    /// The next look is later.
    NotDue,
    /// The group must be opened again, but messages still come: what waits in the socket is read first.
    Wait,
    /// Open the group again now ([`Paths::reopen`]).
    Reopen,
    /// The group is open for each path. The index of each path.
    Seen(Vec<(String, IfaceIndex)>),
}

/// The Wi-Fi paths and their kernel indexes, as one listener knows them.
pub(super) struct Paths<I> {
    rule: Rule,
    /// The kernel index of an interface name.
    index: I,
    /// The paths that had an index since the start. An index, also one from before, is at one path only.
    known: BTreeMap<String, Known>,
    /// The time and the count of the paths of the last look since the open.
    looked: Option<(u64, usize)>,
    /// The time of the look that found a new index, while messages still come.
    waits: Option<u64>,
}

/// The paths with the index of each one, and the open group. The index is read before the open: a reload between
/// the two then shows as a new index. `None`: the stop request came first.
pub(super) fn start<I: Fn(&str) -> IfaceIndex, S>(
    ctx: &Ctx,
    rule: Rule,
    index: I,
    mut open: impl FnMut() -> anyhow::Result<S>,
    sleep: impl FnMut(Duration) -> bool,
) -> Option<(Paths<I>, S)> {
    let mut paths = Paths { rule, index, known: BTreeMap::new(), looked: None, waits: None };
    let learn_and_open = || {
        paths.learn(ctx);
        open()
    };
    let src = open_source(ctx, rule, learn_and_open, sleep)?;
    paths.opened();
    Some((paths, src))
}

/// Opens the group, and tries again each [`limits::RETRY_OPEN`]. `None`: the stop request came first (`sleep`
/// returns true then).
pub(super) fn open_source<S>(
    ctx: &Ctx,
    rule: Rule,
    mut open: impl FnMut() -> anyhow::Result<S>,
    mut sleep: impl FnMut(Duration) -> bool,
) -> Option<S> {
    let mut warned = false;
    loop {
        // Opened when the first Wi-Fi path is there (auto mode starts the task with none, task 0457).
        match open_when_wifi(ctx, &mut open) {
            Ok(src) => return src,
            Err(e) => {
                if !warned {
                    warn!("{} listener not open, retry every {} s: {e:#}", rule.task, limits::RETRY_OPEN.as_secs());
                    warned = true;
                }
                ctx.note_wifi_closed(rule.readers, &e);
            }
        }
        if sleep(limits::RETRY_OPEN) {
            return None;
        }
    }
}

impl<I: Fn(&str) -> IfaceIndex> Paths<I> {
    /// Reads the index of each Wi-Fi path. A rename keeps the index: it then belongs to the new name.
    pub(super) fn learn(&mut self, ctx: &Ctx) -> Vec<(String, IfaceIndex)> {
        let read: Vec<_> = wifi_paths(ctx).into_iter().map(|w| (w.clone(), (self.index)(&w))).collect();
        for (w, idx) in read.iter().filter_map(|(w, i)| Some((w, i.known()?))) {
            self.known.retain(|name, k| {
                if name != w {
                    k.before = k.before.filter(|b| *b != idx);
                }
                name == w || k.now != idx
            });
            let k = self.known.entry(w.clone()).or_insert(Known { now: idx, before: None, at_open: None, there: true });
            if k.now != idx {
                (k.before, k.now) = (Some(k.now), idx);
            }
            k.there = true;
        }
        for (w, _) in read.iter().filter(|(_, i)| *i == IfaceIndex::Gone) {
            if let Some(k) = self.known.get_mut(w) {
                k.there = false;
            }
        }
        read
    }

    /// The paths whose adapter was there at the last [`Self::learn`], by index.
    pub(super) fn present(&self) -> HashMap<u32, String> {
        self.known.iter().filter(|(_, k)| k.there).map(|(w, k)| (k.now, w.clone())).collect()
    }

    /// The group was opened after the last [`Self::learn`]. The next look is due at once: a reload during the open
    /// shows there.
    fn opened(&mut self) {
        self.known.values_mut().for_each(|k| k.at_open = Some(k.now));
        (self.looked, self.waits) = (None, None);
    }

    /// Opens the group again. After an error the listener ends, and its supervisor starts it again.
    pub(super) fn reopen(&mut self, src: &mut impl GroupSource) -> anyhow::Result<()> {
        src.reopen()?;
        info!("{}: a Wi-Fi interface is new, the group is open again", self.rule.task);
        self.opened();
        Ok(())
    }

    /// Looks at the paths after a receive that worked: an open socket alone proves nothing. `idle`: that receive
    /// gave nothing. The index is read at most one time in each period of the rule, and one time after each open.
    pub(super) fn look(&mut self, ctx: &Ctx, idle: bool, now: u64) -> Look {
        let every = u64::try_from(self.rule.look.as_nanos()).unwrap_or(u64::MAX);
        if let Some(since) = self.waits {
            return if idle || now.saturating_sub(since) >= every { Look::Reopen } else { Look::Wait };
        }
        let count = wifi_paths(ctx).len();
        if self.looked.is_some_and(|(at, before)| before == count && now.saturating_sub(at) < every) {
            return Look::NotDue;
        }
        let read = self.learn(ctx);
        self.looked = Some((now, count));
        if self.known.values().all(|k| k.at_open == Some(k.now)) {
            return Look::Seen(read);
        }
        if idle {
            return Look::Reopen;
        }
        self.waits = Some(now);
        Look::Wait
    }

    /// The Wi-Fi path of a kernel index. None: an interface that is not measured. It reads the names of now: a
    /// rename since the last look must not give the message to another adapter.
    pub(super) fn path(&mut self, ctx: &Ctx, ifindex: u32) -> Option<String> {
        self.learn(ctx);
        let mut paths = self.known.iter();
        paths.find(|(_, k)| k.now == ifindex || k.before == Some(ifindex)).map(|(name, _)| name.clone())
    }
}
