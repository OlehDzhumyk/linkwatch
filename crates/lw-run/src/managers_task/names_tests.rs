//! Task 0539 f2, f3: the kept device names follow a rename, and the name lookups cannot hold the
//! reader. The bus here has a virtual kernel: an interface has an index, and a rename changes its name.

use super::*;
use lw_sense::managers::Message;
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
    /// The right answer, just before the time of the call ends.
    Slow,
    /// The bus policy refuses the call: an error at once.
    Denied,
}

/// The time of a [`Lookup::Slow`].
const SLOW: Duration = Duration::from_millis(1900);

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

impl<'h> Bus for &'h Host {
    async fn next(&mut self) -> Option<anyhow::Result<Received>> {
        loop {
            let step = self.steps.borrow_mut().pop_front();
            match step {
                Some(Step::Device(i)) => {
                    let path = format!("/org/freedesktop/NetworkManager/Devices/{i}");
                    let msg = Message::signal(path, "org.freedesktop.NetworkManager.Device", "StateChanged");
                    return Some(Ok(Received::Signal(msg.build(&(30u32, 100u32, 38u32)).unwrap())));
                }
                Some(Step::Restart) => {
                    let msg = Message::signal("/org/freedesktop/DBus", "org.freedesktop.DBus", "NameOwnerChanged");
                    return Some(Ok(Received::Signal(msg.build(&("org.freedesktop.NetworkManager", "", ":1.9")).unwrap())));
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
    fn device_name(&self, _: ManagerSource, path: &str) -> impl Future<Output = anyhow::Result<Option<String>>> + use<'h> {
        let (host, path) = (*self, path.to_string());
        async move {
            host.lookups.set(host.lookups.get() + 1);
            match host.lookup.get() {
                Lookup::Works => {}
                Lookup::Slow => tokio::time::advance(SLOW).await,
                Lookup::Denied => anyhow::bail!("AccessDenied"),
                Lookup::Hangs => {
                    tokio::time::advance(CALL).await;
                    anyhow::bail!("no answer");
                }
            }
            let index: u32 = path.rsplit('/').next().unwrap().parse().unwrap();
            Ok(host.source.borrow().get(&index).map(|n| n.to_string()))
        }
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
    /// The calls to the source. Each one that hangs holds the reader for [`CALL`].
    lookups: u32,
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
    run(|| async { Ok(&host) }, || list.get(), |e, _| events.push(e), rx, Duration::from_secs(60)).await;
    Ran {
        ifaces: events.iter().filter_map(|e| e.iface.clone()).collect(),
        lost: events.iter().filter_map(|e| e.lost).sum(),
        lookups: host.lookups.get(),
    }
}

#[tokio::test(start_paused = true)]
async fn a_kept_name_follows_a_rename_and_a_new_interface() {
    use Step::*;
    let past = || Sleep(limits::NAME_UNSURE);
    let rows: [(&str, Vec<Step>, &[&str], u32); 8] = [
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
        ("a device that has no name yet", vec![Device(5), Rename(5, "wlan9"), past(), Device(5)], &["wlan9"], 2),
        ("no name, and the next signal at once: the answer is kept", vec![Device(5), Rename(5, "wlan9"), Device(5)], &[], 1),
        (
            "the kernel swapped two names before the source did: the wrong name ends",
            vec![
                KernelRename(3, "eth0"),
                KernelRename(4, "wlo1"),
                Device(3),
                Rename(3, "eth0"),
                Rename(4, "wlo1"),
                Sleep(limits::NAME_AGE),
                Device(3),
            ],
            &["wlo1", "eth0"],
            2,
        ),
        ("a new name that is no path of the run", vec![Device(3), Rename(3, "docker0"), Device(3)], &["wlo1"], 2),
    ];
    for (case, steps, ifaces, lookups) in rows {
        let ran = run_host(Ok(()), steps).await;
        assert_eq!(ran.ifaces, ifaces, "{case}");
        assert_eq!((ran.lookups, ran.lost), (lookups, 0), "{case}");
    }
}

/// The bus policy of NetworkManager refuses the `Peer.Ping` of the health check, and allows the lookup.
#[tokio::test(start_paused = true)]
async fn a_source_that_refuses_only_the_health_check_gives_its_events() {
    let ran = run_host(Err(ManagerNotSeen::Permission), vec![Step::Device(3), Step::Device(3)]).await;
    assert_eq!((ran.ifaces, ran.lookups, ran.lost), (vec!["wlo1".to_string(); 2], 1, 0));
}

/// Each signal here is of a device that is not known.
#[tokio::test(start_paused = true)]
async fn a_source_that_refuses_or_hangs_does_not_hold_the_reader() {
    let signals = || (100..300).map(Step::Device);
    for (health, lookup) in [(Err(ManagerNotSeen::Permission), Lookup::Denied), (Ok(()), Lookup::Hangs)] {
        let ran = run_host(health, std::iter::once(Step::Set(lookup)).chain(signals()).collect()).await;
        assert_eq!((ran.lookups, ran.lost), (limits::FAILED_LOOKUPS, 200), "not a call for each signal; each lost one is counted");
    }
}

/// A lookup that works holds the reader too, so its answers have a bound.
#[tokio::test(start_paused = true)]
async fn answers_without_a_name_and_slow_answers_do_not_hold_the_reader() {
    let nameless = run_host(Ok(()), (0..200).map(|_| Step::Device(5)).collect()).await;
    assert_eq!((nameless.lookups, nameless.lost), (1, 0), "one call for 200 signals of a device without a name");

    let slow = run_host(Ok(()), std::iter::once(Step::Set(Lookup::Slow)).chain((100..300).map(Step::Device)).collect()).await;
    let calls = limits::LOOKUP_TIME.as_millis().div_ceil(SLOW.as_millis()) as u32;
    assert_eq!((slow.lookups, slow.lost), (calls, 200 - u64::from(calls)), "slow answers for 200 devices");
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

/// A name that is only too old is used until the source gives a new answer.
#[tokio::test(start_paused = true)]
async fn an_old_name_of_the_same_interface_is_used_while_no_lookup_works() {
    use Step::*;
    let aged = |then: Vec<Step>| [Device(3), Sleep(limits::NAME_AGE), Set(Lookup::Hangs)].into_iter().chain(then).collect();
    let unknown = (100..100 + limits::FAILED_LOOKUPS).map(Device);
    let nameless = vec![Device(5), Sleep(limits::NAME_UNSURE), Set(Lookup::Hangs), Device(5)];
    let rows: [(&str, Vec<Step>, &[&str], u64); 4] = [
        ("no lookup may run", aged(unknown.chain([Device(3)]).collect()), &["wlo1", "wlo1"], limits::FAILED_LOOKUPS.into()),
        ("the lookup fails", aged(vec![Device(3)]), &["wlo1", "wlo1"], 0),
        ("another interface has the name now", aged(vec![Rename(3, "eth0"), Rename(4, "wlo1"), Device(3)]), &["wlo1"], 1),
        ("an old answer \"no name\" is no name", nameless, &[], 1),
    ];
    for (case, steps, ifaces, lost) in rows {
        let ran = run_host(Ok(()), steps).await;
        assert_eq!((ran.ifaces, ran.lost), (ifaces.iter().map(|s| s.to_string()).collect(), lost), "{case}");
    }
}

/// Over the rate bound no event is stored, so a new device makes no call.
#[tokio::test(start_paused = true)]
async fn a_source_at_its_rate_bound_is_not_asked_for_a_new_device() {
    let flood = (0..limits::PER_WINDOW).map(|_| Step::Device(3));
    let ran = run_host(Ok(()), flood.chain([Step::Device(4)]).collect()).await;
    assert_eq!((ran.ifaces.len(), ran.lookups, ran.lost), (limits::PER_WINDOW as usize, 1, 1));
}
