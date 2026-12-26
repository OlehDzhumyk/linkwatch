use super::*;
use lw_sense::managers::{Message, Variant};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

#[path = "managers_task/waiting_tests.rs"]
mod waiting_tests;

const NM_DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const NM_PATH: &str = "/org/freedesktop/NetworkManager/Devices/3";

/// The `Device.StateChanged` signal of NetworkManager, as on the bus (body `uuu`).
fn nm_state(path: &str, new: u32, old: u32, reason: u32) -> Message {
    Message::signal(path, NM_DEVICE, "StateChanged").build(&(new, old, reason)).unwrap()
}

fn owner(name: &str, up: bool) -> Message {
    let new = if up { ":1.77" } else { "" };
    Message::signal("/org/freedesktop/DBus", "org.freedesktop.DBus", "NameOwnerChanged").build(&(name, ":1.5", new)).unwrap()
}

fn iwd_state(path: &str, state: &str) -> Message {
    let props = HashMap::from([("State", Variant::from(state)), ("ConnectedNetwork", Variant::from("/net/connman/iwd/0/4/x"))]);
    let body = ("net.connman.iwd.Station", props, Vec::<String>::new());
    Message::signal(path, "org.freedesktop.DBus.Properties", "PropertiesChanged").build(&body).unwrap()
}

const WPA_PATH: &str = "/fi/w1/wpa_supplicant1/Interfaces/1";

/// One property change of the wpa_supplicant interface at [`WPA_PATH`], with the network beside the codes.
fn wpa(codes: &[(&'static str, i32)]) -> Message {
    wpa_at(WPA_PATH, codes)
}

fn wpa_at(path: &str, codes: &[(&'static str, i32)]) -> Message {
    let private = ("CurrentBSS", Variant::from("/fi/w1/wpa_supplicant1/Interfaces/1/BSSs/7"));
    let props: HashMap<_, _> = codes.iter().map(|(k, v)| (*k, Variant::from(*v))).chain([private]).collect();
    let body = ("fi.w1.wpa_supplicant1.Interface", props, Vec::<String>::new());
    Message::signal(path, "org.freedesktop.DBus.Properties", "PropertiesChanged").build(&body).unwrap()
}

/// One step of a scripted connection.
enum Step {
    Msg(Message),
    /// A signal of NetworkManager that the reader lost: the bus did not say who owns the name.
    Lost,
    /// A pause of the bus (the paused test clock moves on).
    Sleep(Duration),
    /// The connection ends.
    End,
    /// The source answers the health check like this from now on.
    Health(ManagerSource, Result<(), ManagerNotSeen>),
    /// The source gives another interface name for this device path from now on.
    Rename(&'static str, &'static str),
}

/// A connection that gives `steps`, then asks for the stop and waits forever.
struct Script {
    steps: VecDeque<Step>,
    health: HashMap<ManagerSource, Result<(), ManagerNotSeen>>,
    /// The interface name of each device path; the test can change it (a restart).
    names: Rc<RefCell<HashMap<String, String>>>,
    lookups: Rc<Cell<usize>>,
    /// The next lookups that fail (a timeout, `AccessDenied`).
    fail: Rc<Cell<usize>>,
    /// The time that each of the next lookups takes; the ones after them take none.
    slow: Rc<RefCell<VecDeque<Duration>>>,
    stop: Rc<watch::Sender<bool>>,
    /// The start of the run: the zero of [`Script::now`].
    start: tokio::time::Instant,
}

impl Bus for Script {
    fn now(&self) -> MadeAt {
        let time = self.start.elapsed(); // ak-allow(test-wall-clock): the paused clock, no real time until 2027-03-25
        MadeAt { ts: chrono::DateTime::UNIX_EPOCH, mono_ns: time.as_nanos() as u64 }
    }
    async fn next(&mut self) -> Option<anyhow::Result<Received>> {
        loop {
            match self.steps.pop_front() {
                Some(Step::Msg(m)) => return Some(Ok(Received::Signal(m))),
                Some(Step::Lost) => return Some(Ok(Received::Lost(ManagerSource::NetworkManager))),
                Some(Step::Sleep(d)) => tokio::time::advance(d).await,
                Some(Step::End) => return None,
                Some(Step::Health(source, answer)) => {
                    self.health.insert(source, answer);
                }
                Some(Step::Rename(path, name)) => {
                    self.names.borrow_mut().insert(path.into(), name.into());
                }
                None => {
                    let _ = self.stop.send(true);
                    std::future::pending::<()>().await;
                }
            }
        }
    }
    async fn health(&self, source: ManagerSource) -> Result<(), ManagerNotSeen> {
        self.health.get(&source).copied().unwrap_or(Ok(()))
    }
    fn device_name(&self, _: ManagerSource, path: &str) -> impl Future<Output = anyhow::Result<Option<String>>> + use<> {
        self.lookups.set(self.lookups.get() + 1);
        let fails = self.fail.get() > 0;
        self.fail.set(self.fail.get().saturating_sub(1));
        let (slow, names, path) = (self.slow.borrow_mut().pop_front(), self.names.clone(), path.to_string());
        async move {
            if let Some(time) = slow {
                tokio::time::sleep(time).await; // ak-allow(test-sleep): the paused clock, no real time until 2027-03-25
            }
            anyhow::ensure!(!fails, "lookup timed out");
            Ok(names.borrow().get(&path).cloned())
        }
    }
}

/// A run with one connection of `steps` on the run list `list`; returns what it stored.
struct Rig {
    list: hot_add::IfaceList,
    health: HashMap<ManagerSource, Result<(), ManagerNotSeen>>,
    names: Rc<RefCell<HashMap<String, String>>>,
    lookups: Rc<Cell<usize>>,
    fail: Rc<Cell<usize>>,
    slow: Rc<RefCell<VecDeque<Duration>>>,
}

impl Rig {
    fn new(list: &[(&str, IfaceRole)]) -> Self {
        let names = HashMap::from([(NM_PATH.to_string(), "wlo1".to_string())]);
        Self {
            list: hot_add::IfaceList::new(list.iter().map(|(n, r)| (n.to_string(), *r)).collect()),
            health: HashMap::new(),
            names: Rc::new(RefCell::new(names)),
            lookups: Rc::new(Cell::new(0)),
            fail: Rc::new(Cell::new(0)),
            slow: Rc::default(),
        }
    }

    /// The path `wlo1` with its wpa_supplicant interface at [`WPA_PATH`].
    fn wpa() -> Self {
        let rig = Self::new(&[("wlo1", IfaceRole::Wifi)]);
        rig.names.borrow_mut().insert(WPA_PATH.into(), "wlo1".into());
        rig
    }

    async fn run(&self, steps: Vec<Step>) -> Vec<ManagerEvent> {
        self.run_logged(0, steps).await.0
    }

    /// Also the time that each stored event has, from the start of the run. Only for a test with `start_paused`.
    async fn run_timed(&self, steps: Vec<Step>) -> Vec<(Duration, ManagerEvent)> {
        let start = tokio::time::Instant::now(); // ak-allow(test-wall-clock): the paused clock, no real time until 2027-03-25
        let mut at = Vec::new();
        let on_stored = |made: Option<MadeAt>| at.push(made.map_or_else(|| start.elapsed(), |m| Duration::from_nanos(m.mono_ns))); // ak-allow(test-wall-clock): the paused clock, no real time until 2027-03-25
        let (stored, _) = self.run_with(0, vec![steps], on_stored).await;
        at.into_iter().zip(stored).collect()
    }

    /// The same after `no_bus` failed tries to connect; also returns the lines for the log.
    async fn run_logged(&self, no_bus: u32, steps: Vec<Step>) -> (Vec<ManagerEvent>, Vec<String>) {
        self.run_with(no_bus, vec![steps], |_| {}).await
    }

    /// `connections`: the steps of each one, in order; each but the last ends with [`Step::End`].
    /// Calls `on_stored` at each stored event, with the time of one that waited.
    async fn run_with(
        &self,
        mut no_bus: u32,
        connections: Vec<Vec<Step>>,
        mut on_stored: impl FnMut(Option<MadeAt>),
    ) -> (Vec<ManagerEvent>, Vec<String>) {
        let (tx, rx) = watch::channel(false);
        let stop = Rc::new(tx);
        let start = tokio::time::Instant::now(); // ak-allow(test-wall-clock): only differences are read until 2027-03-25
        let mut scripts = connections.into_iter().map(|steps| Script {
            steps: steps.into(),
            health: self.health.clone(),
            names: self.names.clone(),
            lookups: self.lookups.clone(),
            fail: self.fail.clone(),
            slow: self.slow.clone(),
            stop: stop.clone(),
            start,
        });
        let open = || {
            let s = if no_bus == 0 { scripts.next() } else { None };
            no_bus = no_bus.saturating_sub(1);
            async move { s.ok_or_else(|| anyhow::anyhow!("no more connections")) }
        };
        let mut stored = Vec::new();
        let lines = Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = lines.clone();
        let log = Box::new(move |line| log.lock().unwrap().push(line));
        let emit = |e, at| {
            on_stored(at);
            stored.push(e);
        };
        run_with_log(open, || self.list.get(), emit, log, rx, Duration::ZERO).await;
        let lines = std::mem::take(&mut *lines.lock().unwrap());
        (stored, lines)
    }
}

fn device_state(iface: &str, new: u32, old: u32, reason: u32) -> ManagerEvent {
    ManagerEvent {
        iface: Some(iface.into()),
        role: Some(IfaceRole::Wifi),
        new_state: Some(new),
        old_state: Some(old),
        reason: Some(reason),
        ..ManagerEvent::new(ManagerSource::NetworkManager, ManagerChange::DeviceState)
    }
}

/// Passes on each envelope that the store wrote.
struct Written(mpsc::UnboundedSender<Arc<Envelope>>);

impl store::Sink for Written {
    fn written(&self, env: Arc<Envelope>) {
        let _ = self.0.send(env);
    }
}

/// Task 0426 Rejects: the recorded signal (new 30, old 100, reason 38) of the device of `wlo1`.
#[tokio::test]
async fn a_network_manager_state_change_of_wlo1_is_one_stored_event_with_its_three_codes() {
    let data = tempfile::tempdir().unwrap();
    let meta = serde_json::json!({"v": 1, "session": "s", "started": "2026-01-01T00:00:00Z", "host": "h", "version": "0", "config": {}});
    let (tx, mut written) = mpsc::unbounded_channel();
    let (handle, _) =
        store::open(data.path(), serde_json::from_value(meta).unwrap(), &Config::default().storage, Written(tx), Arc::new(|| false))
            .await
            .unwrap();
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)]);
    for ev in rig.run(vec![Step::Msg(nm_state(NM_PATH, 30, 100, 38))]).await {
        handle.send(Record::Event(EventKind::Manager(ev)));
    }
    let env = tokio::time::timeout(Duration::from_secs(10), written.recv()).await.unwrap().unwrap();
    assert_eq!(env.rec, Record::Event(EventKind::Manager(device_state("wlo1", 30, 100, 38))));
    let line = serde_json::to_string(&*env).unwrap();
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(
        (v["kind"].as_str(), v["source"].as_str(), v["change"].as_str()),
        (Some("manager"), Some("network_manager"), Some("device_state"))
    );
    assert_eq!((v["new_state"].as_u64(), v["old_state"].as_u64(), v["reason"].as_u64()), (Some(30), Some(100), Some(38)), "{line}");
    assert_eq!(v["iface"], "wlo1");
    // The text has no fraction when the time is at .000 ms, so test the instant, not the text.
    let ts = v["ts"].as_str().unwrap();
    let parsed: chrono::DateTime<chrono::Utc> = ts.parse().unwrap();
    assert!(ts.ends_with('Z') && parsed == env.ts && parsed.timestamp_subsec_nanos().is_multiple_of(1_000_000), "ms time: {ts}");
    for private in ["/org/freedesktop", "Devices", "ssid", "connection", "uuid", ":"] {
        assert!(!line.replace(ts, "").replace("\":", "").contains(private), "{private} in {line}");
    }
    assert!(tokio::time::timeout(Duration::from_millis(200), written.recv()).await.is_err(), "exactly one event");
}

#[tokio::test(start_paused = true)]
async fn no_bus_is_one_not_seen_for_each_source_and_a_new_try_each_pause() {
    let (tx, rx) = watch::channel(false);
    let tries = Cell::new(0);
    let open = || {
        tries.set(tries.get() + 1);
        if tries.get() == 4 {
            let _ = tx.send(true);
        }
        async { Err::<Script, _>(anyhow::anyhow!("no such file: /run/dbus/system_bus_socket")) }
    };
    let mut stored = Vec::new();
    let list = hot_add::IfaceList::default();
    run(open, || list.get(), |e, _| stored.push(e), rx, Duration::from_secs(60)).await;
    assert_eq!(tries.get(), 4, "a new try each pause; the run goes on");
    let want: Vec<_> = SOURCES.iter().map(|(s, _)| ManagerEvent::not_seen(*s, ManagerNotSeen::NoBus)).collect();
    assert_eq!(stored, want, "one entry for each source, not one each try; never a state");
}

/// NetworkManager and networkd absent, wpa_supplicant refused by the bus policy, iwd read.
#[tokio::test]
async fn sources_that_do_not_run_or_refuse_are_not_seen_once_and_iwd_is_still_read() {
    let mut rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    rig.health = HashMap::from([
        (ManagerSource::NetworkManager, Err(ManagerNotSeen::NotRunning)),
        (ManagerSource::Networkd, Err(ManagerNotSeen::NotRunning)),
        (ManagerSource::WpaSupplicant, Err(ManagerNotSeen::Permission)),
    ]);
    rig.names.borrow_mut().insert("/net/connman/iwd/0/4".into(), "wlo1".into());
    let stored = rig.run(vec![Step::Msg(iwd_state("/net/connman/iwd/0/4", "disconnected"))]).await;
    let station = ManagerEvent {
        iface: Some("wlo1".into()),
        role: Some(IfaceRole::Wifi),
        state: Some(ManagerState::Disconnected),
        ..ManagerEvent::new(ManagerSource::Iwd, ManagerChange::StationState)
    };
    let want = vec![
        ManagerEvent::not_seen(ManagerSource::NetworkManager, ManagerNotSeen::NotRunning),
        ManagerEvent::not_seen(ManagerSource::WpaSupplicant, ManagerNotSeen::Permission),
        ManagerEvent::not_seen(ManagerSource::Networkd, ManagerNotSeen::NotRunning),
        station,
    ];
    assert_eq!(stored, want);
}

/// Task 0534: the log gives the reason. Only wpa_supplicant and iwd name the part of the guide about
/// the group (it does not help with the others), and no line has a command or says to add the group.
#[tokio::test]
async fn a_refused_source_logs_the_reason_and_only_a_pointer_to_the_guide() {
    for (source, name, in_guide) in [
        (ManagerSource::WpaSupplicant, "wpa_supplicant", true),
        (ManagerSource::Iwd, "iwd", true),
        (ManagerSource::NetworkManager, "NetworkManager", false),
        (ManagerSource::Networkd, "systemd-networkd", false),
    ] {
        let mut rig = Rig::new(&[]);
        rig.health.insert(source, Err(ManagerNotSeen::Permission));
        let (_, lines) = rig.run_logged(0, vec![]).await;
        let [line] = &lines[..] else { panic!("{name}: want one line: {lines:?}") };
        assert!(line.starts_with(&format!("{name} not read: ")) && line.contains("refuses the user"), "{line}");
        assert_eq!(line.contains("the installation guide of linkwatch, part \"The group netdev\""), in_guide, "{line}");
        assert!(!["usermod", "sudo", "add "].iter().any(|w| line.contains(w)), "{line}");
    }
}

/// Task 0534, review r2 f1: one line for each streak, also when the refusal is not its first reason.
/// The session keeps one `not_seen` for each streak, with the first reason.
#[tokio::test]
async fn a_refusal_is_logged_once_in_each_streak_also_after_another_reason() {
    use ManagerNotSeen::{NotRunning, Other, Permission};
    type Answer = Result<(), ManagerNotSeen>;
    const IWD: ManagerSource = ManagerSource::Iwd;
    // Failed connections | the answer at the start | the answer at each later start of iwd | lines | `not_seen` marks
    let rows: [(u32, Answer, &[Answer], usize, usize); 7] = [
        (0, Err(NotRunning), &[Err(Permission)], 1, 1),
        (0, Err(Other), &[Err(Permission)], 1, 1),
        (1, Err(Permission), &[], 1, 1),
        (0, Err(Permission), &[Err(Permission), Err(NotRunning), Err(Permission)], 1, 1),
        (0, Err(Permission), &[Ok(()), Err(Permission)], 2, 2),
        (0, Err(NotRunning), &[Err(Other)], 0, 1),
        // The stop of iwd is a mark (`not_running`) too.
        (0, Ok(()), &[Ok(())], 0, 1),
    ];
    for (no_bus, first, later, want_lines, want_marks) in rows {
        let mut rig = Rig::new(&[]);
        rig.health.insert(IWD, first);
        let start =
            |answer| [Step::Msg(owner("net.connman.iwd", false)), Step::Health(IWD, answer), Step::Msg(owner("net.connman.iwd", true))];
        let (stored, lines) = rig.run_logged(no_bus, later.iter().flat_map(|a| start(*a)).collect()).await;
        let marks = stored.iter().filter(|e| e.source == IWD && e.change == ManagerChange::NotSeen).count();
        assert_eq!((lines.len(), marks), (want_lines, want_marks), "{no_bus} {first:?} {later:?}: {lines:?} {stored:?}");
    }
}

#[tokio::test]
async fn a_restart_of_network_manager_is_down_and_up_and_its_device_names_are_read_again() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi), ("wlo2", IfaceRole::Wifi)]);
    let nm = "org.freedesktop.NetworkManager";
    // After the restart the same path is another device.
    let steps = vec![
        Step::Msg(nm_state(NM_PATH, 100, 30, 0)),
        Step::Msg(nm_state(NM_PATH, 30, 100, 38)),
        Step::Msg(owner(nm, false)),
        Step::Rename(NM_PATH, "wlo2"),
        Step::Msg(owner(nm, true)),
        Step::Msg(nm_state(NM_PATH, 100, 30, 0)),
    ];
    let stored = rig.run(steps).await;
    let wlo2 = device_state("wlo2", 100, 30, 0);
    assert_eq!(stored.first(), Some(&device_state("wlo1", 100, 30, 0)));
    assert_eq!(stored.get(1), Some(&device_state("wlo1", 30, 100, 38)), "the name is kept between signals");
    let restart = &stored[2..];
    assert_eq!(
        restart,
        [
            ManagerEvent::new(ManagerSource::NetworkManager, ManagerChange::ServiceDown),
            ManagerEvent::not_seen(ManagerSource::NetworkManager, ManagerNotSeen::NotRunning),
            ManagerEvent::new(ManagerSource::NetworkManager, ManagerChange::ServiceUp),
            wlo2,
        ]
    );
    assert_eq!(rig.lookups.get(), 2, "one lookup before and one after the restart");
}

#[tokio::test]
async fn a_device_is_stored_once_it_is_a_path_of_the_run_and_another_interface_never() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    let other = "/org/freedesktop/NetworkManager/Devices/7";
    let docker = "/org/freedesktop/NetworkManager/Devices/9";
    rig.names.borrow_mut().extend([(other.to_string(), "wlx1".to_string()), (docker.to_string(), "docker0".to_string())]);
    let list = rig.list.clone();
    let steps = vec![Step::Msg(nm_state(other, 30, 20, 0)), Step::Msg(nm_state(docker, 100, 70, 0))];
    let first = rig.run(steps).await;
    assert_eq!(first, [], "not a path of the run: no event, and no interface name stored");
    list.add_new(vec![("wlx1".into(), IfaceRole::Wifi)]);
    let after = rig.run(vec![Step::Msg(nm_state(other, 100, 30, 0))]).await;
    assert_eq!(after, [device_state("wlx1", 100, 30, 0)], "hot add: the next signal of the added path");
}

#[tokio::test(start_paused = true)]
async fn a_signal_flood_is_bounded_and_the_rest_is_one_gap_with_its_count() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    let mut steps: Vec<Step> = (0..300).map(|i| Step::Msg(nm_state(NM_PATH, 30 + i % 2 * 70, 100 - i % 2 * 70, 38))).collect();
    steps.push(Step::Sleep(limits::WINDOW * 2));
    let stored = rig.run(steps).await;
    let states = stored.iter().filter(|e| e.change == ManagerChange::DeviceState).count();
    assert_eq!(states, limits::PER_WINDOW as usize);
    let gaps: Vec<_> = stored.iter().filter(|e| e.change == ManagerChange::Gap).collect();
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert_eq!((gaps[0].source, gaps[0].lost), (ManagerSource::NetworkManager, Some(300 - u64::from(limits::PER_WINDOW))));
}

/// Task 0677, D7: a refused association that comes with the disconnect is a second event, not a lost code; the
/// line has no path of the bus.
#[tokio::test]
async fn a_disconnect_and_a_refused_association_in_one_signal_are_two_events() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    rig.names.borrow_mut().insert(WPA_PATH.into(), "wlo1".into());
    let both = || Step::Msg(wpa(&[("DisconnectReason", -3), ("AssocStatusCode", 17)]));
    let stored = rig.run(vec![both()]).await;
    let ev = |change| ManagerEvent {
        iface: Some("wlo1".into()),
        role: Some(IfaceRole::Wifi),
        ..ManagerEvent::new(ManagerSource::WpaSupplicant, change)
    };
    let disconnect = ManagerEvent { disconnect_reason: Some(-3), ..ev(ManagerChange::Disconnect) };
    let refused = ManagerEvent { assoc_status: Some(17), ..ev(ManagerChange::ConnectStatus) };
    assert_eq!(stored, [disconnect, refused]);
    assert_eq!(rig.lookups.get(), 1, "one signal, one lookup");
    let text = serde_json::to_string(&stored).unwrap();
    assert!(!text.contains('/') && !text.contains("BSS"), "{text}");
    // Each lookup fails: both events are counted, each in its own share.
    rig.fail.set(2);
    let lost = || ManagerEvent::gap(ManagerSource::WpaSupplicant, 1);
    assert_eq!(rig.run(vec![both()]).await, [lost(), lost()]);
}

fn disconnects(stored: &[ManagerEvent]) -> usize {
    stored.iter().filter(|e| e.change == ManagerChange::Disconnect && e.disconnect_reason == Some(2)).count()
}

/// Task 0677 round 2 (f1): failed lookups for status codes stop no lookup of a disconnect.
#[tokio::test(start_paused = true)]
async fn failed_lookups_for_status_codes_do_not_lose_the_disconnect_after_them() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    rig.names.borrow_mut().insert(WPA_PATH.into(), "wlo1".into());
    rig.fail.set(limits::FAILED_LOOKUPS as usize);
    let mut steps: Vec<_> = (0..limits::FAILED_LOOKUPS + 1).map(|_| Step::Msg(wpa(&[("AuthStatusCode", 1)]))).collect();
    steps.push(Step::Msg(wpa(&[("DisconnectReason", 2)])));
    let stored = rig.run(steps).await;
    assert_eq!(disconnects(&stored), 1, "{stored:?}");
    assert_eq!(stored.last(), Some(&ManagerEvent::gap(ManagerSource::WpaSupplicant, 6)), "the codes are bounded and counted");
    assert_eq!(rig.lookups.get(), limits::FAILED_LOOKUPS as usize + 1);
}

/// Task 0677 round 2 (f1): the source has no name yet when a status code asks. The disconnect asks for itself.
#[tokio::test(start_paused = true)]
async fn an_answer_without_a_name_for_a_status_code_does_not_lose_the_disconnect_after_it() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    let steps = vec![Step::Msg(wpa(&[("AuthStatusCode", 1)])), Step::Rename(WPA_PATH, "wlo1"), Step::Msg(wpa(&[("DisconnectReason", 2)]))];
    let stored = rig.run(steps).await;
    assert_eq!((stored.len(), disconnects(&stored)), (1, 1), "{stored:?}");
}

/// Task 0677 round 2 (f1): a status code does not start the window of the disconnects. The two groups of 60 are in
/// two windows, counted from the first disconnect.
#[tokio::test(start_paused = true)]
async fn a_status_code_does_not_move_the_window_of_the_disconnects() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    rig.names.borrow_mut().insert(WPA_PATH.into(), "wlo1".into());
    let some = |n: u32| (0..n).map(|_| Step::Msg(wpa(&[("DisconnectReason", 2)])));
    let mut steps = vec![Step::Msg(wpa(&[("AuthStatusCode", 1)])), Step::Sleep(limits::WINDOW - Duration::from_secs(10))];
    steps.extend(some(1));
    steps.push(Step::Sleep(limits::WINDOW - Duration::from_secs(5)));
    steps.extend(some(limits::PER_WINDOW - 1));
    steps.push(Step::Sleep(Duration::from_secs(10)));
    steps.extend(some(limits::PER_WINDOW));
    let stored = rig.run(steps).await;
    assert_eq!(disconnects(&stored), 2 * limits::PER_WINDOW as usize);
    assert!(stored.iter().all(|e| e.change != ManagerChange::Gap), "nothing is lost");
}

/// Task 0677 round 2 (f3): each of the three values reaches the stored event, in its own field.
#[tokio::test]
async fn a_stored_connect_status_has_the_status_codes_and_the_roam_time() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    rig.names.borrow_mut().insert(WPA_PATH.into(), "wlo1".into());
    // `RoamTime` is a `u`, the codes are an `i`.
    let props = HashMap::from([
        ("AuthStatusCode", Variant::from(1_i32)),
        ("AssocStatusCode", Variant::from(17_i32)),
        ("RoamTime", Variant::from(84_u32)),
    ]);
    let body = ("fi.w1.wpa_supplicant1.Interface", props, Vec::<String>::new());
    let msg = Message::signal(WPA_PATH, "org.freedesktop.DBus.Properties", "PropertiesChanged").build(&body).unwrap();
    let want = ManagerEvent {
        iface: Some("wlo1".into()),
        role: Some(IfaceRole::Wifi),
        auth_status: Some(1),
        assoc_status: Some(17),
        roam_ms: Some(84),
        ..ManagerEvent::new(ManagerSource::WpaSupplicant, ManagerChange::ConnectStatus)
    };
    assert_eq!(rig.run(vec![Step::Msg(msg)]).await, [want]);
}

/// Task 0677 round 2 (f4): the bound of the status codes is for one window; the next one stores again.
#[tokio::test(start_paused = true)]
async fn the_bound_of_the_status_codes_starts_again_in_the_next_window() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    rig.names.borrow_mut().insert(WPA_PATH.into(), "wlo1".into());
    let flood = || (0..limits::CONNECT_PER_WINDOW + 7).map(|_| Step::Msg(wpa(&[("AssocStatusCode", 17)])));
    let stored = rig.run(flood().chain([Step::Sleep(limits::WINDOW)]).chain(flood()).collect()).await;
    let codes = stored.iter().filter(|e| e.change == ManagerChange::ConnectStatus).count();
    assert_eq!(codes, 2 * limits::CONNECT_PER_WINDOW as usize);
    let gaps: Vec<_> = stored.iter().filter(|e| e.change == ManagerChange::Gap).collect();
    assert_eq!(gaps, [&ManagerEvent::gap(ManagerSource::WpaSupplicant, 7); 2]);
}

/// Task 0677, I4: each property comes alone, in a loop of refused connections. The status codes have their own
/// bound, so each disconnect reason has the place that it had before; the rest is counted.
#[tokio::test(start_paused = true)]
async fn a_loop_of_refused_connections_is_bounded_and_takes_no_place_of_a_disconnect() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    rig.names.borrow_mut().insert(WPA_PATH.into(), "wlo1".into());
    let alone = |code| Step::Msg(wpa(&[code]));
    let round = |_| [alone(("AuthStatusCode", 1)), alone(("AssocStatusCode", 17)), alone(("DisconnectReason", 2))];
    let stored = rig.run((0..100).flat_map(round).collect()).await;
    let count = |change| stored.iter().filter(|e| e.change == change).count();
    assert_eq!(count(ManagerChange::Disconnect), limits::PER_WINDOW as usize);
    assert_eq!(count(ManagerChange::ConnectStatus), limits::CONNECT_PER_WINDOW as usize);
    let mut lost: Vec<_> = stored.iter().filter_map(|e| e.lost).collect();
    lost.sort_unstable();
    let rest = |events: u32, bound: u32| u64::from(events - bound);
    assert_eq!(lost, [rest(100, limits::PER_WINDOW), rest(200, limits::CONNECT_PER_WINDOW)], "one `gap` for each bound");
}

/// The time of the one disconnect in `stored`.
fn disconnect_at(stored: &[(Duration, ManagerEvent)]) -> Option<Duration> {
    stored.iter().find(|(_, e)| e.change == ManagerChange::Disconnect).map(|(at, _)| *at)
}

/// A status code whose lookup takes 2 s and then fails or works, and a disconnect 100 ms after it. The store gives the
/// time at the write, so the disconnect must be written at its signal. Tolerance: 1 ms, the step of the clock.
async fn check_disconnect_during_a_lookup(lookup_fails: bool) {
    let (signal, call) = (Duration::from_millis(100), managers::limits::CALL);
    let rig = Rig::wpa();
    rig.fail.set(lookup_fails.into());
    rig.slow.borrow_mut().push_back(call);
    let steps = vec![
        Step::Msg(wpa(&[("AssocStatusCode", 17)])),
        Step::Sleep(signal),
        Step::Msg(wpa(&[("DisconnectReason", 2)])),
        Step::Sleep(call),
    ];
    let stored = rig.run_timed(steps).await;
    let at = disconnect_at(&stored).unwrap_or_else(|| panic!("no disconnect in {stored:?}"));
    assert!(at >= signal && at - signal <= Duration::from_millis(1), "{at:?}");
    let status = stored.iter().filter(|(_, e)| e.assoc_status == Some(17)).count();
    let lost: u64 = stored.iter().filter_map(|(_, e)| e.lost).sum();
    assert_eq!((status, lost), if lookup_fails { (0, 1) } else { (1, 0) }, "the code is stored, or counted: {stored:?}");
}

/// Task 0677 round 3 (f1 a).
#[tokio::test(start_paused = true)]
async fn a_lookup_of_a_status_code_that_hangs_does_not_delay_a_disconnect() {
    check_disconnect_during_a_lookup(true).await;
}

/// Task 0677 round 3 (f1 b).
#[tokio::test(start_paused = true)]
async fn a_slow_lookup_of_a_status_code_does_not_delay_a_disconnect() {
    check_disconnect_during_a_lookup(false).await;
}

/// Task 0677 round 3: the stop request counts the status codes that still wait for a name. The bound of the
/// waiting list has its own test (`waiting_tests`).
#[tokio::test(start_paused = true)]
async fn status_codes_that_wait_for_a_name_at_the_stop_request_are_counted() {
    let rig = Rig::wpa();
    rig.slow.borrow_mut().push_back(managers::limits::CALL);
    let total = limits::CONNECT_PER_WINDOW + 7;
    let stored = rig.run((0..total).map(|_| Step::Msg(wpa(&[("AssocStatusCode", 17)]))).collect()).await;
    assert_eq!(stored, [ManagerEvent::gap(ManagerSource::WpaSupplicant, total.into())]);
}

/// Task 0677 round 3 (f2): slow lookups of status codes, over `LOOKUP_TIME` together, take no lookup time of a disconnect.
#[tokio::test(start_paused = true)]
async fn the_lookup_time_of_status_codes_does_not_count_for_a_disconnect() {
    let rig = Rig::wpa();
    let call = Duration::from_millis(1900);
    let devices = 11;
    assert!(call * devices > limits::LOOKUP_TIME);
    let mut steps = Vec::new();
    for i in 0..devices {
        rig.slow.borrow_mut().push_back(call);
        steps.extend([Step::Msg(wpa_at(&format!("/device/{i}"), &[("AuthStatusCode", 1)])), Step::Sleep(call * 2)]);
    }
    steps.push(Step::Msg(wpa(&[("DisconnectReason", 2)])));
    let stored = rig.run(steps).await;
    assert_eq!(rig.lookups.get(), devices as usize + 1);
    assert_eq!(disconnects(&stored), 1, "{stored:?}");
}

/// Task 0677 round 3 (f3): a new wpa_supplicant can give the path to another interface. A kept name, and a lookup
/// that runs during the restart, are not used for its status codes.
#[tokio::test(start_paused = true)]
async fn an_owner_change_forgets_the_names_for_the_status_codes() {
    const WPA: &str = "fi.w1.wpa_supplicant1";
    let code = |c| Step::Msg(wpa(&[("AssocStatusCode", c)]));
    for lookup_runs in [false, true] {
        let rig = Rig::new(&[("wlo1", IfaceRole::Wifi), ("wlx1", IfaceRole::Wifi)]);
        rig.names.borrow_mut().insert(WPA_PATH.into(), "wlo1".into());
        if lookup_runs {
            rig.slow.borrow_mut().push_back(managers::limits::CALL);
        }
        let restart = [Step::Msg(owner(WPA, true)), Step::Rename(WPA_PATH, "wlx1")];
        let stored = rig.run([code(17)].into_iter().chain(restart).chain([code(18)]).collect()).await;
        let codes: Vec<_> = stored.iter().filter_map(|e| Some((e.iface.as_deref()?, e.assoc_status?))).collect();
        let lost: u64 = stored.iter().filter_map(|e| e.lost).sum();
        let want = if lookup_runs { (vec![("wlx1", 18)], 1) } else { (vec![("wlo1", 17), ("wlx1", 18)], 0) };
        assert_eq!((codes, lost), want, "lookup runs: {lookup_runs}");
    }
}

/// Task 0677 round 3 (f3): a new wpa_supplicant gets its own tries.
#[tokio::test(start_paused = true)]
async fn an_owner_change_forgets_the_failed_lookups_of_the_status_codes() {
    let rig = Rig::wpa();
    rig.fail.set(limits::FAILED_LOOKUPS as usize);
    let code = || Step::Msg(wpa(&[("AssocStatusCode", 17)]));
    let failed = (0..limits::FAILED_LOOKUPS).map(|_| code());
    let stored = rig.run(failed.chain([Step::Msg(owner("fi.w1.wpa_supplicant1", true)), code()]).collect()).await;
    assert_eq!(stored.iter().filter(|e| e.assoc_status == Some(17)).count(), 1, "{stored:?}");
}

fn gap(lost: u64) -> ManagerEvent {
    ManagerEvent::gap(ManagerSource::NetworkManager, lost)
}

/// Task 0426 round 2 (f1): the disconnect of wlo1 is lost when the name lookup fails; the session says so.
#[tokio::test]
async fn a_failed_device_name_lookup_is_one_gap_with_its_count_not_nothing() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    rig.fail.set(1);
    let stored = rig.run(vec![Step::Msg(nm_state(NM_PATH, 30, 100, 38))]).await;
    assert_eq!(stored, [gap(1)]);
}

/// Task 0598: a signal is lost when the bus does not say who sent it; the session says so, in the
/// one count of its source.
#[tokio::test]
async fn a_signal_of_a_sender_that_is_not_known_is_in_the_lost_count() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    rig.fail.set(1);
    let stored = rig.run(vec![Step::Lost, Step::Msg(nm_state(NM_PATH, 30, 100, 38)), Step::Lost]).await;
    assert_eq!(stored, [gap(3)]);
}

/// Task 0426 round 2 (f3): the lost count of the open window is written at the stop request.
#[tokio::test]
async fn the_stop_request_writes_the_lost_count_of_the_open_window_as_one_gap() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    let total = limits::PER_WINDOW as usize + 40;
    let stored = rig.run((0..total).map(|i| Step::Msg(nm_state(NM_PATH, 30 + i as u32 % 2 * 70, 100, 38))).collect()).await;
    assert_eq!(stored.iter().filter(|e| e.change == ManagerChange::DeviceState).count(), limits::PER_WINDOW as usize);
    assert_eq!(stored.last(), Some(&gap(40)));
    assert_eq!(stored.iter().filter(|e| e.change == ManagerChange::Gap).count(), 1);
}

/// A stop with nothing lost gives no `gap`; a lookup that failed once and then works gives no second gap.
#[tokio::test]
async fn a_lookup_that_works_again_is_stored_and_a_stop_without_loss_has_no_gap() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    let ok = rig.run(vec![Step::Msg(nm_state(NM_PATH, 30, 100, 38))]).await;
    assert_eq!(ok, [device_state("wlo1", 30, 100, 38)], "no gap line at count 0");
    rig.fail.set(1);
    let two = vec![Step::Msg(nm_state(NM_PATH, 30, 100, 38)), Step::Msg(nm_state(NM_PATH, 100, 30, 0))];
    let stored = rig.run(two).await;
    // The error is not kept, so the next signal asks again and is stored; the loss stays one.
    assert_eq!(stored, [device_state("wlo1", 100, 30, 0), gap(1)]);
}

/// Rate-limit loss and lookup loss of one window are one count.
#[tokio::test]
async fn rate_loss_and_lookup_loss_in_one_window_are_one_gap_with_one_count() {
    let rig = Rig::new(&[("wlo1", IfaceRole::Wifi)]);
    rig.fail.set(1);
    let total = limits::PER_WINDOW as usize + 10;
    let stored = rig.run((0..total).map(|i| Step::Msg(nm_state(NM_PATH, 30 + i as u32 % 2 * 70, 100, 38))).collect()).await;
    let gaps: Vec<_> = stored.iter().filter(|e| e.change == ManagerChange::Gap).collect();
    assert_eq!(gaps, [&gap(10)], "1 lookup + 9 over the bound");
}

#[tokio::test(start_paused = true)]
async fn a_connection_that_ends_is_a_gap_for_each_source_and_a_new_connection() {
    let (tx, rx) = watch::channel(false);
    let stop = Rc::new(tx);
    let opens = Cell::new(0);
    let open = || {
        opens.set(opens.get() + 1);
        let steps = if opens.get() == 1 { vec![Step::End] } else { Vec::new() };
        let s = Script {
            steps: steps.into(),
            health: HashMap::new(),
            names: Rc::default(),
            lookups: Rc::default(),
            fail: Rc::default(),
            slow: Rc::default(),
            stop: stop.clone(),
            start: tokio::time::Instant::now(), // ak-allow(test-wall-clock): only differences are read until 2027-03-25
        };
        async { Ok(s) }
    };
    let mut stored = Vec::new();
    let list = hot_add::IfaceList::default();
    run(open, || list.get(), |e, _| stored.push(e), rx, Duration::from_secs(60)).await;
    assert_eq!(opens.get(), 2);
    let want: Vec<_> = SOURCES.iter().map(|(s, _)| ManagerEvent::new(*s, ManagerChange::Gap)).collect();
    assert_eq!(stored, want);
}

/// A bus call that hangs does not hold the stop (the 10 s close bound).
#[tokio::test(start_paused = true)]
async fn the_stop_request_ends_a_bus_call_that_hangs() {
    /// Every call hangs; the first one asks for the stop.
    struct Hangs(watch::Sender<bool>);
    impl Bus for Hangs {
        async fn next(&mut self) -> Option<anyhow::Result<Received>> {
            std::future::pending().await
        }
        async fn health(&self, _: ManagerSource) -> Result<(), ManagerNotSeen> {
            let _ = self.0.send(true);
            std::future::pending().await
        }
        fn device_name(&self, _: ManagerSource, _: &str) -> impl Future<Output = anyhow::Result<Option<String>>> + use<> {
            std::future::pending()
        }
    }
    let (tx, rx) = watch::channel(false);
    let list = hot_add::IfaceList::default();
    let mut bus = Some(Hangs(tx));
    let open = || {
        let b = bus.take();
        async move { b.ok_or_else(|| anyhow::anyhow!("one connection only")) }
    };
    // The paused clock moves on only when every task waits: a run that does not end fails here.
    tokio::time::timeout(Duration::from_secs(10), run(open, || list.get(), |_, _| {}, rx, Duration::from_secs(60))).await.unwrap();
}
