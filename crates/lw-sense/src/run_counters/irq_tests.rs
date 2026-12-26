//! The interrupts of the measured adapters (task 0684).

use super::tests::Tree;
use super::*;
use crate::model::LinkInterrupts;
use std::io::ErrorKind;

const S: u64 = 1_000_000_000;

/// `/proc/interrupts` with the CPUs `cpus`: `(number, count of each CPU, names of the drivers)`.
fn table(cpus: &[u32], rows: &[(u32, &[u64], &str)]) -> String {
    let title: String = cpus.iter().map(|n| format!("CPU{n:<8}")).collect();
    let counts = |c: &[u64]| c.iter().map(|n| format!("{n:>10} ")).collect::<String>();
    let line = |(irq, c, names): &(u32, &[u64], &str)| format!("{irq:>4}: {} PCI-MSIX-0000:01:00.0   {irq}-edge      {names}\n", counts(c));
    let timer = format!(" LOC: {}  Local timer interrupts\n", counts(&vec![77_777; cpus.len()]));
    format!("            {title}\n{}{timer}", rows.iter().map(line).collect::<String>())
}

/// One round of `eth0`: the group, and the names of the interrupts in `not_seen`.
fn round(c: &mut Collector, secs: u64) -> (Option<LinkInterrupts>, Vec<String>) {
    let mut r = c.read(secs * S);
    r.not_seen.retain(|n| n == "eth0" || n.ends_with(":interrupts"));
    (r.links.remove(0).interrupts, r.not_seen)
}

fn eth0(t: &Tree) -> Collector {
    Collector::new(&t.0, vec!["eth0".into()])
}

fn got(count: u64, cpu: u32, pct: f64) -> (Option<LinkInterrupts>, Vec<String>) {
    (Some(LinkInterrupts { count: Some(count), busiest_cpu: Some(cpu), busiest_pct: Some(pct) }), vec![])
}

/// The state that is not known: the group is there and empty, and the name says it.
fn unknown() -> (Option<LinkInterrupts>, Vec<String>) {
    (Some(LinkInterrupts::default()), vec!["eth0:interrupts".to_string()])
}

fn first() -> (Option<LinkInterrupts>, Vec<String>) {
    (Some(LinkInterrupts { count: Some(0), ..Default::default() }), vec![])
}

fn unchanged() -> (Option<LinkInterrupts>, Vec<String>) {
    (Some(LinkInterrupts::default()), vec![])
}

#[test]
fn the_queues_of_an_adapter_are_one_sum_with_the_busiest_cpu() {
    let t = Tree::new();
    // The numbers of the device: its lines have a name without the interface.
    ["45", "46", "99"].iter().for_each(|n| t.put(&format!("sys/class/net/eth0/device/msi_irqs/{n}"), "msix\n"));
    let put = |a: [u64; 2], b: [u64; 2]| {
        let other: &[u64] = &[a[0] * 9, 5];
        t.put("proc/interrupts", &table(&[0, 2], &[(44, other, "nvme0q1"), (45, &a, "mlx5_comp0@pci"), (46, &b, "mlx5_comp1@pci")]));
    };
    put([100, 0], [0, 100]);
    let mut c = eth0(&t);
    assert_eq!(round(&mut c, 1), first());
    put([110, 0], [0, 130]);
    assert_eq!(round(&mut c, 11), got(40, 2, 75.0), "the number of the CPU, not its place in the title");
    assert_eq!(round(&mut c, 21), unchanged());
}

/// H3: without `msi_irqs` only the full name counts, and a line that two devices share says nothing about one.
#[test]
fn a_line_is_found_by_the_exact_name_and_never_by_a_part_of_it() {
    let t = Tree::new();
    let cases = [
        ("eth0", true),
        ("eth0-TxRx-0", true),
        ("eth0:rx", true),
        ("eth0_g0_rx", true),
        ("eth01", false),
        ("eth0.5", false),
        ("veth0", false),
        ("xhci_hcd:usb1", false),
        ("i801_smbus, eth0", false),
        ("eth0, ehci_hcd:usb2", false),
    ];
    for (name, mine) in cases {
        let mut c = eth0(&t);
        t.put("proc/interrupts", &table(&[0], &[(16, &[5], name)]));
        assert_eq!(round(&mut c, 1), if mine { first() } else { unknown() }, "{name}");
        t.put("proc/interrupts", &table(&[0], &[(16, &[9], name)]));
        assert_eq!(round(&mut c, 2), if mine { got(4, 0, 100.0) } else { unknown() }, "{name}: missing is not 0");
    }
}

/// The growth of the interrupts of each path, without `msi_irqs`. `others`: interfaces of this host that are not measured.
/// Each line grows by its number. None: not known.
fn grown<const N: usize>(paths: [&str; N], others: &[&str], names: &[&str]) -> [Option<u64>; N] {
    let t = Tree::new();
    others.iter().for_each(|o| t.put(&format!("sys/class/net/{o}/ifindex"), "90\n"));
    for file in ["ifindex", "device/uevent"] {
        paths.iter().for_each(|p| t.put(&format!("sys/class/net/{p}/{file}"), "91\n"));
    }
    let mut c = Collector::new(&t.0, paths.map(String::from).to_vec());
    let mut read = |times: u64| {
        let counts: Vec<[u64; 1]> = (1..=names.len() as u64).map(|irq| [1_000 + irq * times]).collect();
        let rows: Vec<(u32, &[u64], &str)> = (1..).zip(&counts).zip(names).map(|((irq, c), name)| (irq, &c[..], *name)).collect();
        t.put("proc/interrupts", &table(&[0], &rows));
        c.read((1 + times) * S)
    };
    read(0);
    let line = read(1);
    let mut n = 0;
    paths.map(|p| {
        let count = line.links[n].interrupts.as_ref().and_then(|i| i.count);
        n += 1;
        assert_eq!(count.is_none(), line.not_seen.contains(&format!("{p}:interrupts")), "{p}: {:?}", line.not_seen);
        count
    })
}

/// H3: an interface can have the name of another one with an ending that looks like a queue. A line that two interfaces of
/// the host can own is of neither, and the sum of an adapter with such a line is not known.
#[test]
fn a_line_that_two_interfaces_can_own_is_not_known() {
    // Line 1 grows by 1, line 2 by 2, line 3 by 3.
    assert_eq!(grown(["eth0", "eth1"], &["lo"], &["eth0-rx-0", "eth0-TxRx-1", "eth1"]), [Some(3), Some(3)], "whole names");
    assert_eq!(grown(["lan"], &[], &["lan-2"]), [Some(1)], "a queue: no such interface");
    assert_eq!(grown(["lan", "lan-2"], &[], &["lan-2"]), [None, None]);
    assert_eq!(grown(["lan", "lan-2"], &[], &["lan", "lan-2"]), [None, None], "queue 2 of `lan`, or the other adapter");
    assert_eq!(grown(["lan"], &["lan-2"], &["lan-2-rx-0"]), [None], "the other one is not measured");
    assert_eq!(grown(["lan"], &["lan-2"], &["lan-rx-0"]), [Some(1)], "certainly not of `lan-2`");
    assert_eq!(grown(["lan"], &["lan_b"], &["lan_b:tx"]), [None]);
    assert_eq!(grown(["eth1", "eth10", "eth1.5"], &[], &["eth1-rx-0", "eth10-rx-0", "eth1.5-rx-0"]), [Some(1), Some(2), Some(3)]);
    assert_eq!(grown(["PCI"], &[], &["nvme0q1"]), [None], "the name of the controller is not that of a driver");
}

/// H3: in a container `eth0` is a veth, and the file can show the line `eth0` of the computer.
#[test]
fn an_interface_without_a_device_never_gets_a_line_by_its_name() {
    // (the interface has `device`, the driver name of the line, the line is its own). None of them has `msi_irqs`.
    let cases = [
        (false, "eth0", false),
        (false, "eth0-rx-0", false),
        (true, "eth0", true),           // an ARM board
        (true, "xhci_hcd:usb1", false), // a USB adapter
    ];
    for (device, name, mine) in cases {
        let t = Tree::new();
        if !device {
            t.remove("sys/class/net/eth0/device");
        }
        let mut c = eth0(&t);
        t.put("proc/interrupts", &table(&[0], &[(16, &[5], name)]));
        assert_eq!(round(&mut c, 1), if mine { first() } else { unknown() }, "{name}, device: {device}");
        t.put("proc/interrupts", &table(&[0], &[(16, &[9], name)]));
        assert_eq!(round(&mut c, 2), if mine { got(4, 0, 100.0) } else { unknown() }, "{name}, device: {device}");
    }
}

/// Without the list of the interfaces nobody knows if another one owns the line. That is the cause, and not "no such line".
#[test]
fn a_failed_list_of_the_interfaces_is_not_an_empty_list() {
    let t = Tree::new();
    let mut c = eth0(&t);
    // A file in place of the directory fails for root too.
    t.remove("sys/class/net");
    t.put("sys/class/net", "");
    c.read(S);
    let causes: Vec<_> = c.interrupts().into_iter().map(|(_, r)| r.map_err(|e| e.kind())).collect();
    assert_eq!(causes, [Err(ErrorKind::NotADirectory)]);
}

/// H1, H3: the adapter comes back with new numbers, a CPU goes off, or a counter starts again.
#[test]
fn other_lines_other_cpus_or_a_lower_counter_are_not_known() {
    let t = Tree::new();
    let mut c = eth0(&t);
    let mut read = |cpus: &[u32], rows: &[(u32, &[u64], &str)], secs: u64| {
        t.put("proc/interrupts", &table(cpus, rows));
        round(&mut c, secs)
    };
    assert_eq!(read(&[0, 1], &[(45, &[5, 5], "eth0")], 1), first());
    assert_eq!(read(&[0, 1], &[(51, &[500, 5], "eth0")], 2), unknown(), "a new number with a higher count");
    assert_eq!(read(&[0, 1], &[(51, &[501, 5], "eth0")], 3), got(1, 0, 100.0));
    assert_eq!(read(&[0, 1], &[(51, &[502, 5], "eth0"), (52, &[9, 9], "eth0-tx")], 4), unknown(), "a new queue");
    assert_eq!(read(&[0, 1], &[(51, &[502, 5], "eth0")], 5), unknown(), "a queue went");
    assert_eq!(read(&[0], &[(51, &[900], "eth0")], 6), unknown(), "a CPU went off");
    assert_eq!(read(&[1], &[(51, &[901], "eth0")], 7), unknown(), "another CPU");
    assert_eq!(read(&[1], &[(51, &[3], "eth0")], 8), unknown(), "lower than before");
    t.link(9, 5);
    assert_eq!(read(&[1], &[(51, &[7], "eth0")], 9), unknown(), "another adapter with the same name and number");
    assert_eq!(read(&[1], &[(51, &[8], "eth0")], 10), got(1, 1, 100.0));
    t.remove("sys/class/net/eth0");
    assert_eq!(read(&[1], &[(51, &[9], "eth0")], 11), (None, vec!["eth0".to_string()]));
}

/// I1: the record does not grow with the CPUs, and I3: it has no name of a device.
#[test]
fn the_record_is_the_same_for_1_cpu_and_64_cpus_and_names_no_device() {
    let line = |count: u32| {
        let t = Tree::new();
        let mut c = eth0(&t);
        let cpus: Vec<u32> = (0..count).collect();
        for secs in [1, 2] {
            let mut counts = vec![0; count as usize];
            counts[0] = secs * 50;
            t.put("proc/interrupts", &table(&cpus, &[(44, &counts, "nvme0q1"), (45, &counts, "eth0")]));
            if secs == 2 {
                return serde_json::to_string(&c.read(secs * S)).unwrap();
            }
            c.read(secs * S);
        }
        unreachable!()
    };
    let [one, many] = [line(1), line(64)];
    assert!(one.contains(r#""interrupts":{"count":50,"busiest_cpu":0,"busiest_pct":100.0}"#), "{one}");
    assert_eq!(one, many);
    assert!(!many.contains("nvme") && !many.contains("PCI"), "{many}");
}

/// The cause of a read that gave nothing, for each path.
#[test]
fn each_path_says_why_its_interrupts_were_not_read() {
    let t = Tree::new();
    let mut c = Collector::new(&t.0, vec!["eth0".into(), "wlan0".into()]);
    let mut causes = || {
        c.read(S);
        c.interrupts().into_iter().map(|(iface, r)| (iface, r.map_err(|e| e.kind()))).collect::<Vec<_>>()
    };
    let both = |eth0, wlan0| vec![("eth0".to_string(), eth0), ("wlan0".to_string(), wlan0)];
    t.put("proc/interrupts", &table(&[0], &[(16, &[5], "eth0"), (17, &[5], "xhci_hcd")]));
    assert_eq!(causes(), both(Ok(()), Err(ErrorKind::NotFound)), "a USB adapter has no line of its own");
    t.put("proc/interrupts", "no title\n");
    assert_eq!(causes(), both(Err(ErrorKind::InvalidData), Err(ErrorKind::InvalidData)));
    t.remove("proc/interrupts");
    assert_eq!(causes(), both(Err(ErrorKind::NotFound), Err(ErrorKind::NotFound)));
    std::fs::create_dir_all(t.0.join("proc/interrupts")).unwrap();
    assert_eq!(causes(), both(Err(ErrorKind::IsADirectory), Err(ErrorKind::IsADirectory)));
}
