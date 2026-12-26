//! What each reader of the run says about itself (task 0667): the event `reader_state`.
//!
//! A reader gives each result to [`Ctx::note_read`]. The [`Tracker`] writes the first state that it knows
//! and then each change, with a bound. Without a result there is no event: the session then says "not read",
//! never "on". The tracker lives in the `Ctx`, so a restarted task repeats nothing, and a new session, which
//! has its own `Ctx`, says each state again.
//!
//! Nothing here waits: the lock is held for one map entry, and for a place in the queue of the store, which never
//! blocks. The tick gives one result, of its echo sockets (task 0668).

use super::*;
use crate::model::{ReaderName, ReaderState, ReaderStateEvent, ReaderWhy};
use chrono::{DateTime, Utc};
use lw_sense::resolvers::{self, LeftOut};
use std::io::ErrorKind;

mod limits {
    use std::time::Duration;

    /// Failed reads in sequence before `failed`: one or two lost answers are usual on a busy Wi-Fi.
    pub(super) const FAILS: u32 = 3;
    /// The least time between two events of one reader and path (spec 1.1), so a reader that changes at each
    /// read writes at most 144 events in a day.
    pub(super) const EVENT_EVERY: Duration = Duration::from_secs(600);
    /// How often the task looks at the config, the paths and the DNS files. A new DNS server shows in a
    /// minute; the read is a few small files.
    pub(super) const LOOK: Duration = Duration::from_secs(60);
}

/// linkwatch reads the Wi-Fi over nl80211, which only Linux has.
const WIFI_BUILT: bool = cfg!(target_os = "linux");

const WIFI_READERS: [ReaderName; 4] = [ReaderName::WifiStation, ReaderName::WifiSurvey, ReaderName::WifiScan, ReaderName::WifiNotices];

/// The readers of the packet counters, the levels and the settings of the host (task 0683), and of the host itself (task 0684), all in `counters_task`.
pub(crate) const COUNTER_READERS: [ReaderName; 18] = [
    ReaderName::ProcSnmp,
    ReaderName::ProcNetstat,
    ReaderName::ProcStat,
    ReaderName::Softirqs,
    ReaderName::IrqPressure,
    ReaderName::OwnCpu,
    ReaderName::OwnWait,
    ReaderName::OwnStatus,
    ReaderName::Sockets,
    ReaderName::Conntrack,
    ReaderName::IgmpGroups,
    ReaderName::CpuGovernor,
    ReaderName::CpuIdle,
    ReaderName::Swap,
    ReaderName::SessionDisk,
    ReaderName::FsErrors,
    ReaderName::TcpSettings,
    ReaderName::VirtualMachine,
];

/// Those of [`COUNTER_READERS`] that read one time for a run: a later read that hangs says nothing about them.
pub(crate) const ONE_TIME_READERS: [ReaderName; 2] = [ReaderName::TcpSettings, ReaderName::VirtualMachine];

/// The readers of `counters_task` with a state for each path.
pub(crate) const PATH_COUNTER_READERS: [ReaderName; 2] = [ReaderName::TxWatchdog, ReaderName::Interrupts];

/// The result of one read, or what is known without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Read {
    /// The read gave a value.
    Good,
    /// The DNS files were read; the counts belong to the state.
    Dns(LeftOut),
    /// The read failed. A cause that says "there is no such source" leads to `not_here`, every other one to
    /// `failed`.
    Bad(ReaderWhy),
    /// The config turns the reader off.
    Off,
    /// Known without a read: the source is not here.
    NotHere(ReaderWhy),
}

/// What an event says, without its time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Said {
    state: ReaderState,
    why: Option<ReaderWhy>,
    left_out: Option<LeftOut>,
}

impl Said {
    fn of(read: Read) -> Self {
        let (state, why, left_out) = match read {
            Read::Good => (ReaderState::On, None, None),
            Read::Dns(n) => (ReaderState::On, None, Some(n)),
            Read::Off => (ReaderState::Off, None, None),
            Read::NotHere(why) | Read::Bad(why @ (ReaderWhy::NoSource | ReaderWhy::NotBuilt)) => (ReaderState::NotHere, Some(why), None),
            Read::Bad(why) => (ReaderState::Failed, Some(why), None),
        };
        Self { state, why, left_out }
    }
}

/// The time of a read on both clocks. The bound uses the monotonic one, which no clock step moves.
#[derive(Debug, Clone, Copy)]
pub(crate) struct At {
    pub(crate) mono: Duration,
    pub(crate) wall: DateTime<Utc>,
}

impl At {
    fn now() -> Self {
        Self { mono: Duration::from_nanos(clock::mono_ns()), wall: Utc::now() }
    }
}

/// One reader on one path.
#[derive(Debug, Default)]
struct Entry {
    /// Failed reads in sequence.
    fails: u32,
    /// The state now, and the time of the read that gave it.
    now: Option<(Said, DateTime<Utc>)>,
    /// Changes since the last event, that to the state of now included.
    changes: u32,
    /// The time of the last event.
    event_at: Option<Duration>,
    /// The state of now had no place in the session at an earlier read.
    refused: bool,
}

/// Which reader states the session knows already.
#[derive(Debug, Default)]
pub(crate) struct Tracker(HashMap<(ReaderName, Option<String>), Entry>);

impl Tracker {
    /// Takes one result, and gives `tell` an event for the first state and for a change, but not sooner than
    /// [`limits::EVENT_EVERY`] after the last one of this reader and path: then a later read brings it. `tell`
    /// returns whether the event has a place in the session; without one a later read brings it too, and the
    /// second argument of `tell` is then true.
    pub(crate) fn note(
        &mut self,
        reader: ReaderName,
        iface: Option<&str>,
        read: Read,
        at: At,
        tell: impl FnOnce(ReaderStateEvent, bool) -> bool,
    ) {
        let e = self.0.entry((reader, iface.map(str::to_string))).or_default();
        e.fails = if matches!(read, Read::Bad(_)) { e.fails.saturating_add(1) } else { 0 };
        let known = e.fails == 0 || e.fails >= limits::FAILS;
        let said = Said::of(read);
        if !known {
            return; // one or two failed reads: neither a new state, nor a sign that the old one goes on
        }
        if e.now.is_none_or(|(before, _)| before != said) {
            (e.now, e.refused) = (Some((said, at.wall)), false);
            e.changes = e.changes.saturating_add(1);
        }
        let Some((said, since)) = e.now else { return };
        let too_soon = e.event_at.is_some_and(|t| at.mono.saturating_sub(t) < limits::EVENT_EVERY);
        if e.changes == 0 || too_soon {
            return;
        }
        // The change to the state of now is this event; the others stay a count.
        let hidden = e.changes - 1;
        let event = ReaderStateEvent {
            reader,
            iface: iface.map(str::to_string),
            state: said.state,
            why: said.why,
            changes: (hidden > 0).then_some(hidden),
            since: (since != at.wall).then_some(since),
            left_out_ipv6: said.left_out.map(|n| n.ipv6),
            left_out_port: said.left_out.map(|n| n.other_port),
        };
        if tell(event, e.refused) {
            (e.changes, e.event_at) = (0, Some(at.mono));
        } else {
            e.refused = true;
        }
    }
}

/// The tracker of one session, shared by its tasks.
pub(crate) type Readers = Arc<Mutex<Tracker>>;

impl Ctx {
    /// One result of `reader` on the path `iface` (None: a reader for the whole host).
    pub(crate) fn note_read(&self, reader: ReaderName, iface: Option<&str>, read: Read) {
        let tell = |event, again| {
            let ev = EventKind::ReaderState(event);
            let rec = Record::Event(ev.clone());
            let taken = if again { self.store.send_again(rec) } else { self.store.send(rec) };
            if taken {
                log::event_line(&ev);
            }
            taken
        };
        self.readers.lock().unwrap_or_else(|e| e.into_inner()).note(reader, iface, read, At::now(), tell);
    }

    /// As [`Ctx::note_read`], for a Wi-Fi read of the path `iface`.
    pub(crate) fn note_wifi<T>(&self, reader: ReaderName, iface: &str, read: &anyhow::Result<T>) {
        let read = match read {
            Ok(_) => Read::Good,
            Err(e) => Read::Bad(wifi_why(WIFI_BUILT, iface, e)),
        };
        self.note_read(reader, Some(iface), read);
    }

    /// nl80211 did not open: each of `readers` failed on each Wi-Fi path.
    pub(crate) fn note_wifi_closed(&self, readers: &[ReaderName], e: &anyhow::Error) {
        for w in &wifi_paths(self) {
            for reader in readers {
                self.note_read(*reader, Some(w), Read::Bad(wifi_why(WIFI_BUILT, w, e)));
            }
        }
    }
}

/// The cause of an I/O error in `e`. None: no I/O error is in it.
pub(crate) fn io_why(e: &anyhow::Error) -> Option<ReaderWhy> {
    let io = e.chain().find_map(|c| c.downcast_ref::<std::io::Error>())?;
    Some(match io.kind() {
        ErrorKind::PermissionDenied => ReaderWhy::Permission,
        // A driver without this read says "not supported".
        ErrorKind::NotFound | ErrorKind::Unsupported => ReaderWhy::NoSource,
        ErrorKind::TimedOut
        | ErrorKind::WouldBlock
        | ErrorKind::ConnectionRefused
        | ErrorKind::ConnectionReset
        | ErrorKind::ConnectionAborted
        | ErrorKind::BrokenPipe
        | ErrorKind::HostUnreachable
        | ErrorKind::NetworkUnreachable
        | ErrorKind::NetworkDown
        | ErrorKind::AddrNotAvailable => ReaderWhy::NoAnswer,
        ErrorKind::InvalidData | ErrorKind::UnexpectedEof => ReaderWhy::Unreadable,
        _ => ReaderWhy::Other,
    })
}

/// `linux`: this system has the counter. An interface that is not there now can come back, so a missing source
/// is `not_here` only after the usual count of reads.
pub(crate) fn source_read(linux: bool, result: std::io::Result<()>) -> Read {
    match result {
        Ok(()) => Read::Good,
        Err(_) if !linux => Read::NotHere(ReaderWhy::NotBuilt),
        Err(e) => Read::Bad(io_why(&e.into()).unwrap_or(ReaderWhy::Other)),
    }
}

fn wifi_why(wifi_built: bool, iface: &str, e: &anyhow::Error) -> ReaderWhy {
    /// `ENODEV` of Linux, for which `ErrorKind` has no stable name.
    const NO_DEVICE: i32 = 19;
    if !wifi_built {
        return ReaderWhy::NotBuilt;
    }
    if wifi::netlink::errno(e) == Some(NO_DEVICE) {
        return ReaderWhy::NoSource;
    }
    if let Some(why) = io_why(e) {
        return why;
    }
    if wifi::reply_was_bad(e) {
        return ReaderWhy::Unreadable; // before the mark `NoAnswer`, which a cut reply has too
    }
    if wifi::scan_may_run(e) {
        return ReaderWhy::NoAnswer; // the mark `NoAnswer` of the netlink socket
    }
    // No error number: the interface is gone, or a message did not parse.
    if link::ifindex_sysfs(iface) == link::IfaceIndex::Gone { ReaderWhy::NoSource } else { ReaderWhy::Unreadable }
}

/// The cause of a failed UPnP poll. An answer has the mark `BadAnswer`. An error without it and without an I/O
/// error is a timeout: a gateway that is silent or has no UPnP looks the same on the network.
pub(crate) fn router_why(e: &anyhow::Error) -> ReaderWhy {
    if e.is::<router::BadAnswer>() {
        return ReaderWhy::Unreadable;
    }
    match io_why(e) {
        None | Some(ReaderWhy::NoAnswer) => ReaderWhy::NoAnswer,
        Some(ReaderWhy::Permission) => ReaderWhy::Permission,
        Some(_) => ReaderWhy::Other, // this host could not ask
    }
}

/// The cause behind a code of `lw_sense::probe::stun`. Data that does not parse is not in the list: the probe
/// waits on, and the code is then `timeout`.
pub(crate) fn stun_why(code: &str) -> ReaderWhy {
    match code {
        "timeout" | "unreachable" | "net_down" | "refused" | "no_addr" => ReaderWhy::NoAnswer,
        "permission" => ReaderWhy::Permission,
        "no_device" => ReaderWhy::NoSource,
        _ => ReaderWhy::Other,
    }
}

/// The states that need no read of a source: what the config turns off, and what this host does not have. The
/// tracker drops the repeats, so a path that joins during the run gets its states too.
fn note_fixed_states(ctx: &Ctx, wifi_built: bool) {
    let cfg = &ctx.cfg;
    if !(cfg.router.enabled && cfg.router.upnp) {
        ctx.note_read(ReaderName::RouterUpnp, None, Read::Off);
    }
    if !crate::public_addr_task::wanted(cfg) {
        for (name, _) in ctx.ifaces.get().iter() {
            ctx.note_read(ReaderName::Stun, Some(name), Read::Off);
        }
    }
    if cfg.intervals.host_s == 0 {
        // The counters task does not run (`session_run`).
        for (name, _) in ctx.ifaces.get().iter() {
            PATH_COUNTER_READERS.into_iter().for_each(|r| ctx.note_read(r, Some(name), Read::Off));
        }
        COUNTER_READERS.into_iter().for_each(|r| ctx.note_read(r, None, Read::Off));
    }
    let wifi = wifi_paths(ctx);
    if wifi.is_empty() {
        let why = if wifi_built { ReaderWhy::NoSource } else { ReaderWhy::NotBuilt };
        WIFI_READERS.into_iter().for_each(|r| ctx.note_read(r, None, Read::NotHere(why)));
    }
    for w in &wifi {
        if !wifi_built {
            WIFI_READERS.into_iter().for_each(|r| ctx.note_read(r, Some(w), Read::NotHere(ReaderWhy::NotBuilt)));
        } else if cfg.intervals.scan_s == 0 {
            ctx.note_read(ReaderName::WifiScan, Some(w), Read::Off);
        }
    }
}

/// The DNS servers that the probes leave out (A12): two counts. None: there is no file with servers.
fn dns_read(left_out: std::io::Result<Option<LeftOut>>) -> Read {
    match left_out {
        Err(e) => Read::Bad(io_why(&e.into()).unwrap_or(ReaderWhy::Other)),
        Ok(Some(n)) => Read::Dns(n),
        // The files of the resolver are read on Linux only (`resolvers/sys_other.rs`).
        Ok(None) if cfg!(target_os = "linux") => Read::Bad(ReaderWhy::NoSource),
        Ok(None) => Read::NotHere(ReaderWhy::NotBuilt),
    }
}

/// Says the states that no other task says, at the start and then each [`limits::LOOK`].
pub(crate) async fn readers_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    loop {
        note_fixed_states(&ctx, WIFI_BUILT);
        let c = ctx.clone();
        let left_out = tokio::task::spawn_blocking(move || {
            resolvers::left_out(c.ifaces.get().iter().map(|(n, _)| n.as_str()), &c.cfg.targets.public_dns())
        });
        ctx.note_read(ReaderName::DnsServers, None, dns_read(left_out.await.context("dns servers thread")?));
        if sleep_or_stop(&mut rx, limits::LOOK).await {
            return Ok(());
        }
    }
}

#[cfg(test)]
#[path = "reader_state_tests.rs"]
mod tests;

#[cfg(test)]
mod counter_tests {
    use super::*;
    use crate::fs_network_facts::{ctx_on, events_so_far};

    /// Task 0650, I3: the cause of a watchdog read that gave no value.
    #[test]
    fn a_missing_watchdog_and_one_that_is_not_read_have_two_causes() {
        use std::io::{Error, ErrorKind};
        let rows = [
            (true, Ok(()), Read::Good),
            (true, Err(ErrorKind::NotFound), Read::Bad(ReaderWhy::NoSource)),
            (true, Err(ErrorKind::PermissionDenied), Read::Bad(ReaderWhy::Permission)),
            (true, Err(ErrorKind::InvalidData), Read::Bad(ReaderWhy::Unreadable)),
            (true, Err(ErrorKind::OutOfMemory), Read::Bad(ReaderWhy::Other)),
            (false, Err(ErrorKind::Unsupported), Read::NotHere(ReaderWhy::NotBuilt)),
        ];
        for (linux, result, want) in rows {
            assert_eq!(source_read(linux, result.map_err(Error::from)), want, "{linux} {result:?}");
        }
    }

    /// Task 0848: with `host_s = 0` no counters task runs, on any system. The config is the cause: `off`, not `not_built`.
    #[tokio::test]
    async fn each_reader_of_the_packet_counters_is_off_without_the_host_period() {
        for wifi_built in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let mut cfg = Config::default();
            cfg.intervals.host_s = 0;
            let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], cfg).await;
            let mut feed = ctx.live.feed.subscribe();
            note_fixed_states(&ctx, wifi_built);
            let state = |e| if let EventKind::ReaderState(e) = e { Some((e.reader, e.iface, e.state, e.why)) } else { None };
            let mut said: Vec<_> = events_so_far(&ctx, &mut feed).await.into_iter().filter_map(state).collect();
            said.retain(|(reader, ..)| COUNTER_READERS.contains(reader) || PATH_COUNTER_READERS.contains(reader));
            let paths = PATH_COUNTER_READERS.map(|r| (r, Some("eth0".to_string()), ReaderState::Off, None));
            assert_eq!(said, [&paths[..], &COUNTER_READERS.map(|r| (r, None, ReaderState::Off, None))].concat());
        }
    }
}
