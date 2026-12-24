//! The link and host counters of the run (task 0422): read on an own thread, stored on the `host`
//! stream. The tick does not wait for them.

use super::*;
use crate::hot_add::IfaceList;
use lw_sense::run_counters::Collector;
use lw_sense::sentinels::Sentinels;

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
    let reads = reader(following(ctx.ifaces.clone(), |names| host_read("/", names)), limits::EVERY)?;
    record(reads, limits::EVERY + limits::READ_LIMIT, &ctx.store, ctx.shutdown.clone(), &crate::trace_task::TRACE_DROPPED).await
}

/// The read of the paths of now. A path added during the run (task 0457) makes a new read with the
/// full list: its first read has no changes, as the first read of a session. The list only grows.
fn following<R: FnMut() -> RunCounters + Send + 'static>(
    list: IfaceList,
    make: impl Fn(Vec<String>) -> R + Send + 'static,
) -> impl FnMut() -> RunCounters + Send + 'static {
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
fn host_read(root: &str, ifaces: Vec<String>) -> impl FnMut() -> RunCounters + Send + 'static {
    let (mut collector, mut sentinels) = (Collector::new(root, ifaces.clone()), Sentinels::new(root, ifaces));
    move || {
        // The counters of this host stand still while it sleeps, so their time (`secs`) has no sleep in it.
        let now = clock::mono_ns();
        let mut counters = collector.read(now);
        sentinels.add(now, &mut counters);
        counters
    }
}

/// Runs `read` on its own thread, `every` after the last one. A read that hangs holds this thread
/// only: not the tick, not a worker of the runtime and not the end of the process. The queue holds
/// one read. The thread ends when the receiver is gone.
fn reader(mut read: impl FnMut() -> RunCounters + Send + 'static, every: Duration) -> std::io::Result<mpsc::Receiver<RunCounters>> {
    let (tx, rx) = mpsc::channel(1);
    std::thread::Builder::new().name("lw-counters".into()).spawn(move || {
        while tx.blocking_send(read()).is_ok() {
            std::thread::sleep(every);
        }
    })?;
    Ok(rx)
}

/// Stores each read until the session stops. After `limit` without a read, it stores that nothing
/// was seen. Each line takes the trace requests dropped since the line before from `trace_dropped`.
async fn record(
    mut reads: mpsc::Receiver<RunCounters>,
    limit: Duration,
    store: &store::StoreHandle,
    mut stop: watch::Receiver<bool>,
    trace_dropped: &AtomicU64,
) -> anyhow::Result<()> {
    loop {
        let next = tokio::select! {
            r = tokio::time::timeout(limit, reads.recv()) => r,
            _ = stop.wait_for(|v| *v) => return Ok(()),
        };
        let mut counters = match next {
            Ok(Some(c)) => c,
            Ok(None) => anyhow::bail!("the counter thread ended"),
            Err(_) => RunCounters { not_seen: vec![limits::TIMED_OUT.into()], ..Default::default() },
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
        let reads = reader(move || collector.read(clock::mono_ns()), Duration::from_millis(20)).unwrap();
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
        let (done, changed) = tokio::join!(record(reads, Duration::from_secs(60), &handle, stop, &none_dropped), observe);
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

    #[tokio::test]
    async fn a_read_that_hangs_is_stored_as_not_seen_and_the_stop_does_not_wait_for_it() {
        let data = tempfile::tempdir().unwrap();
        let (handle, mut written) = open(data.path()).await;
        let (stop_tx, stop) = watch::channel(false);
        let (release, held) = std::sync::mpsc::channel::<()>();
        let hang = move || {
            let _ = held.recv();
            RunCounters::default()
        };
        let reads = reader(hang, Duration::from_millis(20)).unwrap();
        let observe = async {
            let first = written.recv().await.unwrap();
            stop_tx.send(true).unwrap();
            first
        };
        let none_dropped = AtomicU64::new(0);
        let (done, first) = tokio::join!(record(reads, Duration::from_millis(20), &handle, stop, &none_dropped), observe);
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
        let reads = reader(RunCounters::default, Duration::from_millis(20)).unwrap();
        let observe = async {
            let first = written.recv().await.unwrap();
            let second = written.recv().await.unwrap();
            stop_tx.send(true).unwrap();
            (first.host.trace_dropped, second.host.trace_dropped)
        };
        let (done, seen) = tokio::join!(record(reads, Duration::from_secs(60), &handle, stop, &NOT_STORED), observe);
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
        let mut read = host_read("/", names.clone());
        let mut last = read();
        let per_hour = 3600 / limits::EVERY.as_secs();
        let (before, mut bytes) = (cpu_ns(), 0);
        for seq in 0..per_hour {
            last = read();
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
