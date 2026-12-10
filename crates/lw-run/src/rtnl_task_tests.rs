use super::*;
use lw_sense::rtnl_events::Received;
use std::cell::Cell;
use std::rc::Rc;

/// The most opens of one test: a loop that opens again and again fails the test instead of hanging
/// it (0463 review f2).
const MAX_OPENS: usize = 10;

/// Checks the number of the open that starts now against [`MAX_OPENS`].
fn within_cap(open: usize) {
    assert!(open <= MAX_OPENS, "open number {open}: the listener loop does not end");
}

#[test]
fn a_run_that_is_dropped_without_a_stop_request_ends_the_thread() {
    let (tx, rx) = watch::channel(false);
    assert!(!stop_wanted(&rx));
    drop(tx);
    assert!(stop_wanted(&rx));
}

/// A new-link message of `eth0` (index 2, admin up).
fn eth0(carrier: bool) -> Vec<u8> {
    let mut msg = Vec::new();
    msg.extend(52u32.to_ne_bytes()); // length
    msg.extend(16u16.to_ne_bytes()); // RTM_NEWLINK
    msg.extend([0; 10]); // flags, sequence, port
    msg.extend([0, 0, 1, 0]); // family, pad, type
    msg.extend(2u32.to_ne_bytes()); // index
    msg.extend(1u32.to_ne_bytes()); // IFF_UP
    msg.extend(0u32.to_ne_bytes()); // change mask
    msg.extend(9u16.to_ne_bytes());
    msg.extend(3u16.to_ne_bytes()); // IFLA_IFNAME
    msg.extend(*b"eth0\0\0\0\0");
    msg.extend(5u16.to_ne_bytes());
    msg.extend(33u16.to_ne_bytes()); // IFLA_CARRIER
    msg.extend([u8::from(carrier), 0, 0, 0]);
    msg
}

/// A socket that starts with the carrier on and then receives one carrier loss.
struct Fake(bool);

impl Source for Fake {
    fn receive(&mut self) -> anyhow::Result<Received> {
        Ok(if std::mem::take(&mut self.0) { Received::Datagram(eth0(false)) } else { Received::Idle })
    }
    fn snapshot(&mut self) -> anyhow::Result<Vec<Vec<u8>>> {
        Ok(vec![eth0(true)])
    }
    fn now_ns(&self) -> u64 {
        0
    }
}

/// What the task did with an opener that fails `fails` times, and a stop request at the wait
/// number `stop_at` or after the first receive.
struct Ran {
    stored: Vec<RtnlChange>,
    opens: u32,
    waits: u32,
}

fn run_listen(fails: u32, stop_at: u32) -> Ran {
    let (mut stored, mut opens, mut waits) = (Vec::new(), 0, 0);
    let received = std::cell::Cell::new(false);
    let ended = listen(
        || {
            opens += 1;
            anyhow::ensure!(opens > fails, "denied");
            Listener::new(Fake(true), &["eth0".to_string()])
        },
        |e| {
            received.set(e.change == RtnlChange::LinkDown);
            stored.push(e.change);
        },
        || {
            waits += 1;
            waits == stop_at
        },
        || received.get(),
        &mut false,
    );
    assert!(ended.is_ok(), "{ended:?}");
    Ran { stored, opens, waits }
}

#[test]
fn a_listener_that_cannot_open_is_retried_every_60_s_and_says_not_seen_once() {
    // Each wait is 1 s.
    let works_later = run_listen(2, 1_000);
    assert_eq!(works_later.stored, [RtnlChange::NotSeen, RtnlChange::LinkDown], "events arrive after the retry");
    assert_eq!((works_later.opens, works_later.waits), (3, 120));

    let two_days = run_listen(u32::MAX, 172_800);
    assert_eq!(two_days.stored, [RtnlChange::NotSeen]);
    assert_eq!(two_days.opens, 2_880, "one try each 60 s");

    let stopped_in_the_wait = run_listen(u32::MAX, 5);
    assert_eq!((stopped_in_the_wait.opens, stopped_in_the_wait.waits), (1, 5), "the stop does not wait for the 60 s");
}

/// A socket that only waits. At its third receive it adds `wlx9` to the list; at the 50th receive
/// of all sockets together it sets `stop`, so a loop that never reopens ends the test, not hangs it.
struct Waiting {
    list: IfaceList,
    receives: Rc<Cell<u32>>,
    stop: Rc<Cell<bool>>,
}

impl Source for Waiting {
    fn receive(&mut self) -> anyhow::Result<Received> {
        self.receives.set(self.receives.get() + 1);
        if self.receives.get() == 3 {
            self.list.add_new(vec![("wlx9".into(), IfaceRole::Wifi)]);
        }
        self.stop.set(self.receives.get() >= 50);
        Ok(Received::Idle)
    }
    fn snapshot(&mut self) -> anyhow::Result<Vec<Vec<u8>>> {
        Ok(vec![eth0(true)])
    }
    fn now_ns(&self) -> u64 {
        0
    }
}

/// Task 0463 (0457 review f2): a path added during the run ends the listen, and the next listener
/// opens with the new list. Without it the new path has no link, address or route events.
#[test]
fn the_listener_opens_again_with_the_new_list_after_a_path_is_added() {
    let list = IfaceList::new(vec![("eth0".into(), IfaceRole::Ethernet)]);
    let (receives, stop) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
    let mut opened: Vec<Vec<String>> = Vec::new();
    let open = |names: &[String]| {
        opened.push(names.to_vec());
        within_cap(opened.len());
        Listener::new(Waiting { list: list.clone(), receives: receives.clone(), stop: stop.clone() }, names)
    };
    let ended = follow(&list, || stop.get(), open, |_| {}, || {});
    assert!(ended.is_ok(), "{ended:?}");
    assert_eq!(opened, [vec!["eth0".to_string()], vec!["eth0".to_string(), "wlx9".to_string()]]);
}

/// Task 0463 (0457 review f5): a listener that cannot open says `NotSeen` once for the run, not
/// once more after each hot add.
#[test]
fn a_listener_that_cannot_open_says_not_seen_once_also_after_a_hot_add() {
    let list = IfaceList::new(vec![("eth0".into(), IfaceRole::Ethernet)]);
    let (idles, mut stored, mut opens) = (Cell::new(0), Vec::new(), Vec::new());
    let open = |names: &[String]| -> anyhow::Result<Listener<Fake>> {
        opens.push(names.len());
        within_cap(opens.len());
        anyhow::bail!("denied")
    };
    let idle = || {
        idles.set(idles.get() + 1);
        if idles.get() == 3 {
            list.add_new(vec![("wlx9".into(), IfaceRole::Wifi)]); // the hot add, in the first retry pause
        }
    };
    // 130 waits: the add at wait 3, then two more tries (each 60 waits) with the new list.
    let ended = follow(&list, || idles.get() >= 130, open, |e| stored.push(e.change), idle);
    assert!(ended.is_ok(), "{ended:?}");
    assert_eq!(opens[..2], [1, 2], "the new list opens at once after the add");
    assert_eq!(stored, [RtnlChange::NotSeen]);
}

/// Task 0467 (0463 review f1): an open that works clears the `NotSeen` flag. A second outage of the
/// listener (open fails, open works, hot add, open fails) says `NotSeen` again.
#[test]
fn a_second_outage_after_a_working_open_says_not_seen_again() {
    let list = IfaceList::new(vec![("eth0".into(), IfaceRole::Ethernet)]);
    let (receives, stop, opens) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)), Cell::new(0));
    let mut stored = Vec::new();
    let open = |names: &[String]| -> anyhow::Result<Listener<Waiting>> {
        opens.set(opens.get() + 1);
        within_cap(opens.get());
        anyhow::ensure!(opens.get() == 2, "denied");
        // The third receive adds `wlx9`: the listen ends and the third open has the new list.
        Listener::new(Waiting { list: list.clone(), receives: receives.clone(), stop: stop.clone() }, names)
    };
    let ended = follow(&list, || stop.get() || opens.get() >= 3, open, |e| stored.push(e.change), || {});
    assert!(ended.is_ok(), "{ended:?}");
    assert_eq!(opens.get(), 3, "fail, work, fail");
    assert_eq!(stored, [RtnlChange::NotSeen, RtnlChange::NotSeen], "each outage says NotSeen");
}
