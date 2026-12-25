//! The clock rule, the sleep of the CPUs, swap, the disk with the session, and the virtual machine (task 0684).

use super::tests::Tree;
use super::*;
use crate::model::{CpuGovernor, SystemLevels};
use std::io::ErrorKind;

const S: u64 = 1_000_000_000;
/// The readers of `system.rs`.
pub(super) const SYSTEM_READERS: [ReaderName; 6] = [
    ReaderName::CpuGovernor,
    ReaderName::CpuIdle,
    ReaderName::Swap,
    ReaderName::SessionDisk,
    ReaderName::FsErrors,
    ReaderName::VirtualMachine,
];
const CPU: &str = "sys/devices/system/cpu";
const DISK_NAMES: [&str; 4] = ["disk_reads", "disk_read_ms", "disk_writes", "disk_write_ms"];

impl Tree {
    /// One CPU, no swap, and the disk of this folder with the name `planted/d0`.
    pub(super) fn system(&self) {
        self.put(&format!("{CPU}/cpufreq/policy0/scaling_governor"), "schedutil\n");
        self.idle_state(0, 0, 0, "0");
        self.put("proc/meminfo", "MemTotal: 99 kB\nSwapCached: 7 kB\nSwapTotal:       0 kB\nSwapFree:        0 kB\n");
        self.disk([10, 20, 30, 40]);
        self.put("sys/fs/ext4/planted!d0/errors_count", "0\n");
        self.put("proc/cpuinfo", "processor\t: 0\nflags\t\t: fpu vme\nbugs\t\t: spectre_v1\n");
    }

    fn idle_state(&self, cpu: u32, state: u32, latency: u64, disable: &str) {
        let dir = format!("{CPU}/cpu{cpu}/cpuidle/state{state}");
        self.put(&format!("{dir}/latency"), &format!("{latency}\n"));
        self.put(&format!("{dir}/disable"), &format!("{disable}\n"));
    }

    /// `diskstats` with the disk of this folder between two others: reads, their ms, writes, their ms.
    fn disk(&self, [reads, read_ms, writes, write_ms]: [u64; 4]) {
        let (major, minor) = sys::device(&self.0).unwrap();
        let other = |minor: u32| format!("{major} {minor} planted1 901 902 903 904 905 906 907 908 909 910 911\n");
        let ours = format!("{major:4} {minor:7} planted/d0 {reads} 502 503 {read_ms} {writes} 505 506 {write_ms} 507 508 509 0 0 0 0\n");
        self.put("proc/diskstats", &[other(minor + 1), ours, other(minor + 10)].concat());
    }
}

/// One round of the levels, on a line without paths. Only the names and results of this module.
fn round(levels: &mut HostLevels, secs: u64) -> (RunCounters, Vec<SourceRead>) {
    let mut line = RunCounters::default();
    let mut sources = levels.add(secs * S, &mut line);
    sources.retain(|(r, _)| SYSTEM_READERS.contains(r));
    (line, sources)
}

/// The levels and changes of a tree with [`Tree::system`] alone: the sockets and settings are absent, and not looked at.
fn system(levels: &mut HostLevels, secs: u64) -> (SystemLevels, Vec<String>) {
    let (line, _) = round(levels, secs);
    let ours = ["cpu_governor", "cpu_idle_exit_us", "swap_total_kb", "swap_used_kb", "fs_errors", "virtual_machine"];
    let not_seen = line.not_seen.into_iter().filter(|n| ours.contains(&n.as_str()) || DISK_NAMES.contains(&n.as_str())).collect();
    (*line.system.expect("due"), not_seen)
}

#[test]
fn the_disk_gives_changes_and_the_others_levels_each_60_s() {
    let t = Tree::new();
    t.system();
    let mut levels = HostLevels::new(&t.0, &t.0);
    let quiet = SystemLevels {
        cpu_governor: Some(CpuGovernor::Schedutil),
        cpu_idle_exit_us: Some(0),
        swap_total_kb: Some(0),
        swap_used_kb: Some(0),
        fs_errors: Some(0),
        ..Default::default()
    };
    let first = SystemLevels { disk_reads: Some(0), disk_read_ms: Some(0), disk_writes: Some(0), disk_write_ms: Some(0), ..quiet.clone() };
    assert_eq!(system(&mut levels, 5), (first, vec![]), "no raw total of the disk");
    let (between, sources) = round(&mut levels, 15);
    assert_eq!((between, sources), (RunCounters::default(), vec![]), "not due");
    t.disk([11, 22, 30, 44]);
    t.put("proc/meminfo", "SwapTotal: 4096 kB\nSwapFree: 1000 kB\n");
    t.put("sys/fs/ext4/planted!d0/errors_count", "3\n");
    let want = SystemLevels {
        secs: Some(60.0),
        disk_reads: Some(1),
        disk_read_ms: Some(2),
        disk_write_ms: Some(4),
        swap_total_kb: Some(4096),
        swap_used_kb: Some(3096),
        fs_errors: Some(3),
        ..quiet.clone()
    };
    assert_eq!(system(&mut levels, 65), (want.clone(), vec![]), "the writes did not change");
    let text = serde_json::to_string(&want).unwrap();
    assert!(!text.contains("planted"), "no name of a disk: {text}");
    // Without the line for one round, and then with a lower counter of 32 bits: no change is known.
    t.put("proc/diskstats", "");
    let gone = system(&mut levels, 125);
    assert_eq!((gone.0.disk_reads, gone.0.fs_errors), (None, None));
    assert_eq!(gone.1, [&DISK_NAMES[..], &["fs_errors"]].concat());
    t.disk([12, 23, 31, 45]);
    assert_eq!(system(&mut levels, 185).1, DISK_NAMES, "no value at the round before");
    t.disk([13, 1, 31, 45]);
    let lower = system(&mut levels, 245);
    assert_eq!((lower.0.disk_reads, lower.0.disk_read_ms, lower.1), (Some(1), None, vec!["disk_read_ms".to_string()]));
}

/// H5: the session on a file system without a disk of its own, or with one that is not ext4, is missing and not 0.
#[test]
fn a_session_without_a_disk_line_is_missing_and_each_reader_says_why() {
    let t = Tree::new();
    t.system();
    t.remove("sys/fs");
    let mut levels = HostLevels::new(&t.0, &t.0);
    assert_eq!(system(&mut levels, 1).1, ["fs_errors"], "xfs: the disk is there");
    let why = |levels: &mut HostLevels, secs| round(levels, secs).1.into_iter().map(|(_, r)| r).collect::<Vec<_>>();
    let missing = Err(ErrorKind::NotFound);
    assert_eq!(why(&mut HostLevels::new(&t.0, &t.0), 1), [Ok(()), Ok(()), Ok(()), Ok(()), missing, Ok(())]);
    let text = std::fs::read_to_string(t.0.join("proc/diskstats")).unwrap();
    t.put("proc/diskstats", text.lines().next().unwrap());
    assert_eq!(why(&mut HostLevels::new(&t.0, &t.0), 1)[3..5], [missing, missing], "tmpfs, btrfs, overlay: only other disks");
    // The folder with the sessions comes later: the next round finds it.
    t.system();
    let mut late = HostLevels::new(&t.0, t.0.join("later"));
    assert_eq!(why(&mut late, 1)[3], missing);
    std::fs::create_dir(t.0.join("later")).unwrap();
    assert_eq!(why(&mut late, 61)[3], Ok(()));
    // Nothing at all, and then a directory in place of each file, which fails for root too.
    for path in ["proc/meminfo", "proc/diskstats", "proc/cpuinfo", "sys"] {
        t.remove(path);
    }
    let mut none = HostLevels::new(&t.0, &t.0);
    assert_eq!(system(&mut none, 1).1.len(), 10);
    let governor = format!("{CPU}/cpufreq/policy0/scaling_governor");
    let state = format!("{CPU}/cpu0/cpuidle/state0/disable");
    for file in [governor.as_str(), &state, "proc/meminfo", "proc/diskstats", "proc/cpuinfo"] {
        std::fs::create_dir_all(t.0.join(file)).unwrap();
    }
    assert_eq!(round(&mut none, 61).1, SYSTEM_READERS.map(|r| (r, Err(ErrorKind::IsADirectory))));
}

#[test]
fn the_clock_rule_and_the_sleep_are_one_value_for_all_cpus() {
    let t = Tree::new();
    t.system();
    let read = || system(&mut HostLevels::new(&t.0, &t.0), 1).0;
    let rule = |policy: u32, word: &str| t.put(&format!("{CPU}/cpufreq/policy{policy}/scaling_governor"), &format!("{word}\n"));
    use CpuGovernor::*;
    let words = [
        ("performance", Performance),
        ("powersave", Powersave),
        ("ondemand", Ondemand),
        ("conservative", Conservative),
        ("schedutil", Schedutil),
        ("userspace", Userspace),
        ("planted", Other),
    ];
    for (word, want) in words {
        rule(0, word);
        assert_eq!(read().cpu_governor, Some(want), "{word}");
    }
    rule(4, "powersave");
    assert_eq!(read().cpu_governor, Some(Mixed));
    // All CPUs of group 0 are off: the kernel refuses its file.
    t.remove(&format!("{CPU}/cpufreq/policy0/scaling_governor"));
    assert_eq!(read().cpu_governor, Some(Powersave));
    // State 10 is deeper than state 9, and it is off on CPU 0. CPU 1 has no folder; CPU 2 has a shorter sleep.
    for (state, latency, disable) in [(1, 2, "0"), (9, 133, "0"), (10, 1034, "1")] {
        t.idle_state(0, state, latency, disable);
    }
    t.put(&format!("{CPU}/cpu1/online"), "0\n");
    t.idle_state(2, 1, 5, "0");
    assert_eq!(read().cpu_idle_exit_us, Some(133));
    t.idle_state(0, 10, 1034, "0");
    assert_eq!(read().cpu_idle_exit_us, Some(1034));
}

/// I1 for the levels of 60 s: 64 CPUs write the same fields as one.
#[test]
fn the_group_does_not_grow_with_the_cpus() {
    let t = Tree::new();
    t.system();
    let read = || serde_json::to_string(&system(&mut HostLevels::new(&t.0, &t.0), 1)).unwrap();
    let one = read();
    for cpu in 1..64 {
        t.put(&format!("{CPU}/cpufreq/policy{cpu}/scaling_governor"), "schedutil\n");
        t.idle_state(cpu, 0, 0, "0");
    }
    assert_eq!(read(), one);
}

/// H5: ARM has no list `flags`. Then "virtual" is not known: a "no" would be false.
#[test]
fn a_virtual_machine_is_yes_no_or_not_known_one_time_for_a_run() {
    let t = Tree::new();
    t.system();
    let read = |levels: &mut HostLevels, secs| {
        let (line, sources) = round(levels, secs);
        let named = line.not_seen.iter().any(|n| n == "virtual_machine");
        (line.virtual_machine, named, sources.into_iter().find(|(r, _)| *r == ReaderName::VirtualMachine).map(|(_, r)| r))
    };
    let mut no = HostLevels::new(&t.0, &t.0);
    assert_eq!(read(&mut no, 1), (Some(false), false, Some(Ok(()))));
    assert_eq!(read(&mut no, 61), (None, false, None), "one time");
    t.put("proc/cpuinfo", "processor\t: 0\nvmx flags\t: vnmi\nflags\t\t: fpu hypervisor vme\n");
    assert_eq!(read(&mut HostLevels::new(&t.0, &t.0), 1).0, Some(true));
    t.put("proc/cpuinfo", "processor\t: 0\nFeatures\t: fp asimd\nCPU implementer\t: 0x41\n");
    let mut arm = HostLevels::new(&t.0, &t.0);
    for secs in [1, 61, 121] {
        assert_eq!(read(&mut arm, secs), (None, true, Some(Err(ErrorKind::NotFound))), "{secs}");
    }
    assert_eq!(read(&mut arm, 181), (None, false, None), "no fourth try");
}

/// The time of each new read on this host, the middle of 21 reads.
/// `cargo test -p lw-sense time_of_each_new_read -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement on a Linux host, not a check"]
fn time_of_each_new_read() {
    let root = Path::new("/");
    let ifaces: Vec<String> = sys::names(&root.join("sys/class/net")).unwrap().into_iter().take(2).collect();
    let middle_us = |read: &mut dyn FnMut()| {
        let mut times: Vec<u128> = (0..21)
            .map(|_| {
                let start = std::time::Instant::now();
                read();
                start.elapsed().as_micros()
            })
            .collect();
        times.sort_unstable();
        times[10]
    };
    let mut system = system::SystemRead::new(".".into());
    println!("cpu (10 s): {} us", middle_us(&mut || drop(CpuRead::read(root))));
    println!("interrupts of {} paths (10 s): {} us", ifaces.len(), middle_us(&mut || drop(IrqRead::read(root, &ifaces))));
    println!("own (10 s): {} us", middle_us(&mut || drop(OwnRead::read(root))));
    println!("system (60 s): {} us", middle_us(&mut || drop(system.add(root, 0, &mut RunCounters::default()))));
    println!("virtual machine (one time): {} us", middle_us(&mut || drop(system::virtual_machine(root))));
}
