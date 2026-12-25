//! The work of the CPUs (task 0684): `/proc/stat`, `/proc/softirqs`, `/proc/pressure/irq`.

use super::tests::Tree;
use super::*;
use crate::model::CpuCounters;
use serde_json::{Value, json};
use std::io::ErrorKind;

const S: u64 = 1_000_000_000;
const SHARES: [&str; 5] = ["cpu_busiest_pct", "cpu_irq_pct", "cpu_softirq_pct", "cpu_iowait_pct", "cpu_steal_pct"];

/// `cpuN` and its columns: user nice system idle iowait irq softirq steal guest guest_nice.
fn stat(cpus: &[(u32, Vec<u64>)]) -> String {
    let width = cpus.first().map_or(0, |(_, c)| c.len());
    let sum: Vec<u64> = (0..width).map(|n| cpus.iter().map(|(_, c)| c[n]).sum()).collect();
    let line = |name: &str, c: &[u64]| format!("{name} {}\n", c.iter().map(u64::to_string).collect::<Vec<_>>().join(" "));
    let all: String = cpus.iter().map(|(n, c)| line(&format!("cpu{n}"), c)).collect();
    format!("{}{all}intr 5 0 1\nctxt 9\nbtime 1\nprocesses 7\nprocs_running 3\nprocs_blocked 0\nsoftirq 1 2\n", line("cpu ", &sum))
}

/// `(received, sent)` for each CPU, between lines of other kinds.
fn softirqs(cpus: &[(u32, u32)]) -> String {
    let title: String = (0..cpus.len()).map(|n| format!("CPU{n:<8}")).collect();
    let row = |name: &str, value: fn(&(u32, u32)) -> u32| -> String {
        format!("{name:>12}:{}\n", cpus.iter().map(|c| format!(" {:>10}", value(c))).collect::<String>())
    };
    let other = row("TIMER", |_| 999);
    format!("                    {title}\n{other}{}{}{}", row("NET_TX", |c| c.1), row("NET_RX", |c| c.0), row("RCU", |_| 999))
}

fn put_stat(t: &Tree, cpus: &[(u32, Vec<u64>)]) {
    t.put("proc/stat", &stat(cpus));
}

/// One read of the CPUs alone, with the comparison of the collector.
fn read(c: &mut Collector, secs: u64) -> (CpuCounters, Vec<String>) {
    let r = c.read(secs * S);
    let not_seen = r.not_seen.into_iter().filter(|n| !n.starts_with("own_")).collect();
    (*r.cpu.expect("the group is in each line"), not_seen)
}

/// The brief: one of 64 CPUs is at 100 %, and the mean is 2 %.
#[test]
fn one_full_cpu_of_64_is_100_percent_and_the_line_is_as_long_as_that_of_one_cpu() {
    let line = |count: u32| {
        let t = Tree::new();
        let mut c = Collector::new(&t.0, vec!["eth0".into()]);
        t.put("proc/softirqs", &softirqs(&vec![(5, 5); count as usize]));
        put_stat(&t, &(0..count).map(|n| (n, vec![50, 0, 50, 900, 0, 0, 0, 0, 0, 0])).collect::<Vec<_>>());
        c.read(S);
        // CPU 0 worked for all of the 1000 ticks, the others for none.
        let grown = |n: u32| if n == 0 { vec![950, 0, 150, 900, 0, 0, 0, 0, 0, 0] } else { vec![50, 0, 50, 1900, 0, 0, 0, 0, 0, 0] };
        put_stat(&t, &(0..count).map(|n| (n, grown(n))).collect::<Vec<_>>());
        let mut now = vec![(5, 5); count as usize];
        now[0] = (12, 8);
        t.put("proc/softirqs", &softirqs(&now));
        serde_json::to_string(&c.read(11 * S)).unwrap()
    };
    let [one, many] = [line(1), line(64)];
    let cpu = &serde_json::from_str::<Value>(&many).unwrap()["cpu"];
    let want =
        json!({"cpu_busiest_pct": 100.0, "procs_running": 3, "procs_blocked": 0, "net_softirqs": 10, "net_softirqs_busiest_pct": 100.0});
    assert_eq!(cpu, &want);
    assert_eq!(one, many, "the count of CPUs does not change the record");
}

#[test]
fn each_share_has_its_column_and_guest_time_is_not_counted_two_times() {
    let t = Tree::new();
    let mut c = Collector::new(&t.0, vec![]);
    put_stat(&t, &[(0, vec![0; 10]), (1, vec![0; 10])]);
    let (first, not_seen) = read(&mut c, 1);
    let zero = json!({"cpu_busiest_pct": 0.0, "cpu_irq_pct": 0.0, "cpu_softirq_pct": 0.0, "cpu_iowait_pct": 0.0, "cpu_steal_pct": 0.0,
        "procs_running": 3, "procs_blocked": 0, "net_softirqs": 0, "irq_stall_us": 0});
    assert_eq!((serde_json::to_value(&first).unwrap(), not_seen), (zero, vec![]), "0 says that it was read");
    // CPU 0: 400 of 1000 ticks busy, 300 of them for a guest. CPU 1: 10 of 1000, all stolen.
    put_stat(&t, &[(0, vec![310, 0, 20, 500, 100, 30, 40, 0, 300, 0]), (1, vec![0, 0, 0, 990, 0, 0, 0, 10, 0, 0])]);
    let (now, not_seen) = read(&mut c, 11);
    let shares = [now.cpu_busiest_pct, now.cpu_irq_pct, now.cpu_softirq_pct, now.cpu_iowait_pct, now.cpu_steal_pct];
    assert_eq!((shares, not_seen), ([40.0, 1.5, 2.0, 5.0, 0.5].map(Some), vec![]));
    // One tick of 40000 is not "no change"; a share of 0 is left out.
    put_stat(&t, &[(0, vec![310, 0, 20, 20_500, 100, 31, 40, 0, 300, 0]), (1, vec![0, 0, 0, 20_989, 0, 0, 0, 10, 0, 0])]);
    let (now, not_seen) = read(&mut c, 21);
    let shares = [now.cpu_busiest_pct, now.cpu_irq_pct, now.cpu_softirq_pct, now.cpu_iowait_pct, now.cpu_steal_pct];
    assert_eq!((shares, not_seen), ([Some(0.01), Some(0.01), None, None, None], vec![]));
}

/// The hypervisor took the CPU while this system had work: that time is not free.
#[test]
fn stolen_time_makes_a_cpu_busy() {
    let t = Tree::new();
    let mut c = Collector::new(&t.0, vec![]);
    put_stat(&t, &[(0, vec![0; 10])]);
    read(&mut c, 1);
    put_stat(&t, &[(0, vec![100, 0, 0, 600, 0, 0, 0, 300, 0, 0])]);
    let (now, not_seen) = read(&mut c, 11);
    assert_eq!((now.cpu_busiest_pct, now.cpu_steal_pct, not_seen), (Some(40.0), Some(30.0), vec![]));
}

/// H1: the values of the wrong CPU are not compared, and no share is negative.
#[test]
fn another_set_of_cpus_or_a_lower_counter_is_not_known_and_the_next_read_is() {
    let t = Tree::new();
    let mut c = Collector::new(&t.0, vec![]);
    let cpu = |n: u32, user: u64, idle: u64, iowait: u64| (n, vec![user, 0, 0, idle, iowait, 0, 0, 0, 0, 0]);
    let mut round = |cpus: &[(u32, Vec<u64>)], secs: u64| {
        put_stat(&t, cpus);
        let (now, not_seen) = read(&mut c, secs);
        (now.cpu_busiest_pct, now.cpu_iowait_pct, not_seen)
    };
    let all = || SHARES.map(String::from).to_vec();
    round(&[cpu(0, 0, 0, 0), cpu(1, 0, 0, 0)], 1);
    assert_eq!(round(&[cpu(0, 50, 50, 0), cpu(1, 0, 100, 0)], 2), (Some(50.0), None, vec![]));
    assert_eq!(round(&[cpu(0, 50, 150, 0)], 3), (None, None, all()), "CPU 1 went off");
    assert_eq!(round(&[cpu(0, 60, 240, 0)], 4), (Some(10.0), None, vec![]));
    assert_eq!(round(&[cpu(1, 90, 300, 0)], 5), (None, None, all()), "one CPU as before, but another one");
    assert_eq!(round(&[cpu(1, 80, 400, 0)], 6), (None, None, all()), "a lower counter");
    assert_eq!(round(&[cpu(1, 80, 100, 0)], 7), (None, None, all()), "the idle time started again");
    assert_eq!(round(&[cpu(1, 80, 100, 50)], 8), (None, Some(100.0), vec![]));
    let lower = round(&[cpu(1, 90, 170, 20)], 9);
    assert_eq!(lower, (Some(20.0), None, vec!["cpu_iowait_pct".to_string()]), "`iowait` went down, the idle time took it");
    assert_eq!(round(&[cpu(1, 190, 169, 20)], 10), (Some(100.0), None, vec![]), "one tick of rounding on a full CPU");
    assert_eq!(round(&[cpu(1, 190, 169, 20)], 11), (None, None, all()), "no time went by: a source that stands still");
}

/// H2: an old or small kernel has fewer columns. What it does not have is missing, never 0.
#[test]
fn a_stat_file_with_fewer_columns_gives_only_its_shares() {
    let t = Tree::new();
    let mut c = Collector::new(&t.0, vec![]);
    let steal = || vec!["cpu_steal_pct".to_string()];
    put_stat(&t, &[(0, vec![0; 7])]);
    let (first, not_seen) = read(&mut c, 1);
    assert_eq!((first.cpu_steal_pct, first.cpu_softirq_pct, not_seen), (None, Some(0.0), steal()));
    put_stat(&t, &[(0, vec![10, 0, 0, 80, 0, 0, 10])]);
    let (now, not_seen) = read(&mut c, 2);
    assert_eq!((now.cpu_busiest_pct, now.cpu_softirq_pct, not_seen), (Some(20.0), Some(10.0), steal()));
    put_stat(&t, &[(0, vec![0; 4])]);
    read(&mut c, 3);
    put_stat(&t, &[(0, vec![1, 0, 0, 3])]);
    let (now, not_seen) = read(&mut c, 4);
    assert_eq!((now.cpu_busiest_pct, not_seen), (Some(25.0), SHARES[1..].iter().map(|s| s.to_string()).collect()));
}

#[test]
fn network_soft_interrupts_wrap_at_32_bits_and_another_set_of_cpus_is_not_known() {
    let t = Tree::new();
    let mut c = t.collector();
    let mut round = |cpus: &[(u32, u32)], secs: u64| {
        t.put("proc/softirqs", &softirqs(cpus));
        let r = c.read(secs * S);
        let cpu = r.cpu.unwrap();
        (cpu.net_softirqs, cpu.net_softirqs_busiest_pct, r.not_seen)
    };
    assert_eq!(round(&[(u32::MAX, 7), (4, 0)], 1), (Some(0), None, vec![]));
    assert_eq!(round(&[(1, 8), (5, 0)], 2), (Some(4), Some(75.0), vec![]), "2 over the wrap and 1 sent, and 1 of the other CPU");
    assert_eq!(round(&[(1, 8), (5, 0)], 3), (None, None, vec![]), "unchanged");
    assert_eq!(round(&[(9, 9)], 4), (None, None, vec!["net_softirqs".to_string()]));
    let bad = [
        ("CPU0\n NET_RX: 12\n", "no line NET_TX"),
        ("CPU0 CPU1\n NET_TX: 1 2\n NET_RX: 12\n", "no value of CPU 1"),
        ("CPU0 CPU1\n NET_TX: 1 2 3\n NET_RX: 12 13\n", "a value of no CPU"),
    ];
    for (secs, (text, why)) in (5..).zip(bad) {
        t.put("proc/softirqs", text);
        assert_eq!(c.read(secs * S).not_seen, ["net_softirqs"], "{why}");
        assert!(c.sources().contains(&(ReaderName::Softirqs, Err(ErrorKind::InvalidData))), "{why}");
    }
}

#[test]
fn the_time_that_interrupts_took_is_a_change_of_the_full_line() {
    let t = Tree::new();
    let mut c = t.collector();
    let mut round = |total: u64, secs: u64| {
        t.put("proc/pressure/irq", &format!("full avg10=0.00 avg60=0.00 avg300=0.00 total={total}\n"));
        let r = c.read(secs * S);
        (r.cpu.unwrap().irq_stall_us, r.not_seen)
    };
    assert_eq!(round(500, 1), (Some(0), vec![]));
    assert_eq!(round(507, 2), (Some(7), vec![]));
    assert_eq!(round(507, 3), (None, vec![]));
    assert_eq!(round(3, 4), (None, vec!["irq_stall_us".to_string()]));
}

/// The reviews of 0683: each reader has its own result, and a refused read is not "no such source".
#[test]
fn a_missing_file_names_its_values_and_the_cause_of_a_failed_read_is_kept() {
    let t = Tree::new();
    let mut c = Collector::new(&t.0, vec!["eth0".into()]);
    let readers = [ReaderName::ProcStat, ReaderName::Softirqs, ReaderName::IrqPressure];
    let of_cpu = |c: &Collector| c.sources().iter().copied().filter(|(r, _)| readers.contains(r)).collect::<Vec<_>>();
    c.read(S);
    assert_eq!(of_cpu(&c), readers.map(|r| (r, Ok(()))));
    let files = ["proc/stat", "proc/softirqs", "proc/pressure/irq"];
    files.iter().for_each(|f| t.remove(f));
    let (now, not_seen) = read(&mut c, 2);
    assert_eq!(now, CpuCounters::default(), "missing is not 0");
    let names = [&SHARES[..], &["procs_running", "procs_blocked", "net_softirqs", "irq_stall_us"]].concat();
    assert_eq!(not_seen, names);
    assert_eq!(of_cpu(&c), readers.map(|r| (r, Err(ErrorKind::NotFound))));
    // A directory in place of the file fails for root too.
    files.iter().for_each(|f| std::fs::create_dir_all(t.0.join(f)).unwrap());
    c.read(3 * S);
    assert_eq!(of_cpu(&c), readers.map(|r| (r, Err(ErrorKind::IsADirectory))));
}
