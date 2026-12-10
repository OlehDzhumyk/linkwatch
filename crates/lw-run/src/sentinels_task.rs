//! The uevent listener on its own blocking thread (task 0424). It shares only the store queue with
//! the 1 s tick, and a send to that queue never blocks.

use super::*;
use crate::hot_add::IfaceList;
use lw_sense::sentinels::{self, Listener, Source};

mod limits {
    use std::time::Duration;

    /// The pause before a new try, after a socket that did not open or a failed receive.
    pub(super) const RETRY: Duration = Duration::from_secs(60);
    /// How often the pause looks for the stop request.
    pub(super) const IDLE: Duration = Duration::from_secs(1);
}

pub(super) async fn sentinels_loop(ctx: Ctx) -> anyhow::Result<()> {
    tokio::task::spawn_blocking(move || {
        let stop = || stop_wanted(&ctx.shutdown);
        follow(&ctx.ifaces, stop, sentinels::open, |e| ctx.emit(e), || std::thread::sleep(limits::IDLE));
    })
    .await
    .context("uevent thread")
}

/// The listener follows the paths of the run: a path added during the run (task 0457) ends the
/// listen, and the next one opens with the new list. The list only grows. `open` opens a listener
/// for the names, `idle` is the pause of one `limits::IDLE` step.
fn follow<S: Source>(
    list: &IfaceList,
    stop: impl Fn() -> bool,
    mut open: impl FnMut(&[String]) -> anyhow::Result<Listener<S>>,
    mut emit: impl FnMut(EventKind),
    idle: impl Fn(),
) {
    // One flag for the run: a reopen after a hot add must not say `not_seen` again (review f5).
    let mut said_not_seen = false;
    loop {
        let names: Vec<String> = list.get().iter().map(|(n, _)| n.clone()).collect();
        let end = || stop() || list.get().len() != names.len();
        let pause = || {
            let mut left = limits::RETRY;
            while !left.is_zero() && !end() {
                idle();
                left = left.saturating_sub(limits::IDLE);
            }
        };
        listen(|| open(&names), &mut emit, pause, end, &mut said_not_seen);
        if stop() {
            return;
        }
    }
}

/// The stop request, or a run that was dropped without one. The runtime waits for this thread when
/// it shuts down, so the thread must end in both cases.
fn stop_wanted(shutdown: &watch::Receiver<bool>) -> bool {
    *shutdown.borrow() || shutdown.has_changed().is_err()
}

/// Stores the events until the stop request. A listener that cannot open gives one `not_seen`
/// (`said_not_seen` says it was given already; an open that works clears it), one that fails gives
/// a `gap`; both get a new try after `pause`. The run goes on.
fn listen<S: Source>(
    mut open: impl FnMut() -> anyhow::Result<Listener<S>>,
    mut emit: impl FnMut(EventKind),
    mut pause: impl FnMut(),
    stopping: impl Fn() -> bool,
    said_not_seen: &mut bool,
) {
    let mark = |action| EventKind::Uevent(UeventEvent::new(action, None, None));
    while !stopping() {
        match open() {
            Ok(mut listener) => {
                *said_not_seen = false;
                while !stopping() {
                    match listener.next_events() {
                        Ok(events) => events.into_iter().for_each(&mut emit),
                        Err(e) => {
                            warn!("uevents lost: {e:#}");
                            emit(mark(UeventAction::Gap));
                            break;
                        }
                    }
                }
                listener.flush().into_iter().for_each(&mut emit);
            }
            Err(e) => {
                if !*said_not_seen {
                    warn!("uevents not seen: {e:#}");
                    emit(mark(UeventAction::NotSeen));
                    *said_not_seen = true;
                }
            }
        }
        if !stopping() {
            pause();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_sense::rtnl_events::Received;
    use std::cell::Cell;
    use std::rc::Rc;

    /// The most opens of one test: a loop that opens again and again fails the test instead of
    /// hanging it (0463 review f2).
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

    /// One datagram, then a failed receive.
    struct Once(Option<Vec<u8>>);

    impl Source for Once {
        fn receive(&mut self) -> anyhow::Result<Received> {
            self.0.take().map(Received::Datagram).context("gone")
        }

        fn now_ns(&self) -> u64 {
            0
        }
    }

    /// The CPU time of the idle listener on this host, per hour.
    /// `cargo test --release -p lw-run _cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement on a Linux host, not a check"]
    fn uevent_cost() {
        const RECEIVES: u32 = 40;
        let cpu_ns = || -> u64 {
            let text = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
            text.split_whitespace().next().unwrap().parse().unwrap()
        };
        let mut listener = sentinels::open(&["eth0".into()]).unwrap();
        let (before, started, mut events) = (cpu_ns(), clock::mono_ns(), 0);
        for _ in 0..RECEIVES {
            events += listener.next_events().unwrap().len();
        }
        let (cpu, wall) = ((cpu_ns() - before) as f64, (clock::mono_ns() - started) as f64);
        println!("cost: uevent listener {:.1} ms CPU per hour; {events} events in {:.0} s", cpu / wall * 3600e3, wall / 1e9);
    }

    #[test]
    fn a_socket_that_cannot_open_is_not_seen_once_and_is_tried_again() {
        let remove = b"remove@/x\0ACTION=remove\0SUBSYSTEM=net\0INTERFACE=eth0\0".to_vec();
        let (mut stored, tries, pauses) = (Vec::new(), Cell::new(0), Cell::new(0));
        let open = || {
            tries.set(tries.get() + 1);
            anyhow::ensure!(tries.get() == 3, "denied");
            Ok(Listener::new(Once(Some(remove.clone())), std::path::Path::new("/nonexistent-lw-root"), &["eth0".into()]))
        };
        listen(open, |e| stored.push(e), || pauses.set(pauses.get() + 1), || pauses.get() == 3, &mut false);
        assert_eq!(tries.get(), 3);
        let uevent = |action| EventKind::Uevent(UeventEvent::new(action, None, None));
        let [not_seen, EventKind::HostAlert { .. }, EventKind::Uevent(_), gap] = &stored[..] else { panic!("{stored:?}") };
        assert_eq!((not_seen, gap), (&uevent(UeventAction::NotSeen), &uevent(UeventAction::Gap)));
    }

    /// A socket that only waits. At its third receive it adds `wlx9` to the list; at the 50th
    /// receive of all sockets together it sets `stop`, so a loop that never reopens ends the test,
    /// not hangs it.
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

        fn now_ns(&self) -> u64 {
            0
        }
    }

    /// Task 0463 (0457 review f2): a path added during the run ends the listen, and the next
    /// listener opens with the new list.
    #[test]
    fn the_listener_opens_again_with_the_new_list_after_a_path_is_added() {
        let list = IfaceList::new(vec![("eth0".into(), IfaceRole::Ethernet)]);
        let (receives, stop) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
        let mut opened: Vec<Vec<String>> = Vec::new();
        let open = |names: &[String]| {
            opened.push(names.to_vec());
            within_cap(opened.len());
            let source = Waiting { list: list.clone(), receives: receives.clone(), stop: stop.clone() };
            Ok(Listener::new(source, std::path::Path::new("/nonexistent-lw-root"), names))
        };
        follow(&list, || stop.get(), open, |_| {}, || {});
        assert_eq!(opened, [vec!["eth0".to_string()], vec!["eth0".to_string(), "wlx9".to_string()]]);
    }

    /// Task 0463 (0457 review f5): a socket that cannot open says `not_seen` once for the run, not
    /// once more after each hot add.
    #[test]
    fn a_socket_that_cannot_open_says_not_seen_once_also_after_a_hot_add() {
        let list = IfaceList::new(vec![("eth0".into(), IfaceRole::Ethernet)]);
        let (idles, mut stored, mut opens) = (Cell::new(0), Vec::new(), Vec::new());
        let open = |names: &[String]| -> anyhow::Result<Listener<Once>> {
            opens.push(names.len());
            within_cap(opens.len());
            anyhow::bail!("denied")
        };
        let idle = || {
            idles.set(idles.get() + 1);
            if idles.get() == 3 {
                list.add_new(vec![("wlx9".into(), IfaceRole::Wifi)]); // the hot add, in the first pause
            }
        };
        // 130 steps of 1 s: the add at step 3, then the new list is tried at once and after 60 s.
        follow(&list, || idles.get() >= 130, open, |e| stored.push(e), idle);
        assert_eq!(opens[..2], [1, 2], "the new list opens at once after the add");
        let not_seen = EventKind::Uevent(UeventEvent::new(UeventAction::NotSeen, None, None));
        assert_eq!(stored, [not_seen]);
    }

    /// Task 0467 (0463 review f1): an open that works clears the `not_seen` flag. A second outage
    /// of the socket (open fails, open works, hot add, open fails) says `not_seen` again.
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
            let source = Waiting { list: list.clone(), receives: receives.clone(), stop: stop.clone() };
            Ok(Listener::new(source, std::path::Path::new("/nonexistent-lw-root"), names))
        };
        follow(&list, || stop.get() || opens.get() >= 3, open, |e| stored.push(e), || {});
        assert_eq!(opens.get(), 3, "fail, work, fail");
        let not_seen = EventKind::Uevent(UeventEvent::new(UeventAction::NotSeen, None, None));
        assert_eq!(stored, [not_seen.clone(), not_seen], "each outage says not_seen");
    }
}
