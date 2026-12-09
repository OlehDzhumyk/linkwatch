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
        follow(&ctx.ifaces, stop, |names| sentinels::open(names), |e| ctx.emit(e), || std::thread::sleep(limits::IDLE));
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
        listen(|| open(&names), &mut emit, pause, end);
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

/// Stores the events until the stop request. A listener that cannot open gives one `not_seen`, one
/// that fails gives a `gap`; both get a new try after `pause`. The run goes on.
fn listen<S: Source>(
    mut open: impl FnMut() -> anyhow::Result<Listener<S>>,
    mut emit: impl FnMut(EventKind),
    mut pause: impl FnMut(),
    stopping: impl Fn() -> bool,
) {
    let mark = |action| EventKind::Uevent(UeventEvent::new(action, None, None));
    let mut said_not_seen = false;
    while !stopping() {
        match open() {
            Ok(mut listener) => {
                said_not_seen = false;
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
                if !said_not_seen {
                    warn!("uevents not seen: {e:#}");
                    emit(mark(UeventAction::NotSeen));
                    said_not_seen = true;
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
        listen(open, |e| stored.push(e), || pauses.set(pauses.get() + 1), || pauses.get() == 3);
        assert_eq!(tries.get(), 3);
        let uevent = |action| EventKind::Uevent(UeventEvent::new(action, None, None));
        let [not_seen, EventKind::HostAlert { .. }, EventKind::Uevent(_), gap] = &stored[..] else { panic!("{stored:?}") };
        assert_eq!((not_seen, gap), (&uevent(UeventAction::NotSeen), &uevent(UeventAction::Gap)));
    }
}
