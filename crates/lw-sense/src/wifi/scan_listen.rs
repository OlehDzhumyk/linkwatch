//! The nl80211 `scan` multicast listener (task 0220, H6): every scan start and end on the host,
//! also a scan by NetworkManager or wpa_supplicant. A scan event does not name the process that
//! asked; the first start near the time of our own trigger is ours ([`limits::OWN_TRIGGER_WINDOW`]),
//! any other start is external. Firmware-offloaded background scans send no event: not seen.

use super::*;
use crate::rtnl_events::Received;
use std::collections::HashMap;

pub mod limits {
    use std::time::Duration;
    /// A start within this time of our own `TRIGGER_SCAN` is ours. Our trigger call and the
    /// kernel event are some milliseconds apart; a busy host can delay the listener by a tick.
    pub const OWN_TRIGGER_WINDOW: Duration = Duration::from_secs(2);
    /// A scan with no end event is closed after this time. A full active scan of 2.4 and 5 GHz
    /// takes 2 to 10 s; a lost `NEW_SCAN_RESULTS`/`SCAN_ABORTED` must not mark a scan forever.
    pub const EXTERNAL_SCAN_MAX_S: Duration = Duration::from_secs(15);
    /// Closed scans kept for the readers of a past time: the tick (1 s) and the survey reading of
    /// a busy channel (10 s by default). A longer survey period still sees the last closed scan,
    /// which is always kept: that is enough to know that a scan was there.
    pub const CLOSED_KEEP: Duration = Duration::from_secs(60);
}

/// A scan starts (`TRIGGER_SCAN`) or ends (`NEW_SCAN_RESULTS`, `SCAN_ABORTED`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanEdge {
    Start,
    End,
}

/// One scan event of the `scan` group, for one interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanEvent {
    pub ifindex: u32,
    pub edge: ScanEdge,
}

/// Parses one nl80211 message of the `scan` group. Other commands, other families and
/// messages without an interface index give `None`, never a panic.
pub(crate) fn parse_scan_msg(family: u16, msg: netlink::Msg<'_>) -> Option<ScanEvent> {
    if msg.ty != family {
        return None;
    }
    let edge = match *msg.payload.first()? {
        CMD_TRIGGER_SCAN => ScanEdge::Start,
        CMD_NEW_SCAN_RESULTS | CMD_SCAN_ABORTED => ScanEdge::End,
        _ => return None,
    };
    let attrs = parse_attrs(genl_payload(msg.payload)).ok()?;
    let ifindex = find(&attrs, ATTR_IFINDEX)?.u32()?;
    Some(ScanEvent { ifindex, edge })
}

/// The `scan` multicast socket (timeout-bounded, as [`super::Nl80211Events`]). Joining the group
/// needs no capability.
#[derive(Debug)]
pub struct ScanListener {
    sock: GenlSocket,
    family: u16,
}

impl ScanListener {
    pub fn open(timeout: Duration) -> Result<Self> {
        let mut ctrl = GenlSocket::open(NL_TIMEOUT)?;
        let (family, groups) = ctrl.family_info("nl80211").context("nl80211 is not available")?;
        let group_id =
            groups.into_iter().find(|(n, _)| n == "scan").map(|(_, id)| id).context("nl80211 multicast group 'scan' not found")?;
        let sock = GenlSocket::open_multicast(group_id, timeout)?;
        Ok(Self { sock, family })
    }

    /// Waits up to the socket timeout for one datagram and returns its scan events. None: nothing arrived.
    pub fn next_events(&mut self) -> Result<Option<Vec<ScanEvent>>> {
        events_of(self.family, self.sock.recv_datagram()?)
    }
}

/// The scan events of one receive. Messages that the kernel dropped are an arrival without an event: the group
/// is open, and a scan with a lost end closes after [`limits::EXTERNAL_SCAN_MAX_S`].
fn events_of(family: u16, got: Received) -> Result<Option<Vec<ScanEvent>>> {
    let buf = match got {
        Received::Datagram(buf) => buf,
        Received::Idle => return Ok(None),
        Received::Overrun => return Ok(Some(Vec::new())),
    };
    let msgs = netlink::parse_messages(&buf)?;
    Ok(Some(msgs.into_iter().filter_map(|m| parse_scan_msg(family, m)).collect()))
}

/// Times are monotonic (`clock::mono_ns` as a `Duration`), so a wall-clock step changes nothing.
/// A scan without an end event yet.
#[derive(Debug, Clone, Copy)]
struct OpenScan {
    /// The last start: the cap counts from it.
    since: Duration,
    /// A start in this scan was not ours.
    external: bool,
    /// The time of our trigger that made the last start ours.
    trigger: Option<Duration>,
}

/// A scan that ended: a tick that ran while it was open is marked, also after the end.
#[derive(Debug, Clone, Copy)]
struct ClosedScan {
    since: Duration,
    end: Duration,
    external: bool,
    trigger: Option<Duration>,
}

/// Open scans per interface index, the ended scans per index ([`limits::CLOSED_KEEP`]), and the
/// time of our own trigger per index that has no start event yet.
#[derive(Debug, Default)]
pub struct ScanTracker {
    own: HashMap<u32, Duration>,
    open: HashMap<u32, OpenScan>,
    closed: HashMap<u32, Vec<ClosedScan>>,
}

impl ScanTracker {
    /// Our scan thread triggers a scan on `ifindex` now (`at`), before the kernel event.
    pub fn own_trigger(&mut self, ifindex: u32, at: Duration) {
        self.own.insert(ifindex, at);
    }

    /// The kernel did not take our trigger of time `at`: no start is ours. A scan that already
    /// counted as ours for this trigger (a start between the note and the answer) is external.
    pub fn trigger_refused(&mut self, ifindex: u32, at: Duration) {
        if self.own.get(&ifindex) == Some(&at) {
            self.own.remove(&ifindex);
        }
        if let Some(o) = self.open.get_mut(&ifindex).filter(|o| o.trigger == Some(at)) {
            o.external = true;
        }
        for c in self.closed.get_mut(&ifindex).into_iter().flatten().filter(|c| c.trigger == Some(at)) {
            c.external = true;
        }
    }

    /// One event at `at`. A second start before the end keeps the scan open; it is external when
    /// any start in it was. An end without a start changes nothing.
    pub fn on_event(&mut self, ev: ScanEvent, at: Duration) {
        match ev.edge {
            ScanEdge::Start => {
                let trigger = self.take_own(ev.ifindex, at);
                let external = trigger.is_none() || self.open_at(ev.ifindex, at).is_some_and(|o| o.external);
                self.open.insert(ev.ifindex, OpenScan { since: at, external, trigger });
            }
            ScanEdge::End => {
                if let Some(o) = self.open.remove(&ev.ifindex).filter(|o| at.saturating_sub(o.since) <= limits::EXTERNAL_SCAN_MAX_S) {
                    let closed = self.closed.entry(ev.ifindex).or_default();
                    closed.retain(|c| at.saturating_sub(c.end) <= limits::CLOSED_KEEP);
                    closed.push(ClosedScan { since: o.since, end: at, external: o.external, trigger: o.trigger });
                }
            }
        }
    }

    /// The scan on `ifindex` at `now`: `None` when none is open, else `Some(external)`. A scan
    /// open longer than [`limits::EXTERNAL_SCAN_MAX_S`] is closed here.
    pub fn state(&mut self, ifindex: u32, now: Duration) -> Option<bool> {
        let open = self.open_at(ifindex, now);
        if open.is_none() {
            self.open.remove(&ifindex);
        }
        open.map(|o| o.external)
    }

    /// The scans on `ifindex` in the time `from..=to` (one tick): `None` when none was open in
    /// it, else `Some(external)`, true when any of them was external. A scan that ended in the
    /// tick counts; an open scan counts up to [`limits::EXTERNAL_SCAN_MAX_S`] after its start.
    pub fn during(&mut self, ifindex: u32, from: Duration, to: Duration) -> Option<bool> {
        let cap = limits::EXTERNAL_SCAN_MAX_S;
        let open = self.open.get(&ifindex).copied().filter(|o| o.since <= to && o.since + cap >= from);
        if self.open.get(&ifindex).is_some_and(|o| o.since + cap < from) {
            self.open.remove(&ifindex);
        }
        let closed = self.closed.get(&ifindex).into_iter().flatten().filter(|c| c.since <= to && c.end >= from);
        // `Some(true)` is greater than `Some(false)`: one external scan decides.
        open.map(|o| o.external).into_iter().chain(closed.map(|c| c.external)).max()
    }

    /// The listener opened its group: the end of each scan that is open now can be lost. Without this, a scan of ours
    /// that starts in such a scan would be external.
    pub fn forget_open(&mut self) {
        self.open.clear();
    }

    /// A scan of another program that started at `opened` or later was on `ifindex` in the time `from..=to`.
    pub fn external_since(&self, ifindex: u32, opened: Duration, from: Duration, to: Duration) -> bool {
        let heard = |external: bool, since: Duration, end: Duration| external && since >= opened && since <= to && end >= from;
        self.open.get(&ifindex).is_some_and(|o| heard(o.external, o.since, o.since + limits::EXTERNAL_SCAN_MAX_S))
            || self.closed.get(&ifindex).into_iter().flatten().any(|c| heard(c.external, c.since, c.end))
    }

    fn open_at(&self, ifindex: u32, now: Duration) -> Option<OpenScan> {
        self.open.get(&ifindex).copied().filter(|o| now.saturating_sub(o.since) <= limits::EXTERNAL_SCAN_MAX_S)
    }

    /// A start at `at` is ours when our trigger on the same index is within the window, before or
    /// after it (the two threads do not order their clocks). One trigger makes one start ours: the
    /// next start in the window is of another program. Returns the time of the trigger.
    fn take_own(&mut self, ifindex: u32, at: Duration) -> Option<Duration> {
        let trigger = self.own.get(&ifindex).copied().filter(|t| at.abs_diff(*t) <= limits::OWN_TRIGGER_WINDOW)?;
        self.own.remove(&ifindex);
        Some(trigger)
    }
}

#[cfg(test)]
#[path = "scan_listen_tests.rs"]
mod tests;
