//! The link and host counters of the run (task 0422): read on an own thread, stored on the `host`
//! stream. The tick does not wait for them.

use super::*;
use crate::hot_add::IfaceList;
use crate::model::{ReaderName, ReaderWhy};
use crate::reader_state::{COUNTER_READERS, ONE_TIME_READERS, Read, source_read};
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
    let mut read = with_watchdogs(root, ctx.cfg.data_dir.clone(), following(ctx.ifaces.clone(), move |names| host_read(at.clone(), names)));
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
    /// The read of the interrupts of each path (task 0684).
    interrupts: Vec<PathRead>,
    /// The sources that were due in this round (task 0683).
    sources: Vec<SourceRead>,
}

/// The counters of one read, and what each reader says.
type HostReads = (RunCounters, Results);

/// Adds the transmit watchdog and the levels of 60 s to each read. `data` is the folder with the sessions. They are outside of [`following`]: a path that joins
/// does not end the comparison of the others, and does not bring the settings a second time.
fn with_watchdogs(
    root: impl Into<PathBuf>,
    data: impl Into<PathBuf>,
    mut read: impl FnMut() -> HostReads + Send + 'static,
) -> impl FnMut() -> HostReads + Send + 'static {
    let root = root.into();
    let (mut levels, mut watchdogs) = (HostLevels::new(&root, data), TxWatchdogs::new(root));
    move || {
        let (mut counters, mut results) = read();
        results.watchdogs = watchdogs.add(&mut counters);
        results.sources.extend(levels.add(clock::mono_ns(), &mut counters));
        (counters, results)
    }
}

/// Says what each reader of a round does. None: the read did not come in time.
fn note_results(ctx: &Ctx, linux: bool, results: Option<Results>) {
    let (paths, sources) = results.map(|r| ([r.watchdogs, r.interrupts], r.sources)).unzip();
    let [watchdogs, interrupts] = paths.map_or([None, None], |p| p.map(Some));
    note_paths(ctx, linux, ReaderName::TxWatchdog, watchdogs);
    note_paths(ctx, linux, ReaderName::Interrupts, interrupts);
    if !linux {
        // The lines of this system leave the names out, so each round says it: the tracker writes it one time.
        return COUNTER_READERS.into_iter().for_each(|r| ctx.note_read(r, None, Read::NotHere(ReaderWhy::NotBuilt)));
    }
    let Some(sources) = sources else {
        let periodic = COUNTER_READERS.into_iter().filter(|r| !ONE_TIME_READERS.contains(r));
        return periodic.for_each(|r| ctx.note_read(r, None, Read::Bad(ReaderWhy::NoAnswer)));
    };
    for (reader, result) in sources {
        ctx.note_read(reader, None, source_read(true, result.map_err(Into::into)));
    }
}

/// Says what `reader` does on each path. None: the read did not come in time, so no path was read.
fn note_paths(ctx: &Ctx, linux: bool, reader: ReaderName, results: Option<Vec<PathRead>>) {
    let note = |iface: &str, read| ctx.note_read(reader, Some(iface), read);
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
fn host_read(root: impl Into<PathBuf>, ifaces: Vec<String>) -> impl FnMut() -> HostReads + Send + 'static {
    let root = root.into();
    let (mut collector, mut sentinels) = (Collector::new(&root, ifaces.clone()), Sentinels::new(root, ifaces));
    move || {
        // The counters of this host stand still while it sleeps, so their time (`secs`) has no sleep in it.
        let now = clock::mono_ns();
        let mut counters = collector.read(now);
        sentinels.add(now, &mut counters);
        (counters, Results { interrupts: collector.interrupts(), sources: collector.sources().to_vec(), ..Default::default() })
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
mod tests;
