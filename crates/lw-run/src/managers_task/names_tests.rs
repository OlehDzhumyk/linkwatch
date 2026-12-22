//! Task 0539 f2, f3: the kept device names follow a rename, and the name lookups cannot hold the
//! reader. The bus here has a virtual kernel: an interface has an index, and a rename changes its name.

use super::*;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

const NM: ManagerSource = ManagerSource::NetworkManager;
/// The time of a call that does not answer (`lw_sense::managers::limits::CALL`).
const CALL: Duration = managers::limits::CALL;

/// How the source answers a name lookup.
#[derive(Clone, Copy, PartialEq)]
enum Lookup {
    Works,
    /// No answer: an error after [`CALL`].
    Hangs,
}

enum Step {
    /// A state change of the device with this index (its path has the index too).
    Device(u32),
    /// The interface with this index has another name in the kernel and in the source.
    Rename(u32, &'static str),
    /// The same, but the source still gives the old name.
    KernelRename(u32, &'static str),
    /// The source starts or stops to answer.
    Set(Lookup),
    /// NetworkManager gets a new owner.
    Restart,
    /// The clock moves on at once: the reader can drop a `next` that waits, and with it the step.
    Sleep(Duration),
}

struct Host {
    steps: RefCell<VecDeque<Step>>,
    health: Result<(), ManagerNotSeen>,
    lookup: Cell<Lookup>,
    kernel: RefCell<HashMap<u32, &'static str>>,
    source: RefCell<HashMap<u32, &'static str>>,
    lookups: Cell<u32>,
    stop: watch::Sender<bool>,
}

impl Bus for &Host {
    async fn next(&mut self) -> Option<anyhow::Result<Message>> {
        loop {
            let step = self.steps.borrow_mut().pop_front();
            match step {
                Some(Step::Device(i)) => {
                    let path = format!("/org/freedesktop/NetworkManager/Devices/{i}");
                    let msg = Message::signal(path, "org.freedesktop.NetworkManager.Device", "StateChanged");
                    return Some(Ok(msg.build(&(30u32, 100u32, 38u32)).unwrap()));
                }
                Some(Step::Restart) => {
                    let msg = Message::signal("/org/freedesktop/DBus", "org.freedesktop.DBus", "NameOwnerChanged");
                    return Some(Ok(msg.build(&("org.freedesktop.NetworkManager", "", ":1.9")).unwrap()));
                }
                Some(Step::Rename(i, name)) => {
                    self.kernel.borrow_mut().insert(i, name);
                    self.source.borrow_mut().insert(i, name);
                }
                Some(Step::KernelRename(i, name)) => {
                    self.kernel.borrow_mut().insert(i, name);
                }
                Some(Step::Set(l)) => self.lookup.set(l),
                Some(Step::Sleep(d)) => tokio::time::advance(d).await,
                None => {
                    self.stop.send_replace(true);
                    std::future::pending::<()>().await;
                }
            }
        }
    }
    async fn health(&self, source: ManagerSource) -> Result<(), ManagerNotSeen> {
        if source == NM { self.health } else { Ok(()) }
    }
    async fn device_name(&self, _: ManagerSource, path: &str) -> anyhow::Result<Option<String>> {
        self.lookups.set(self.lookups.get() + 1);
        if self.lookup.get() == Lookup::Hangs {
            tokio::time::sleep(CALL).await;
            anyhow::bail!("no answer");
        }
        let index: u32 = path.rsplit('/').next().unwrap().parse().unwrap();
        Ok(self.source.borrow().get(&index).map(|n| n.to_string()))
    }
    fn index_of(&self, name: &str) -> Option<u32> {
        self.kernel.borrow().iter().find(|(_, n)| **n == name).map(|(i, _)| *i)
    }
}

/// What a run of the reader left.
struct Ran {
    /// The interfaces of the stored device events, in order.
    ifaces: Vec<String>,
    /// The count of the `gap` lines.
    lost: u64,
    lookups: u32,
    took: Duration,
}

/// Runs the reader over `steps`. The host has `wlo1` (3) and `eth0` (4); the run has these names
/// and `wlan9`.
async fn run_host(health: Result<(), ManagerNotSeen>, steps: Vec<Step>) -> Ran {
    let (tx, rx) = watch::channel(false);
    let names = HashMap::from([(3, "wlo1"), (4, "eth0")]);
    let host = Host {
        steps: RefCell::new(steps.into()),
        health,
        lookup: Cell::new(Lookup::Works),
        kernel: RefCell::new(names.clone()),
        source: RefCell::new(names),
        lookups: Cell::new(0),
        stop: tx,
    };
    let roles = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet), ("wlan9", IfaceRole::Wifi)];
    let list = hot_add::IfaceList::new(roles.iter().map(|(n, r)| (n.to_string(), *r)).collect());
    let mut events = Vec::new();
    let start = tokio::time::Instant::now();
    run(|| async { Ok(&host) }, || list.get(), |e| events.push(e), rx, Duration::from_secs(60)).await;
    Ran {
        ifaces: events.iter().filter_map(|e| e.iface.clone()).collect(),
        lost: events.iter().filter_map(|e| e.lost).sum(),
        lookups: host.lookups.get(),
        took: start.elapsed(),
    }
}

#[tokio::test(start_paused = true)]
async fn a_kept_name_follows_a_rename_and_a_new_interface() {
    use Step::*;
    let past = || Sleep(limits::NAME_UNSURE);
    let rows: [(&str, Vec<Step>, &[&str], u32); 6] = [
        ("no rename: one lookup, also after a long time", vec![Device(3), past(), Device(3)], &["wlo1", "wlo1"], 1),
        ("a rename", vec![Device(3), Rename(3, "wlan9"), Device(3), Device(3)], &["wlo1", "wlan9", "wlan9"], 2),
        (
            "a swap of two names: both names still exist",
            vec![Device(3), Device(4), Rename(3, "eth0"), Rename(4, "wlo1"), Device(3), Device(4)],
            &["wlo1", "eth0", "eth0", "wlo1"],
            4,
        ),
        (
            "the source gives the new name later",
            vec![Device(3), KernelRename(3, "wlan9"), Device(3), past(), Rename(3, "wlan9"), Device(3)],
            &["wlo1", "wlo1", "wlan9"],
            3,
        ),
        ("a device that has no name yet", vec![Device(5), Rename(5, "wlan9"), Device(5)], &["wlan9"], 2),
        ("a new name that is no path of the run", vec![Device(3), Rename(3, "docker0"), Device(3)], &["wlo1"], 2),
    ];
    for (case, steps, ifaces, lookups) in rows {
        let ran = run_host(Ok(()), steps).await;
        assert_eq!(ran.ifaces, ifaces, "{case}");
        assert_eq!((ran.lookups, ran.lost), (lookups, 0), "{case}");
    }
}

/// Each signal here is of a device that is not known, and the source does not answer.
#[tokio::test(start_paused = true)]
async fn a_source_that_refuses_or_hangs_does_not_hold_the_reader() {
    let signals = || (100..300).map(Step::Device);
    let refused = run_host(Err(ManagerNotSeen::Permission), signals().collect()).await;
    assert_eq!((refused.lookups, refused.lost, refused.took), (0, 200, Duration::ZERO), "a refused source is not asked");

    let hangs = run_host(Ok(()), std::iter::once(Step::Set(Lookup::Hangs)).chain(signals()).collect()).await;
    assert_eq!((hangs.lookups, hangs.lost), (limits::FAILED_LOOKUPS, 200), "each lost signal is counted");
    assert!(hangs.took < CALL * (limits::FAILED_LOOKUPS + 1), "not 2 s for each signal: {:?}", hangs.took);
}

#[tokio::test(start_paused = true)]
async fn the_lookups_go_on_after_a_success_a_restart_or_a_new_window() {
    use Step::*;
    let failed = || std::iter::once(Set(Lookup::Hangs)).chain((0..limits::FAILED_LOOKUPS).map(|_| Device(3)));
    let rows: [(&str, Vec<Step>, usize); 3] = [
        ("no event of the window after the bound", vec![Set(Lookup::Works), Device(3)], 0),
        ("the source started again", vec![Set(Lookup::Works), Restart, Device(3)], 1),
        ("a new window", vec![Set(Lookup::Works), Sleep(limits::WINDOW), Device(3)], 1),
    ];
    for (case, then, stored) in rows {
        let ran = run_host(Ok(()), failed().chain(then).collect()).await;
        assert_eq!(ran.ifaces.len(), stored, "{case}");
    }
    // One failure less than the bound, a success, and the same again: no wait for a new window.
    let nearly = || std::iter::once(Set(Lookup::Hangs)).chain((1..limits::FAILED_LOOKUPS).map(|_| Device(3)));
    let steps = nearly().chain([Set(Lookup::Works), Device(4)]).chain(nearly()).chain([Set(Lookup::Works), Device(3)]);
    assert_eq!(run_host(Ok(()), steps.collect()).await.ifaces, ["eth0", "wlo1"], "a success starts the count again");
}

/// Over the rate bound no event is stored, so a new device makes no call.
#[tokio::test(start_paused = true)]
async fn a_source_at_its_rate_bound_is_not_asked_for_a_new_device() {
    let flood = (0..limits::PER_WINDOW).map(|_| Step::Device(3));
    let ran = run_host(Ok(()), flood.chain([Step::Device(4)]).collect()).await;
    assert_eq!((ran.ifaces.len(), ran.lookups, ran.lost), (limits::PER_WINDOW as usize, 1, 1));
}
