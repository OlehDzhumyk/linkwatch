//! The load of linkwatch itself (task 0684).
//!
//! `/proc/self/stat` has the CPU time of the whole process, ended threads included. `/proc/self/schedstat` and the switch
//! counts of `/proc/self/status` are those of the main thread only (`proc_pid_schedstat` and
//! `task_context_switch_counts` of Linux 6.12; the test `the_kernel_gives_two_values_of_the_main_thread_only`), so these two
//! are read for each thread.
//!
//! The rows of the table in `transport.rs` apply. The change of a value of the threads is the sum over the threads that this
//! read and the read before both have: a new thread gives nothing in its first read, and one that ended gives nothing. The
//! table is at `threads_between`.

use super::change;
use super::sys;
use super::transport::{SourceRead, kept, outcome};
use crate::model::{OwnCounters, ReaderName};
use std::collections::HashMap;
use std::io;
use std::path::Path;

/// The unit of the times in `/proc/self/stat`: `USER_HZ` is 100 on each system that linkwatch is built for.
const TICK_MS: u64 = 10;
/// The places of `utime` and `stime` in `/proc/self/stat` after the name of the program, which can hold spaces.
const UTIME: usize = 11;
const STIME: usize = 12;

/// A total for each thread, by its number.
type Threads = HashMap<u32, u64>;

/// The raw values of one read. None: not there.
#[derive(Debug, Default)]
pub(super) struct OwnRead {
    cpu_ticks: Option<u64>,
    rss_kb: Option<u64>,
    wait_ns: Option<Threads>,
    forced: Option<Threads>,
}

impl OwnRead {
    pub(super) fn read(root: &Path) -> (Self, [SourceRead; 3]) {
        let own = root.join("proc/self");
        let [stat, status] = ["stat", "status"].map(|name| sys::read(&own.join(name)));
        let cpu_ticks = stat.as_deref().ok().and_then(cpu_ticks);
        let rss_kb = status.as_deref().ok().and_then(|text| status_value(text, "VmRSS:"));
        let schedstat = each_thread(&own, "schedstat", |text| {
            let mut numbers = text.split_whitespace().map(|w| w.parse::<u64>().ok());
            Some([numbers.next()??, numbers.next()??, numbers.next()??])
        });
        // A kernel without this accounting gives `0 0 0` for each thread. Ours ran, so it has run at least one time.
        let wait = schedstat.and_then(|threads| {
            let counted = threads.values().any(|[_, _, runs]| *runs > 0);
            counted
                .then(|| threads.into_iter().map(|(id, [_, wait, _])| (id, wait)).collect::<Threads>())
                .ok_or(io::ErrorKind::Unsupported.into())
        });
        let forced = each_thread(&own, "status", |text| status_value(text, "nonvoluntary_ctxt_switches:")).ok();
        let sources = [
            (ReaderName::OwnCpu, outcome(&stat, cpu_ticks.is_some())),
            (ReaderName::OwnWait, outcome(&wait, true)),
            (ReaderName::OwnStatus, outcome(&status, rss_kb.is_some() || forced.is_some())),
        ];
        (Self { cpu_ticks, rss_kb, wait_ns: wait.ok(), forced }, sources)
    }

    /// The values since `before`. None: this is the first read.
    pub(super) fn since(&self, before: Option<&Self>, not_seen: &mut Vec<String>) -> OwnCounters {
        let first = before.is_none();
        let mut stored = |name: &str, grew| kept(grew, first, || name.to_string(), not_seen);
        let threads = |get: fn(&Self) -> Option<&Threads>| match before {
            None => get(self).map(|_| 0),
            Some(b) => get(self).zip(get(b)).map(|(now, before)| threads_between(now, before)),
        };
        let ticks = before.map_or(self.cpu_ticks.map(|_| 0), |b| change(self.cpu_ticks, b.cpu_ticks));
        let out = OwnCounters {
            own_cpu_ms: stored("own_cpu_ms", ticks.map(|t| t * TICK_MS)),
            own_cpu_wait_us: stored("own_cpu_wait_us", threads(|r| r.wait_ns.as_ref()).map(|ns| ns / 1000)),
            own_forced_switches: stored("own_forced_switches", threads(|r| r.forced.as_ref())),
            own_rss_kb: self.rss_kb,
        };
        if out.own_rss_kb.is_none() {
            not_seen.push("own_rss_kb".to_string());
        }
        out
    }
}

/// A value of each thread. A thread can end between the list and its file, so one that does not read is left out. An
/// error: no thread gave a value.
fn each_thread<T>(own: &Path, file: &str, parse: impl Fn(&str) -> Option<T>) -> io::Result<HashMap<u32, T>> {
    let mut failed: Option<io::Error> = None;
    let mut found = HashMap::new();
    for name in sys::names(&own.join("task"))? {
        let Ok(id) = name.parse() else { continue };
        match sys::read(&own.join("task").join(&name).join(file)) {
            Ok(text) => found.extend(parse(&text).map(|v| (id, v))),
            // "Not found" can be a thread that ended: another cause says more.
            Err(e) if failed.as_ref().is_none_or(|f| f.kind() == io::ErrorKind::NotFound) => failed = Some(e),
            Err(_) => {}
        }
    }
    if found.is_empty() { Err(failed.unwrap_or(io::ErrorKind::InvalidData.into())) } else { Ok(found) }
}

/// The growth of the threads that both reads have: a lower limit in each case. A thread without a value before is new, or
/// it was not read then, and nothing tells the two apart: its total is only where the next comparison starts. The same is
/// true for a lower value, which is a new thread with an old number.
///
/// | Thread | Counted in this round |
/// |---|---|
/// | In both reads | the growth |
/// | New, with work before its first read | 0, then the growth |
/// | Ended, or not read in this round | 0 |
/// | Read again after a round without it | 0, then the growth |
/// | Another thread with an old number | 0 when its total is lower, else the part above the old total |
/// | No thread read at all | not known, in this round and the next one |
fn threads_between(now: &Threads, before: &Threads) -> u64 {
    now.iter().filter_map(|(id, n)| n.checked_sub(*before.get(id)?)).sum()
}

/// `utime` and `stime` of `/proc/self/stat`.
pub(super) fn cpu_ticks(text: &str) -> Option<u64> {
    let (_, rest) = text.rsplit_once(')')?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let ticks = |n: usize| fields.get(n)?.parse::<u64>().ok();
    Some(ticks(UTIME)? + ticks(STIME)?)
}

/// The number of a line `name:   123 kB` of a `status` file.
fn status_value(text: &str, name: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix(name))?.split_whitespace().next()?.parse().ok()
}
