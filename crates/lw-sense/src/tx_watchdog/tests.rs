use super::*;
use std::io::{Error, ErrorKind};

fn reading(ifindex: u64, queues: &[(u32, u64)]) -> io::Result<Reading> {
    Ok(Reading { ifindex, queues: queues.iter().copied().collect() })
}

/// `queues`, `total`, `grew`, `why` and `meaning` of a stored value.
type Row = (u32, u64, Option<u64>, Option<WatchdogWhy>, WatchdogMeaning);

fn row(w: TxWatchdog) -> Row {
    (w.queues, w.total.unwrap(), w.grew, w.why, w.meaning)
}

/// Each row: the reads in sequence, and what the last one stores.
#[test]
fn the_growth_is_a_fact_or_it_has_a_cause() {
    use WatchdogMeaning::{Counts, NotKnown};
    use WatchdogWhy::*;
    let failed = || Err(Error::from(ErrorKind::PermissionDenied));
    let rows: Vec<(&str, Vec<io::Result<Reading>>, Row)> = vec![
        ("the first value is stored", vec![reading(2, &[(0, 0), (1, 0)])], (2, 0, None, Some(FirstRead), NotKnown)),
        ("a count before the session", vec![reading(2, &[(0, 3), (1, 4)])], (2, 7, None, Some(FirstRead), Counts)),
        ("a failed read before it", vec![failed(), reading(2, &[(0, 3)])], (1, 3, None, Some(FirstRead), Counts)),
        ("no growth", vec![reading(2, &[(0, 3)]), reading(2, &[(0, 3)])], (1, 3, Some(0), None, Counts)),
        ("0 and 0", vec![reading(2, &[(0, 0)]), reading(2, &[(0, 0)])], (1, 0, Some(0), None, NotKnown)),
        ("both queues grow", vec![reading(2, &[(0, 1), (1, 10)]), reading(2, &[(0, 3), (1, 15)])], (2, 18, Some(7), None, Counts)),
        ("one goes down", vec![reading(2, &[(0, 5), (1, 1)]), reading(2, &[(0, 2), (1, 9)])], (2, 11, None, Some(CounterRestart), Counts)),
        ("a new adapter at 0", vec![reading(2, &[(0, 5)]), reading(9, &[(0, 0)])], (1, 0, None, Some(NewAdapter), NotKnown)),
        ("a new adapter, higher", vec![reading(2, &[(0, 5)]), reading(9, &[(0, 6)])], (1, 6, None, Some(NewAdapter), Counts)),
        // The growth of the whole gap. A bundle has no total, so the growth is its only trace.
        (
            "growth in a gap",
            vec![reading(2, &[(0, 5), (1, 1)]), failed(), failed(), reading(2, &[(0, 6), (1, 4)])],
            (2, 10, Some(4), Some(AfterGap), Counts),
        ),
        ("no growth in a gap", vec![reading(2, &[(0, 5)]), failed(), reading(2, &[(0, 5)])], (1, 5, Some(0), Some(AfterGap), Counts)),
        (
            "one gap, one mark",
            vec![reading(2, &[(0, 5)]), failed(), reading(2, &[(0, 6)]), reading(2, &[(0, 8)])],
            (1, 8, Some(2), None, Counts),
        ),
        ("a new adapter in a gap", vec![reading(2, &[(0, 5)]), failed(), reading(9, &[(0, 8)])], (1, 8, None, Some(NewAdapter), Counts)),
        ("a restart in a gap", vec![reading(2, &[(0, 5)]), failed(), reading(2, &[(0, 1)])], (1, 1, None, Some(CounterRestart), Counts)),
        // The counter of a queue that comes back goes on in the kernel: 40 is no growth of now.
        ("a queue comes", vec![reading(2, &[(0, 5)]), reading(2, &[(0, 5), (1, 40)])], (2, 45, None, Some(QueuesChanged), Counts)),
        ("a queue goes", vec![reading(2, &[(0, 5), (1, 40)]), reading(2, &[(0, 5)])], (1, 5, None, Some(QueuesChanged), Counts)),
        (
            "a queue goes, another grows",
            vec![reading(2, &[(0, 5), (1, 40)]), reading(2, &[(0, 7)])],
            (1, 7, Some(2), Some(QueuesChanged), Counts),
        ),
        (
            "a queue comes in a gap",
            vec![reading(2, &[(0, 5)]), failed(), reading(2, &[(0, 7), (1, 40)])],
            (2, 47, None, Some(QueuesChanged), Counts),
        ),
        (
            "the same count of other queues",
            vec![reading(2, &[(0, 5), (1, 4)]), reading(2, &[(0, 5), (2, 6)])],
            (2, 11, None, Some(QueuesChanged), Counts),
        ),
    ];
    for (case, reads, want) in rows {
        let mut known = Known::default();
        let last = reads.into_iter().map(|r| known.next(r)).last().unwrap();
        assert_eq!(row(last.unwrap()), want, "{case}");
    }
}

#[test]
fn a_failed_read_has_no_value_and_keeps_its_cause() {
    let mut known = Known::default();
    known.next(reading(2, &[(0, 5)])).unwrap();
    assert_eq!(known.next(Err(Error::from(ErrorKind::PermissionDenied))).unwrap_err().kind(), ErrorKind::PermissionDenied);
}

/// The reads of sysfs, in a fake tree.
#[cfg(target_os = "linux")]
mod files {
    use super::*;
    use crate::model::LinkCounters;
    use std::path::Path;

    fn put(root: &Path, iface: &str, file: &str, text: &str) {
        let path = root.join("sys/class/net").join(iface).join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// One read of `ifaces`: the lines and the kinds of the results.
    fn read(w: &mut TxWatchdogs, ifaces: &[&str], not_seen: &[&str]) -> (RunCounters, Vec<(String, Option<ErrorKind>)>) {
        let links = ifaces.iter().map(|i| LinkCounters { iface: (*i).into(), ..Default::default() }).collect();
        let mut out = RunCounters { links, not_seen: not_seen.iter().map(|s| (*s).into()).collect(), ..Default::default() };
        let reads = w.add(&mut out);
        (out, reads.into_iter().map(|(i, r)| (i, r.err().map(|e| e.kind()))).collect())
    }

    fn stored(c: &RunCounters, n: usize) -> Option<(u32, Option<u64>, Option<u64>)> {
        c.links[n].tx_watchdog.as_ref().map(|w| (w.queues, w.total, w.grew))
    }

    #[test]
    fn each_transmit_queue_of_each_path_is_read() {
        let root = tempfile::tempdir().unwrap();
        for (iface, index, q0, q1) in [("eth0", "2\n", "1\n", "20\n"), ("wlan0", "3\n", "0\n", "300\n")] {
            put(root.path(), iface, "ifindex", index);
            put(root.path(), iface, "queues/tx-0/tx_timeout", q0);
            put(root.path(), iface, "queues/tx-1/tx_timeout", q1);
            put(root.path(), iface, "queues/rx-0/tx_timeout", "4000\n"); // not a transmit queue
        }
        let mut w = TxWatchdogs::new(root.path());
        let (first, results) = read(&mut w, &["eth0", "wlan0"], &[]);
        assert_eq!((stored(&first, 0), stored(&first, 1)), (Some((2, Some(21), None)), Some((2, Some(300), None))));
        assert_eq!(results, [("eth0".into(), None), ("wlan0".into(), None)]);
        assert!(first.not_seen.is_empty());
        put(root.path(), "eth0", "queues/tx-1/tx_timeout", "23\n");
        // The list of paths can change: each value belongs to its name.
        let (second, _) = read(&mut w, &["wlan0", "eth0"], &[]);
        assert_eq!((stored(&second, 0), stored(&second, 1)), (Some((2, Some(300), Some(0))), Some((2, Some(24), Some(3)))));
    }

    #[test]
    fn missing_and_not_read_are_two_things_and_neither_is_0() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        for iface in ["bare0", "noqueue0", "old0", "bad0", "half0"] {
            put(at, iface, "ifindex", "2\n");
        }
        put(at, "noqueue0", "queues/rx-0/rps_cpus", "0\n");
        put(at, "old0", "queues/tx-0/xps_cpus", "0\n"); // a kernel without the file
        put(at, "bad0", "queues/tx-0/tx_timeout", "\n");
        put(at, "half0", "queues/tx-0/tx_timeout", "7\n"); // one queue of two is no sum
        put(at, "half0", "queues/tx-1/tx_timeout", "x\n");
        // A name that leads out of the directory of the interfaces is not read, also when the files are there.
        put(at, "../eth0", "ifindex", "2\n");
        put(at, "../eth0", "queues/tx-0/tx_timeout", "7\n");
        let rows = [
            ("gone0", ErrorKind::NotFound),
            ("bare0", ErrorKind::NotFound),
            ("noqueue0", ErrorKind::NotFound),
            ("old0", ErrorKind::NotFound),
            ("../eth0", ErrorKind::NotFound),
            ("bad0", ErrorKind::InvalidData),
            ("half0", ErrorKind::InvalidData),
        ];
        for (iface, kind) in rows {
            let (line, results) = read(&mut TxWatchdogs::new(at), &[iface], &[]);
            assert_eq!(line.links[0].tx_watchdog, None, "{iface}");
            assert_eq!(line.not_seen, [format!("{iface}:tx_watchdog")], "{iface}");
            assert_eq!(results, [(iface.to_string(), Some(kind))], "{iface}");
        }
    }

    #[test]
    fn an_adapter_that_goes_away_during_the_read_gives_no_value() {
        const ENODEV: i32 = 19;
        const EINVAL: i32 = 22;
        const EACCES: i32 = 13;
        let root = tempfile::tempdir().unwrap();
        put(root.path(), "eth0", "queues/tx-0/tx_timeout", "");
        // The interface index before the queue, the counter of the queue, and the index after it.
        let rows = [
            (
                [
                    Ok("2
"),
                    Ok("5
"),
                    Ok("2
"),
                ],
                Ok(5),
            ),
            (
                [
                    Ok("2
"),
                    Ok("5
"),
                    Ok("9
"),
                ],
                Err(ErrorKind::InvalidData),
            ), // another adapter took the name
            (
                [
                    Err(ENODEV),
                    Ok("5
"),
                    Ok("2
"),
                ],
                Err(ErrorKind::NotFound),
            ),
            (
                [
                    Ok("2
"),
                    Err(ENODEV),
                    Ok("2
"),
                ],
                Err(ErrorKind::NotFound),
            ),
            (
                [
                    Ok("2
"),
                    Ok("5
"),
                    Err(ENODEV),
                ],
                Err(ErrorKind::NotFound),
            ),
            (
                [
                    Err(EINVAL),
                    Ok("5
"),
                    Ok("2
"),
                ],
                Err(ErrorKind::NotFound),
            ),
            (
                [
                    Ok("2
"),
                    Ok("5
"),
                    Err(EINVAL),
                ],
                Err(ErrorKind::NotFound),
            ),
            (
                [
                    Ok("2
"),
                    Err(EINVAL),
                    Ok("2
"),
                ],
                Err(ErrorKind::InvalidInput),
            ), // only the index says "gone" with it
            (
                [
                    Err(EACCES),
                    Ok("5
"),
                    Ok("2
"),
                ],
                Err(ErrorKind::PermissionDenied),
            ),
        ];
        for (reads, want) in rows {
            let mut next = reads.into_iter();
            let read = |_: &Path| next.next().unwrap().map(String::from).map_err(Error::from_raw_os_error);
            let got = sys::reading_with(&root.path().join("sys/class/net/eth0"), read);
            assert_eq!(got.map(|r| r.queues[&0]).map_err(|e| e.kind()), want, "{reads:?}");
        }
    }

    /// The interface was not there for the other counters of the line: the line says it one time, and it has no
    /// watchdog value beside "not there", also when the interface is back.
    #[test]
    fn an_interface_that_the_line_did_not_see_has_no_value() {
        let root = tempfile::tempdir().unwrap();
        put(root.path(), "eth0", "ifindex", "2\n");
        put(root.path(), "eth0", "queues/tx-0/tx_timeout", "5\n");
        let mut w = TxWatchdogs::new(root.path());
        read(&mut w, &["eth0"], &[]);
        let (gone, results) = read(&mut w, &["eth0"], &["eth0"]);
        assert_eq!((stored(&gone, 0), gone.not_seen), (None, vec!["eth0".to_string()]));
        assert_eq!(results, [("eth0".into(), Some(ErrorKind::NotFound))]);
        put(root.path(), "eth0", "ifindex", "9\n");
        put(root.path(), "eth0", "queues/tx-0/tx_timeout", "0\n");
        let (back, _) = read(&mut w, &["eth0"], &[]);
        assert_eq!(back.links[0].tx_watchdog.as_ref().unwrap().why, Some(WatchdogWhy::NewAdapter));
    }
}
