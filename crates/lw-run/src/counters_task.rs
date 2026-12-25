//! The link and host counters of the run (task 0422): read on an own thread, stored on the `host`
//! stream. The tick does not wait for them.

use super::*;
use crate::hot_add::IfaceList;
use crate::model::{ReaderName, ReaderWhy};
use crate::reader_state::{COUNTER_READERS, Read, source_read};
use lw_sense::run_counters::{Collector, HostLevels, SourceRead};
use lw_sense::sentinels::Sentinels;
use lw_sense::tx_watchdog::{PathRead, TxWatchdogs};
use std::path::PathBuf;

mod echo;

mod limits {
    use std::time::Duration;

    /// The pause between two reads: the changes of 10 s are short enough to put beside an outage.
    pub(super) const EVERY: Duration = Duration::from_secs(10);
    /// A read of `/proc` and `/sys` takes milliseconds. A later one hangs, for example on a driver
    /// that holds a kernel lock.
    pub(super) const READ_LIMIT: Duration = Duration::from_secs(5);
    /// The `not_seen` entry for a read that did not come in time.
    pub(super) const TIMED_OUT: &str = "read_timeout";
}

pub(super) async fn counters_loop(ctx: Ctx) -> anyhow::Result<()> {
    counters_loop_in("/".into(), ctx).await
}

/// [`counters_loop`] with the files below `root`.
async fn counters_loop_in(root: PathBuf, ctx: Ctx) -> anyhow::Result<()> {
    let at = root.clone();
    let mut read = with_watchdogs(root, following(ctx.ifaces.clone(), move |names| host_read(at.clone(), names)));
    let with_echoes = move || {
        let mut now = read();
        echo::add(&mut now.0);
        now
    };
    let reads = reader(with_echoes, limits::EVERY)?;
    let limit = limits::EVERY + limits::READ_LIMIT;
    let note = |results| note_results(&ctx, cfg!(target_os = "linux"), results);
    record(reads, limit, &ctx.store, ctx.shutdown.clone(), &crate::trace_task::TRACE_DROPPED, note).await
}

/// What the readers of one round say, for `reader_state`.
#[derive(Default)]
struct Results {
    /// The watchdog read of each path (task 0650).
    watchdogs: Vec<PathRead>,
    /// The sources that were due in this round (task 0683).
    sources: Vec<SourceRead>,
}

/// The counters of one read, and what each reader says.
type HostReads = (RunCounters, Results);

/// Adds the transmit watchdog and the levels of 60 s to each read. They are outside of [`following`]: a path that joins
/// does not end the comparison of the others, and does not bring the settings a second time.
fn with_watchdogs(
    root: impl Into<PathBuf>,
    mut read: impl FnMut() -> (RunCounters, Vec<SourceRead>) + Send + 'static,
) -> impl FnMut() -> HostReads + Send + 'static {
    let root = root.into();
    let (mut levels, mut watchdogs) = (HostLevels::new(&root), TxWatchdogs::new(root));
    move || {
        let (mut counters, mut sources) = read();
        let watchdogs = watchdogs.add(&mut counters);
        sources.extend(levels.add(clock::mono_ns(), &mut counters));
        (counters, Results { watchdogs, sources })
    }
}

/// Says what each reader of a round does. None: the read did not come in time.
fn note_results(ctx: &Ctx, linux: bool, results: Option<Results>) {
    let (watchdogs, sources) = results.map(|r| (r.watchdogs, r.sources)).unzip();
    note_watchdogs(ctx, linux, watchdogs);
    if !linux {
        // The lines of this system leave the names out, so each round says it: the tracker writes it one time.
        return COUNTER_READERS.into_iter().for_each(|r| ctx.note_read(r, None, Read::NotHere(ReaderWhy::NotBuilt)));
    }
    let Some(sources) = sources else {
        // The settings are read one time: a later read that hangs says nothing about them.
        let periodic = COUNTER_READERS.into_iter().filter(|r| *r != ReaderName::TcpSettings);
        return periodic.for_each(|r| ctx.note_read(r, None, Read::Bad(ReaderWhy::NoAnswer)));
    };
    for (reader, result) in sources {
        ctx.note_read(reader, None, source_read(true, result.map_err(Into::into)));
    }
}

/// Says what the watchdog reader does on each path. None: the read did not come in time, so no path was read.
fn note_watchdogs(ctx: &Ctx, linux: bool, results: Option<Vec<PathRead>>) {
    let note = |iface: &str, read| ctx.note_read(ReaderName::TxWatchdog, Some(iface), read);
    match results {
        Some(results) => results.into_iter().for_each(|(iface, r)| note(&iface, source_read(linux, r))),
        None => ctx.ifaces.get().iter().for_each(|(iface, _)| note(iface, Read::Bad(ReaderWhy::NoAnswer))),
    }
}

/// The read `R` of the paths of now. A path added during the run (task 0457) makes a new read with the
/// full list: its first read has no changes, as the first read of a session. The list only grows.
fn following<T, R: FnMut() -> T + Send + 'static>(
    list: IfaceList,
    make: impl Fn(Vec<String>) -> R + Send + 'static,
) -> impl FnMut() -> T + Send + 'static {
    let names = |l: &IfaceList| l.get().iter().map(|(name, _)| name.clone()).collect::<Vec<String>>();
    let mut known = names(&list);
    let mut read = make(known.clone());
    move || {
        let now = names(&list);
        if now.len() != known.len() {
            read = make(now.clone());
            known = now;
        }
        read()
    }
}

/// One read of the counters and of the sentinels (task 0424) below `root`.
fn host_read(root: impl Into<PathBuf>, ifaces: Vec<String>) -> impl FnMut() -> (RunCounters, Vec<SourceRead>) + Send + 'static {
    let root = root.into();
    let (mut collector, mut sentinels) = (Collector::new(&root, ifaces.clone()), Sentinels::new(root, ifaces));
    move || {
        // The counters of this host stand still while it sleeps, so their time (`secs`) has no sleep in it.
        let now = clock::mono_ns();
        let mut counters = collector.read(now);
        sentinels.add(now, &mut counters);
        (counters, collector.sources().to_vec())
    }
}

/// Runs `read` on its own thread, `every` after the last one. A read that hangs holds this thread
/// only: not the tick, not a worker of the runtime and not the end of the process. The queue holds
/// one read. The thread ends when the receiver is gone.
fn reader(mut read: impl FnMut() -> HostReads + Send + 'static, every: Duration) -> std::io::Result<mpsc::Receiver<HostReads>> {
    let (tx, rx) = mpsc::channel(1);
    std::thread::Builder::new().name("lw-counters".into()).spawn(move || {
        while tx.blocking_send(read()).is_ok() {
            std::thread::sleep(every);
        }
    })?;
    Ok(rx)
}

/// Stores each read until the session stops. After `limit` without a read, it stores that nothing
/// was seen. Each line takes the trace requests dropped since the line before from `trace_dropped`. `note`
/// gets the results of each read, and None for a read that did not come.
async fn record(
    mut reads: mpsc::Receiver<HostReads>,
    limit: Duration,
    store: &store::StoreHandle,
    mut stop: watch::Receiver<bool>,
    trace_dropped: &AtomicU64,
    note: impl Fn(Option<Results>),
) -> anyhow::Result<()> {
    loop {
        let next = tokio::select! {
            r = tokio::time::timeout(limit, reads.recv()) => r,
            _ = stop.wait_for(|v| *v) => return Ok(()),
        };
        let mut counters = match next {
            Ok(Some((c, results))) => {
                note(Some(results));
                c
            }
            Ok(None) => anyhow::bail!("the counter thread ended"),
            Err(_) => {
                note(None);
                RunCounters { not_seen: vec![limits::TIMED_OUT.into()], ..Default::default() }
            }
        };
        counters.host.trace_dropped = Some(trace_dropped.swap(0, Ordering::Relaxed)).filter(|n| *n > 0);
        store.send(Record::Counters(counters));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Passes on the counters that the writer wrote.
    struct Written(mpsc::UnboundedSender<RunCounters>);

    impl store::Sink for Written {
        fn written(&self, env: Arc<Envelope>) {
            if let Record::Counters(c) = &env.rec {
                let _ = self.0.send(c.clone());
            }
        }
    }

    async fn open(data: &Path) -> (store::StoreHandle, mpsc::UnboundedReceiver<RunCounters>) {
        let meta =
            serde_json::json!({"v": 1, "session": "s", "started": "2026-01-01T00:00:00Z", "host": "h", "version": "0", "config": {}});
        let (tx, rx) = mpsc::unbounded_channel();
        let (handle, _) =
            store::open(data, serde_json::from_value(meta).unwrap(), &Config::default().storage, Written(tx), Arc::new(|| false))
                .await
                .unwrap();
        (handle, rx)
    }

    /// Replaces the file in one step, so that a read never sees half of it.
    fn put(root: &Path, file: &str, text: &str) {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(root.join("next"), text).unwrap();
        std::fs::rename(root.join("next"), path).unwrap();
    }

    #[tokio::test]
    async fn carrier_changes_5_to_7_is_stored_as_2_and_a_missing_file_as_unknown() {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        put(root.path(), "sys/class/net/eth0/carrier_changes", "5\n");
        let (handle, mut written) = open(data.path()).await;
        let (stop_tx, stop) = watch::channel(false);
        let mut collector = Collector::new(root.path(), vec!["eth0".into()]);
        let reads = reader(move || (collector.read(clock::mono_ns()), Results::default()), Duration::from_millis(20)).unwrap();
        let observe = async {
            assert_eq!(written.recv().await.unwrap().links[0].carrier_changes, None, "the first read");
            put(root.path(), "sys/class/net/eth0/carrier_changes", "7\n");
            let mut changed = None;
            for _ in 0..500 {
                changed = written.recv().await.filter(|c| c.links[0].carrier_changes != Some(0));
                if changed.is_some() {
                    break;
                }
            }
            stop_tx.send(true).unwrap();
            changed.expect("a change of the carrier counter")
        };
        let none_dropped = AtomicU64::new(0);
        let (done, changed) = tokio::join!(record(reads, Duration::from_secs(60), &handle, stop, &none_dropped, |_| {}), observe);
        done.unwrap();
        assert_eq!(changed.links[0].carrier_changes, Some(2));
        handle.close(serde_json::Value::Null).await.unwrap();
        let stored: Vec<RunCounters> = store::read::iter(&data.path().join("s"), Stream::Host)
            .filter_map(|e| match e.rec {
                Record::Counters(c) => Some(c),
                _ => None,
            })
            .collect();
        let two = stored.iter().find(|c| c.links[0].carrier_changes == Some(2)).expect("on the host stream");
        assert_eq!(two.links[0].rx_crc_errors, None, "unknown, not 0");
        assert!(two.not_seen.iter().any(|n| n == "eth0:rx_crc_errors"), "{:?}", two.not_seen);
    }

    /// Task 0457: a path added during the run is in the next read, and the paths before keep their
    /// place in the list.
    #[test]
    fn a_path_added_during_the_run_is_in_the_next_read() {
        let root = tempfile::tempdir().unwrap();
        put(root.path(), "sys/class/net/eth0/carrier_changes", "5\n");
        put(root.path(), "sys/class/net/eth1/carrier_changes", "3\n");
        let list = IfaceList::new(vec![("eth0".into(), IfaceRole::Ethernet)]);
        let at = root.path().to_path_buf();
        let mut read = following(list.clone(), move |names| {
            let mut c = Collector::new(&at, names);
            move || c.read(clock::mono_ns())
        });
        let ifaces = |c: RunCounters| c.links.into_iter().map(|l| l.iface).collect::<Vec<_>>();
        assert_eq!(ifaces(read()), ["eth0"]);
        list.add_new(vec![("eth1".into(), IfaceRole::Wifi)]);
        assert_eq!(ifaces(read()), ["eth0", "eth1"]);
        put(root.path(), "sys/class/net/eth1/carrier_changes", "4\n");
        let next = read();
        assert_eq!(next.links[1].carrier_changes, Some(1), "the added path has changes from its second read on");
    }

    /// Task 0650: a path that joins gives the other counters a new first read. The watchdog of the paths before goes on.
    /// Task 0683: and it brings no second settings and no levels before their 60 s.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_path_that_joins_does_not_end_the_watchdog_comparison() {
        use crate::model::WatchdogWhy;
        let root = tempfile::tempdir().unwrap();
        let watchdog = |iface: &str, n: &str| put(root.path(), &format!("sys/class/net/{iface}/queues/tx-0/tx_timeout"), n);
        for (iface, index, n) in [("eth0", "2\n", "5\n"), ("eth1", "3\n", "40\n")] {
            put(root.path(), &format!("sys/class/net/{iface}/ifindex"), index);
            watchdog(iface, n);
        }
        put(root.path(), "proc/sys/net/ipv4/tcp_ecn", "2\n");
        let list = IfaceList::new(vec![("eth0".into(), IfaceRole::Ethernet)]);
        let at = root.path().to_path_buf();
        let mut read = with_watchdogs(root.path(), following(list.clone(), move |names| host_read(at.clone(), names)));
        let mut line = || {
            let c = read().0;
            let watchdogs = c.links.into_iter().map(|l| l.tx_watchdog.map(|w| (w.total, w.grew, w.why))).collect::<Vec<_>>();
            (watchdogs, c.sockets.is_some(), c.tcp_settings.is_some())
        };
        assert_eq!(line(), (vec![Some((Some(5), None, Some(WatchdogWhy::FirstRead)))], true, true));
        list.add_new(vec![("eth1".into(), IfaceRole::Wifi)]);
        watchdog("eth0", "7\n");
        let watchdogs = vec![Some((Some(7), Some(2), None)), Some((Some(40), None, Some(WatchdogWhy::FirstRead)))];
        assert_eq!(line(), (watchdogs, false, false));
    }

    /// Task 0650: the results of the thread reach the session as `reader_state`, one state for each path; a read
    /// that does not come is a failed read of each path.
    #[tokio::test]
    async fn the_session_says_for_each_path_if_the_watchdog_was_read() {
        use crate::fs_network_facts::{ctx_on, events_so_far};
        use crate::model::ReaderState;
        let states = |events: Vec<EventKind>| -> Vec<_> {
            let state = |e| if let EventKind::ReaderState(e) = e { Some((e.reader, e.iface.unwrap(), e.state, e.why)) } else { None };
            events.into_iter().filter_map(state).collect()
        };
        let watchdog = |iface: &str, state, why| (ReaderName::TxWatchdog, iface.to_string(), state, why);
        let dir = tempfile::tempdir().unwrap();
        let (ctx, _stop) = ctx_on(dir.path(), &["eth0", "eth1"], Config::default()).await;
        let mut feed = ctx.live.feed.subscribe();
        let (stop_tx, stop) = watch::channel(false);
        let watchdogs = || vec![("eth0".to_string(), Ok(())), ("eth1".to_string(), Err(std::io::ErrorKind::PermissionDenied.into()))];
        let (tx, rx) = mpsc::channel(3);
        for _ in 0..3 {
            tx.send((RunCounters::default(), Results { watchdogs: watchdogs(), sources: Vec::new() })).await.unwrap();
        }
        let dropped = AtomicU64::new(0);
        let noted = AtomicU64::new(0);
        let note = |r: Option<Results>| {
            assert_eq!(r.is_none(), noted.fetch_add(1, Ordering::Relaxed) >= 3, "None only for a read that did not come");
            note_watchdogs(&ctx, true, r.map(|r| r.watchdogs));
            if noted.load(Ordering::Relaxed) == 6 {
                stop_tx.send(true).unwrap();
            }
        };
        record(rx, Duration::from_millis(20), &ctx.store, stop, &dropped, note).await.unwrap();
        let want = [watchdog("eth0", ReaderState::On, None), watchdog("eth1", ReaderState::Failed, Some(ReaderWhy::Permission))];
        assert_eq!(states(events_so_far(&ctx, &mut feed).await), want, "three reads that hang come after the bound of 10 minutes");
        drop(tx);

        let dir = tempfile::tempdir().unwrap();
        let (ctx, _stop) = ctx_on(dir.path(), &["eth0", "eth1"], Config::default()).await;
        let mut feed = ctx.live.feed.subscribe();
        (0..3).for_each(|_| note_watchdogs(&ctx, true, None));
        let want = ["eth0", "eth1"].map(|i| watchdog(i, ReaderState::Failed, Some(ReaderWhy::NoAnswer)));
        assert_eq!(states(events_so_far(&ctx, &mut feed).await), want);
    }

    /// Task 0683, I1: a source that is missing is `not_here`; after reads that hang, each periodic source is `failed`.
    /// Task 0848: each session on a system without the files says `not_built` one time, also when no read came.
    #[tokio::test]
    async fn the_session_says_for_each_source_of_the_packet_counters_if_it_was_read() {
        use crate::fs_network_facts::{ctx_on, events_so_far};
        use crate::model::ReaderState::{Failed, NotHere, On};
        let sources = || vec![(ReaderName::ProcSnmp, Ok(())), (ReaderName::Conntrack, Err(std::io::ErrorKind::NotFound))];
        let good = [(ReaderName::ProcSnmp, On, None), (ReaderName::Conntrack, NotHere, Some(ReaderWhy::NoSource))];
        let hang = COUNTER_READERS[..5].iter().map(|r| (*r, Failed, Some(ReaderWhy::NoAnswer)));
        let not_built = || COUNTER_READERS.map(|r| (r, NotHere, Some(ReaderWhy::NotBuilt))).to_vec();
        let rows = [(true, true, good.to_vec()), (true, false, hang.collect()), (false, true, not_built()), (false, false, not_built())];
        for (linux, reads, want) in rows {
            let dir = tempfile::tempdir().unwrap();
            let (ctx, _stop) = ctx_on(dir.path(), &[], Config::default()).await;
            let mut feed = ctx.live.feed.subscribe();
            (0..3).for_each(|_| note_results(&ctx, linux, reads.then(|| Results { sources: sources(), ..Default::default() })));
            let state = |e| if let EventKind::ReaderState(e) = e { Some((e.reader, e.state, e.why)) } else { None };
            assert_eq!(events_so_far(&ctx, &mut feed).await.into_iter().filter_map(state).collect::<Vec<_>>(), want);
        }
    }

    /// Task 0650: the loop of the session joins the parts: its first line has the watchdog, and the state comes with it.
    /// Task 0848: so does the state of each reader of the packet counters.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn the_loop_stores_the_watchdog_and_says_that_each_source_was_read() {
        use crate::fs_network_facts::{ctx_on, next};
        use crate::model::{ReaderState, WatchdogWhy};
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        // Names that no real host has. `fake1` has no files: one read like this is no state yet.
        let files = [
            ("sys/class/net/fake0/ifindex", "2\n"),
            ("sys/class/net/fake0/queues/tx-0/tx_timeout", "5\n"),
            ("proc/net/snmp", "Tcp: OutSegs\nTcp: 5\n"),
            ("proc/net/netstat", "TcpExt: TCPTimeouts\nTcpExt: 5\n"),
            ("proc/net/sockstat", "sockets: used 5\n"),
            ("proc/sys/net/netfilter/nf_conntrack_count", "5\n"),
            ("proc/net/igmp", "Idx\n"),
            ("proc/sys/net/ipv4/tcp_ecn", "2\n"),
        ];
        files.iter().for_each(|(file, text)| put(root.path(), file, text));
        let (ctx, stop) = ctx_on(data.path(), &["fake0", "fake1"], Config::default()).await;
        let mut feed = ctx.live.feed.subscribe();
        let mut states = Vec::new();
        let first_line = async {
            let line = next(&mut feed, |rec| match rec {
                Record::Counters(c) => Some(c.clone()),
                Record::Event(EventKind::ReaderState(e)) => {
                    states.push((e.reader, e.iface.clone(), e.state));
                    None
                }
                _ => None,
            })
            .await;
            stop.send(true).unwrap();
            line
        };
        let (done, line) = tokio::join!(counters_loop_in(root.path().into(), ctx.clone()), first_line);
        done.unwrap();
        let watchdog = line.links[0].tx_watchdog.as_ref().map(|w| (w.total, w.why));
        assert_eq!(watchdog, Some((Some(5), Some(WatchdogWhy::FirstRead))));
        let host = COUNTER_READERS.map(|r| (r, None, ReaderState::On));
        assert_eq!(states, [&[(ReaderName::TxWatchdog, Some("fake0".to_string()), ReaderState::On)][..], &host].concat());
    }

    #[tokio::test]
    async fn a_read_that_hangs_is_stored_as_not_seen_and_the_stop_does_not_wait_for_it() {
        let data = tempfile::tempdir().unwrap();
        let (handle, mut written) = open(data.path()).await;
        let (stop_tx, stop) = watch::channel(false);
        let (release, held) = std::sync::mpsc::channel::<()>();
        let hang = move || {
            let _ = held.recv();
            HostReads::default()
        };
        let reads = reader(hang, Duration::from_millis(20)).unwrap();
        let observe = async {
            let first = written.recv().await.unwrap();
            stop_tx.send(true).unwrap();
            first
        };
        let none_dropped = AtomicU64::new(0);
        let (done, first) = tokio::join!(record(reads, Duration::from_millis(20), &handle, stop, &none_dropped, |_| {}), observe);
        done.unwrap();
        assert_eq!(first, RunCounters { not_seen: vec!["read_timeout".into()], ..Default::default() });
        drop(release);
        handle.close(serde_json::Value::Null).await.unwrap();
    }

    /// Review 0226 f4 (spec §2.5): the trace requests that the full queue dropped are in the next
    /// stored counters line, read back from the session; the line after it has none.
    #[tokio::test]
    async fn a_dropped_trace_request_is_in_the_session() {
        static NOT_STORED: AtomicU64 = AtomicU64::new(0);
        let data = tempfile::tempdir().unwrap();
        let (handle, mut written) = open(data.path()).await;
        let (stop_tx, stop) = watch::channel(false);
        NOT_STORED.store(2, Ordering::Relaxed);
        let reads = reader(HostReads::default, Duration::from_millis(20)).unwrap();
        let observe = async {
            let first = written.recv().await.unwrap();
            let second = written.recv().await.unwrap();
            stop_tx.send(true).unwrap();
            (first.host.trace_dropped, second.host.trace_dropped)
        };
        let (done, seen) = tokio::join!(record(reads, Duration::from_secs(60), &handle, stop, &NOT_STORED, |_| {}), observe);
        done.unwrap();
        assert_eq!(seen, (Some(2), None));
        handle.close(serde_json::Value::Null).await.unwrap();
        let stored: Vec<Option<u64>> = store::read::iter(&data.path().join("s"), Stream::Host)
            .filter_map(|e| match e.rec {
                Record::Counters(c) => Some(c.host.trace_dropped),
                _ => None,
            })
            .collect();
        assert_eq!(stored.first(), Some(&Some(2)), "read back from the session: {stored:?}");
        assert!(stored.iter().skip(1).all(Option::is_none), "{stored:?}");
    }

    /// The cost of one hour of reads on this host with two paths, as stored lines.
    /// `cargo test -p lw-run counters_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement on a Linux host, not a check"]
    fn counters_cost() {
        // The CPU time of this thread in ns: the first field of its schedstat.
        let cpu_ns = || -> u64 {
            let text = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
            text.split_whitespace().next().unwrap().parse().unwrap()
        };
        let mut names: Vec<String> =
            std::fs::read_dir("/sys/class/net").unwrap().filter_map(|e| e.ok()?.file_name().into_string().ok()).collect();
        names.sort();
        names.truncate(2);
        let mut read = with_watchdogs("/", host_read("/", names.clone()));
        let (mut last, _) = read();
        let per_hour = 3600 / limits::EVERY.as_secs();
        let (before, mut bytes) = (cpu_ns(), 0);
        for seq in 0..per_hour {
            (last, _) = read();
            let line = Envelope {
                v: SCHEMA_VERSION,
                run: "0123456789abcdef0123456789abcdef".into(),
                seq: 100_000 + seq,
                ts: chrono::Utc::now(),
                mono_ns: clock::mono_ns(),
                rec: Record::Counters(last.clone()),
            };
            bytes += serde_json::to_vec(&line).unwrap().len() + 1;
        }
        let cpu_ms = (cpu_ns() - before) as f64 / 1e6;
        println!("interfaces {names:?}; not seen {:?}", last.not_seen);
        println!("cost: {cpu_ms:.1} ms CPU per hour; {} bytes per day ({} bytes per line)", bytes * 24, bytes / per_hour as usize);
    }
}
