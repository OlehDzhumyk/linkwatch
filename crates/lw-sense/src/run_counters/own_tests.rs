//! The load of linkwatch itself (task 0684).

use super::tests::Tree;
use super::*;
use crate::model::OwnCounters;
use std::io::ErrorKind;

const S: u64 = 1_000_000_000;
const NAMES: [&str; 4] = ["own_cpu_ms", "own_cpu_wait_us", "own_forced_switches", "own_rss_kb"];
const READERS: [ReaderName; 3] = [ReaderName::OwnCpu, ReaderName::OwnWait, ReaderName::OwnStatus];

/// The process: `utime` and `stime` in ticks. The name of the program holds a space and a bracket.
fn process(t: &Tree, user: u64, system: u64) {
    t.put("proc/self/stat", &format!("7 (link) w) S 1 7 7 0 -1 4194304 100 0 0 0 {user} {system} 88 99 20 0 3 0 500 1000 250\n"));
    t.put("proc/self/status", "Name:\tlinkwatch\nVmHWM:\t   99999 kB\nVmRSS:\t   14336 kB\nThreads:\t2\nvoluntary_ctxt_switches:\t500\nnonvoluntary_ctxt_switches:\t1\n");
}

/// The thread `id`: its time in the queue in ns, and its forced switches.
fn thread(t: &Tree, id: u32, wait_ns: u64, forced: u64) {
    t.put(&format!("proc/self/task/{id}/schedstat"), &format!("123456 {wait_ns} 9\n"));
    let status = format!("Name:\tlw\nVmRSS:\t   14336 kB\nvoluntary_ctxt_switches:\t70\nnonvoluntary_ctxt_switches:\t{forced}\n");
    t.put(&format!("proc/self/task/{id}/status"), &status);
}

fn round(c: &mut Collector, secs: u64) -> (OwnCounters, Vec<String>) {
    let mut r = c.read(secs * S);
    r.not_seen.retain(|n| n.starts_with("own_"));
    (*r.own.expect("the group is in each line"), r.not_seen)
}

fn own(cpu: Option<u64>, wait: Option<u64>, forced: Option<u64>) -> OwnCounters {
    OwnCounters { own_cpu_ms: cpu, own_cpu_wait_us: wait, own_forced_switches: forced, own_rss_kb: Some(14336) }
}

#[test]
fn the_values_are_those_of_all_threads_also_when_one_comes_or_ends() {
    let t = Tree::new();
    let mut c = Collector::new(&t.0, vec![]);
    process(&t, 100, 50);
    thread(&t, 7, 1_000_000, 10);
    thread(&t, 8, 5_000_000, 20);
    assert_eq!(round(&mut c, 1), (own(Some(0), Some(0), Some(0)), vec![]), "no raw total");
    process(&t, 103, 52);
    thread(&t, 7, 1_040_000, 10);
    thread(&t, 8, 5_002_000, 23);
    assert_eq!(round(&mut c, 11), (own(Some(50), Some(42), Some(3)), vec![]), "5 ticks; the sum of both threads");
    assert_eq!(round(&mut c, 21), (own(None, None, None), vec![]), "unchanged; the memory is a level");
    // Thread 8 ended with a high total. The totals of the threads are lower than before.
    t.remove("proc/self/task/8");
    thread(&t, 7, 1_046_000, 12);
    assert_eq!(round(&mut c, 31), (own(None, Some(6), Some(2)), vec![]), "never negative");
    process(&t, 1, 1);
    assert_eq!(round(&mut c, 41), (own(None, None, None), vec!["own_cpu_ms".to_string()]), "lower than before");
}

/// Both sums are lower limits: a thread counts only between two reads in a row that both have it. Thread 7 is always there
/// and grows by 1 us and 1 switch in each round.
#[test]
fn the_total_of_a_thread_is_never_its_change() {
    let t = Tree::new();
    let mut c = Collector::new(&t.0, vec![]);
    process(&t, 1, 1);
    let mut at = 0;
    let mut next = |other: Option<(u64, u64)>| {
        at += 1;
        thread(&t, 7, at * 1_000, at);
        match other {
            Some((wait_us, forced)) => thread(&t, 8, wait_us * 1_000, forced),
            None => t.remove("proc/self/task/8"),
        }
        let (own, not_seen) = round(&mut c, at * 10);
        assert_eq!(not_seen, [""; 0]);
        (own.own_cpu_wait_us, own.own_forced_switches)
    };
    let got = |wait, forced| (Some(wait), Some(forced));
    assert_eq!(next(Some((5_000_000, 7_000))), got(0, 0));
    assert_eq!(next(Some((5_000_002, 7_003))), got(3, 4), "read two times in a row");
    // The kernel cut the list, or the files did not open.
    assert_eq!(next(None), got(1, 1), "not read one time");
    assert_eq!(next(Some((5_000_003, 7_004))), got(1, 1), "read again: 5 s are not the change of this round");
    assert_eq!(next(Some((5_000_005, 7_007))), got(3, 4));
    assert_eq!(next(Some((900, 90))), got(1, 1), "another thread has the number now, with a lower total");
    assert_eq!(next(Some((901, 91))), got(2, 2));
    assert_eq!(next(None), got(1, 1), "ended");
    assert_eq!(next(Some((40, 4))), got(1, 1), "a new thread that worked before its first read");
    assert_eq!(next(Some((41, 5))), got(2, 2));
}

/// No thread was read: not known in that round and in the next one, and no total comes after it.
#[test]
fn a_round_without_any_thread_is_not_known_and_neither_is_the_next_one() {
    let t = Tree::new();
    let mut c = Collector::new(&t.0, vec![]);
    process(&t, 1, 1);
    thread(&t, 7, 5_000_000, 50);
    round(&mut c, 1);
    let names = || vec!["own_cpu_wait_us".to_string(), "own_forced_switches".to_string()];
    t.remove("proc/self/task");
    assert_eq!(round(&mut c, 11), (own(None, None, None), names()));
    thread(&t, 7, 5_001_000, 51);
    assert_eq!(round(&mut c, 21), (own(None, None, None), names()), "nothing to compare with");
    thread(&t, 7, 5_003_000, 53);
    assert_eq!(round(&mut c, 31), (own(None, Some(2), Some(2)), vec![]));
}

/// A thread that ends during the read is no failure. A kernel without the accounting gives zeros: missing, not 0.
#[test]
fn a_value_that_the_kernel_does_not_count_is_missing_and_each_reader_says_why() {
    let t = Tree::new();
    t.remove("proc/self");
    let mut c = Collector::new(&t.0, vec![]);
    let of_own = |c: &Collector| c.sources().iter().copied().filter(|(r, _)| READERS.contains(r)).collect::<Vec<_>>();
    assert_eq!(round(&mut c, 1), (OwnCounters::default(), NAMES.map(String::from).to_vec()));
    assert_eq!(of_own(&c), READERS.map(|r| (r, Err(ErrorKind::NotFound))));
    process(&t, 1, 1);
    thread(&t, 7, 5, 5);
    std::fs::create_dir_all(t.0.join("proc/self/task/8")).unwrap();
    round(&mut c, 2);
    assert_eq!(of_own(&c), READERS.map(|r| (r, Ok(()))), "thread 8 has no files any more");
    t.put("proc/self/task/7/schedstat", "0 0 0\n");
    assert_eq!(round(&mut c, 3).1, ["own_cpu_wait_us"]);
    assert_eq!(of_own(&c)[1], (ReaderName::OwnWait, Err(ErrorKind::Unsupported)));
    // A directory in place of the file fails for root too.
    for file in ["stat", "status", "task/7/schedstat", "task/7/status"] {
        t.remove(&format!("proc/self/{file}"));
        std::fs::create_dir_all(t.0.join("proc/self").join(file)).unwrap();
    }
    assert_eq!(round(&mut c, 4).1.len(), 4);
    assert_eq!(of_own(&c), READERS.map(|r| (r, Err(ErrorKind::IsADirectory))));
}

/// H4, on the kernel of this test: another thread works and sleeps, and the main thread waits. The two files of the
/// process show nothing of it; `stat` and the files of the threads do.
#[test]
#[cfg(target_os = "linux")]
fn the_kernel_gives_two_values_of_the_main_thread_only() {
    use super::own::{OwnRead, cpu_ticks};
    use std::io::{Read, Write};
    let numbers = |file: &str| -> Vec<u64> {
        let text = std::fs::read_to_string(file).unwrap();
        text.split_whitespace().map(|w| w.parse().unwrap()).collect()
    };
    let sleeps = |file: &str| -> u64 {
        let text = std::fs::read_to_string(file).unwrap();
        text.lines().find_map(|l| l.strip_prefix("voluntary_ctxt_switches:")).unwrap().trim().parse().unwrap()
    };
    let main = || (numbers("/proc/self/schedstat")[0], sleeps("/proc/self/status"));
    let process = || cpu_ticks(&std::fs::read_to_string("/proc/self/stat").unwrap()).unwrap();
    let (main_before, process_before) = (main(), process());
    let (asks, answers) = std::os::unix::net::UnixStream::pair().unwrap();
    let (numbers, sleeps) = (&numbers, &sleeps);
    let work = move || {
        let mine = || (numbers("/proc/thread-self/schedstat")[0], sleeps("/proc/thread-self/status"));
        let before = mine();
        while mine().0 - before.0 < 200_000_000 {}
        // Each answer comes from the thread of the test: the read sleeps until then.
        while mine().1 - before.1 < 100 {
            (&asks).write_all(&[1]).unwrap();
            (&asks).read_exact(&mut [0]).unwrap();
        }
        drop(asks);
        let after = mine();
        (after.0 - before.0, after.1 - before.1)
    };
    let (worked_ns, slept) = std::thread::scope(|s| {
        let worker = s.spawn(work);
        // Until the worker ends and closes its side.
        while (&answers).read_exact(&mut [0]).is_ok() {
            let _ = (&answers).write_all(&[1]);
        }
        worker.join().unwrap()
    });
    let (main_after, ticks) = (main(), process() - process_before);
    assert!(worked_ns >= 200_000_000 && slept >= 100, "{worked_ns} {slept}");
    assert!(main_after.0 - main_before.0 < worked_ns / 2, "schedstat of the process is that of the main thread");
    assert!(main_after.1 - main_before.1 < slept / 2, "and so are the switches of status");
    assert!(ticks >= 15, "stat has the time of all threads: {ticks} ticks");
    let (now, sources) = OwnRead::read(Path::new("/"));
    assert!(sources.iter().all(|(_, r)| r.is_ok()), "{sources:?} {now:?}");
}
