//! The open run of a path against the report (tasks 0379, 0393, 0402).

use super::*;

type T = chrono::DateTime<chrono::Utc>;

fn t(s: i64) -> T {
    chrono::DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
}

/// One path of the unit tests: its live state and the open run memory. No classifier: the
/// run starts at the start of the debounced bad state ([`run_start`]).
struct P {
    il: IfaceLive,
    mem: RunMemory,
}

fn tick(p: &mut P, v: Option<LiveVerdict>, events: &VecDeque<Envelope>, at: T) {
    step(&mut p.il, &mut p.mem, None, v, events, &Classify::default(), at);
}

/// One path: its role, debounced state, link and own load.
#[derive(Clone, Copy)]
struct Path {
    role: IfaceRole,
    state: PathState,
    present: bool,
    carrier: bool,
    own: bool,
    /// The path had carrier earlier in the run (60 s before the bad state).
    had_link: bool,
}

fn live(name: &str, p: &Path, since: T) -> P {
    let link = LinkState { present: p.present, up: p.present, carrier: p.carrier, ..LinkState::default() };
    let s = Sample {
        v6: Default::default(),
        iface: name.into(),
        role: p.role,
        link,
        gw: None,
        isp: None,
        net: MultiResult { ok: 0, of: 3, rtt_ms: None },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state: p.state,
        speedtest_active: p.own,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: None,
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    };
    let il = IfaceLive {
        name: name.into(),
        role: Some(p.role),
        state: Some(p.state),
        state_since: Some(since),
        last: Some(s),
        ..Default::default()
    };
    let mem = RunMemory { carrier_seen: p.had_link.then(|| since - chrono::TimeDelta::seconds(60)), ..RunMemory::default() };
    P { il, mem }
}

fn reset_at(iface: &str, at: T) -> Envelope {
    let kind = EventKind::HostAlert {
        alert: HostAlertKind::DriverReset,
        detail: format!("{iface}: interface gone"),
        iface: Some(iface.into()),
        cause: Some(HostAlertCause::Gone),
    };
    Envelope { v: 1, run: "r".into(), seq: 1, ts: at, mono_ns: 0, rec: Record::Event(kind) }
}

const WIFI_BAD: Path = Path { role: IfaceRole::Wifi, state: PathState::WanDown, present: true, carrier: true, own: false, had_link: true };

#[test]
fn the_origin_of_an_open_run_follows_what_the_tick_knows() {
    use RunOrigin::*;
    let unplugged =
        Path { role: IfaceRole::Ethernet, state: PathState::LinkDown, present: true, carrier: false, own: false, had_link: false };
    let usb_gone = Path { state: PathState::LinkDown, present: false, carrier: false, ..WIFI_BAD };
    let assoc_lost = Path { state: PathState::LinkDown, carrier: false, ..WIFI_BAD };
    let ok = Path { state: PathState::Ok, ..WIFI_BAD };
    let wifi = LiveVerdict::new(Verdict::WifiProblem, false);
    let single = LiveVerdict::new(Verdict::SinglePath, true);
    let all_ok = LiveVerdict::new(Verdict::AllOk, false);
    let stalled = LiveVerdict { host_stalled: true, ..wifi };
    // (case, path, live verdict, a driver reset 2 s before the bad state, want)
    let rows = [
        ("cable never plugged, verdict all_ok", unplugged, Some(all_ok), false, Some(NotInVerdict)),
        ("cable never plugged, other path fails", unplugged, Some(wifi), false, Some(NotInVerdict)),
        ("Wi-Fi outage, verdict names a layer", WIFI_BAD, Some(wifi), false, Some(Network)),
        ("Wi-Fi alone, single_path", WIFI_BAD, Some(single), false, Some(Network)),
        ("our speed test on the path", Path { own: true, ..WIFI_BAD }, Some(single), false, Some(OwnLoad)),
        ("host stall mark", WIFI_BAD, Some(stalled), false, Some(Observer)),
        ("USB Wi-Fi gone, with its reset alert", usb_gone, Some(wifi), true, Some(Observer)),
        ("Wi-Fi adapter absent since the start", Path { had_link: false, ..usb_gone }, Some(wifi), false, Some(NotInVerdict)),
        ("wired adapter absent since the start", Path { present: false, ..unplugged }, Some(all_ok), false, Some(NotInVerdict)),
        ("link_down after a driver reset", assoc_lost, Some(wifi), true, Some(Observer)),
        ("Wi-Fi lost association, no reset", assoc_lost, Some(wifi), false, Some(Network)),
        ("path fine", ok, Some(wifi), false, None),
    ];
    for (case, p, v, reset, want) in rows {
        let mut path = live("p0", &p, t(100));
        let events: VecDeque<_> = reset.then(|| reset_at("p0", t(98))).into_iter().collect();
        tick(&mut path, v, &events, t(100));
        assert_eq!(path.il.open_run.map(|r| r.origin), want, "{case}");
    }
}

#[test]
fn a_wired_path_takes_part_only_for_a_short_time_after_it_lost_carrier() {
    let plugged = Path { role: IfaceRole::Ethernet, state: PathState::LinkDown, present: true, carrier: true, own: false, had_link: true };
    let mut path = live("eth0", &plugged, t(100));
    let v = Some(LiveVerdict::new(Verdict::WiredProblem, false));
    tick(&mut path, v, &VecDeque::new(), t(100));
    path.il.last.as_mut().unwrap().link.carrier = false;
    tick(&mut path, v, &VecDeque::new(), t(101));
    assert_eq!(path.il.open_run.map(|r| r.origin), Some(RunOrigin::Network), "just unplugged: in the verdict");
    tick(&mut path, v, &VecDeque::new(), t(100 + classify::limits::WIRED_LINK_LOSS_WINDOW_S + 5));
    assert_eq!(path.il.open_run.map(|r| r.origin), Some(RunOrigin::NotInVerdict), "unplugged for long: out of the verdict");
}

/// A pulled USB Ethernet adapter is the host's fault while the path takes part; later it is
/// only a path that takes no part (task 0393 f4).
#[test]
fn a_pulled_wired_adapter_leaves_the_observer_with_the_verdict() {
    let gone = Path { role: IfaceRole::Ethernet, state: PathState::LinkDown, present: false, carrier: false, own: false, had_link: false };
    let mut path = live("eth0", &gone, t(100));
    path.mem.carrier_seen = Some(t(99));
    let v = Some(LiveVerdict::new(Verdict::WiredProblem, false));
    let events: VecDeque<_> = [reset_at("eth0", t(100))].into();
    tick(&mut path, v, &events, t(100));
    assert_eq!(path.il.open_run.map(|r| r.origin), Some(RunOrigin::Observer));
    tick(&mut path, v, &events, t(100 + classify::limits::WIRED_LINK_LOSS_WINDOW_S + 5));
    assert_eq!(path.il.open_run.map(|r| r.origin), Some(RunOrigin::NotInVerdict));
}

/// The live event list is short: a long run keeps the reset of its start.
#[test]
fn a_run_keeps_its_reset_after_the_event_list_drops_it() {
    let mut path = live("wlo1", &WIFI_BAD, t(100));
    let v = Some(LiveVerdict::new(Verdict::WifiProblem, false));
    tick(&mut path, v, &[reset_at("wlo1", t(99))].into(), t(100));
    tick(&mut path, v, &VecDeque::new(), t(101));
    assert_eq!(path.il.open_run.map(|r| r.origin), Some(RunOrigin::Observer));
}

/// What one tick of the path measures.
#[derive(Clone, Copy, PartialEq)]
enum Net {
    Ok,
    /// The router answers, the internet does not.
    Wan,
    /// As `Wan`, while our speed test loads the path.
    OwnWan,
    /// Neither answers.
    Lan,
    /// The interface is gone.
    Gone,
    /// The interface is there without carrier (cable out).
    Unplugged,
}

fn measured(role: IfaceRole, net: Net, at: T) -> Sample {
    let up = net != Net::Gone;
    let carrier = up && net != Net::Unplugged;
    let addr = carrier.then(|| Ipv4Addr::new(192, 0, 2, 1));
    let link = LinkState { present: up, up, carrier, ipv4: addr, gateway: addr, ..LinkState::default() };
    let gw = carrier.then(|| if net == Net::Lan { ProbeResult::fail("timeout") } else { ProbeResult::ok(2.0) });
    let ok = if net == Net::Ok { 3 } else { 0 };
    Sample {
        v6: Default::default(),
        iface: if role == IfaceRole::Wifi { "wlo1" } else { "eth0" }.into(),
        role,
        link,
        gw,
        isp: None,
        net: MultiResult { ok, of: 3, rtt_ms: (ok > 0).then_some(15.0) },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state: PathState::Unknown,
        speedtest_active: net == Net::OwnWan,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: Some(at),
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    }
}

/// One session of one path through the live classifier, the open run and the report.
struct Session {
    /// The open run after each tick.
    runs: Vec<Option<OpenRun>>,
    episodes: Vec<analyze::Episode>,
    merge_gap_s: i64,
}

/// Runs one path of `role` through the phases `(net, ticks)` with a tick of `probe_ms`, and a
/// driver reset before the sample of each tick in `resets`.
fn session(role: IfaceRole, probe_ms: u64, phases: &[(Net, i64)], resets: &[(i64, HostAlertCause)]) -> Session {
    let mut cfg = Classify::default();
    cfg.resolve(probe_ms);
    let opts = analyze::Opts {
        tick_s: cfg.tick_s,
        merge_gap_s: cfg.merge_gap_s,
        debounce_ticks: cfg.debounce_ticks,
        window_ticks: cfg.window_ticks,
        ..analyze::Opts::default()
    };
    let mut report = analyze::Analyzer::new(opts);
    let mut classifier = PathClassifier::new(cfg.clone(), t(0));
    let name = measured(role, Net::Ok, t(0)).iface;
    let mut il = IfaceLive { name: name.clone(), ..Default::default() };
    let mut mem = RunMemory::default();
    let mut events = VecDeque::new();
    let mut runs = Vec::new();
    let v = Some(LiveVerdict::new(Verdict::SinglePath, true));
    let nets = phases.iter().flat_map(|&(net, n)| (0..n).map(move |_| net));
    for (i, net) in (0i64..).zip(nets) {
        let at = t(i * probe_ms as i64 / 1000);
        let envelope = |ts, rec| Envelope { v: 1, run: "r".into(), seq: 1, ts, mono_ns: i as u64 * probe_ms * 1_000_000, rec };
        for &(_, cause) in resets.iter().filter(|r| r.0 == i) {
            let ev = EventKind::HostAlert {
                alert: HostAlertKind::DriverReset,
                detail: name.clone(),
                iface: Some(name.clone()),
                cause: Some(cause),
            };
            // The alert is sent a few ms after the time of its tick.
            let env = envelope(at + chrono::TimeDelta::milliseconds(3), Record::Event(ev));
            report.push(&env);
            events.push_back(env);
        }
        let mut s = measured(role, net, at);
        s.state = classifier.feed(&s, false, at).0;
        report.push(&envelope(at, Record::Sample(s.clone())));
        (il.state, il.state_since, il.last) = (Some(classifier.state()), Some(classifier.since()), Some(s));
        step(&mut il, &mut mem, classifier.outage_run(), v, &events, &cfg, at);
        runs.push(il.open_run);
    }
    Session { runs, episodes: report.report(&[]).episodes, merge_gap_s: cfg.merge_gap_s }
}

/// One Wi-Fi session ([`session`]): the open run after the last tick and the last report
/// episode.
fn live_and_report(probe_ms: u64, phases: &[(Net, i64)], resets: &[(i64, HostAlertCause)]) -> (OpenRun, analyze::Episode) {
    let mut s = session(IfaceRole::Wifi, probe_ms, phases, resets);
    let live = s.runs.pop().flatten().expect("the path is still bad");
    (live, s.episodes.pop().expect("an episode"))
}

/// Whether the live run and the last report episode blame the observer ([`live_and_report`]).
fn observer_live_and_report(probe_ms: u64, phases: &[(Net, i64)], resets: &[(i64, HostAlertCause)]) -> (bool, bool) {
    let (live, episode) = live_and_report(probe_ms, phases, resets);
    (live.origin == RunOrigin::Observer, episode.finding.attribution.is_observer())
}

/// The live open run starts where the report episode of the same ticks starts: at its first
/// bad tick, not when the debounced state turns bad (task 0402, arch review 14 f2); also past the
/// recovery after a driver reset, where the origin turns from observer to network (task 0505).
#[test]
fn the_live_run_starts_where_the_report_episode_starts() {
    use Net::{Gone as Absent, Lan, Ok as Up, Wan};
    // (case, probe ms, phases, resets at ticks, start tick of the run and the episode)
    type Row = (&'static str, u64, &'static [(Net, i64)], &'static [(i64, HostAlertCause)], i64);
    let rows: [Row; 9] = [
        ("wan_down from t0, debounce 3", 1000, &[(Up, 10), (Wan, 20)], &[], 10),
        ("bad from the first tick", 1000, &[(Wan, 20)], &[], 0),
        ("a run shorter than the debounce, then a real run", 1000, &[(Up, 10), (Wan, 2), (Up, 10), (Wan, 20)], &[], 22),
        ("a blip inside the merge gap joins the run", 1000, &[(Up, 10), (Wan, 2), (Up, 3), (Wan, 20)], &[], 10),
        ("link lost and back inside one run", 1000, &[(Up, 10), (Wan, 5), (Absent, 3), (Lan, 10)], &[], 10),
        ("a short return inside one outage", 1000, &[(Up, 10), (Wan, 50), (Up, 4), (Wan, 10)], &[], 10),
        ("a driver reset near the run start", 1000, &[(Up, 10), (Absent, 20)], &[(10, HostAlertCause::Gone)], 10),
        ("an outage of 1800 s after a reset", 1000, &[(Up, 10), (Wan, 1800)], &[(10, HostAlertCause::IndexChange)], 10),
        // Past the 60 s bound at 5 s ticks (task 0505 r1 f2): tick 4 is t20.
        ("5 s ticks, 65 s after a reset", 5000, &[(Up, 4), (Wan, 13)], &[(5, HostAlertCause::IndexChange)], 20),
    ];
    let wrong: Vec<_> = rows
        .into_iter()
        .filter_map(|(case, probe_ms, phases, resets, start)| {
            let (live, episode) = live_and_report(probe_ms, phases, resets);
            let got = (live.since, episode.start);
            (got != (t(start), t(start))).then_some((case, got))
        })
        .collect();
    assert!(wrong.is_empty(), "(case, (live since, report start)): {wrong:#?}");
}

/// A host stall inside a run that began with a driver reset (task 0505, review r1 f1). The run is
/// the observer's while the reset explains it and while the stall lasts. When both are over it
/// is the network's, and it starts at the run start, as the report episode: with the reset the
/// run outlived (`reset_outlived`) its start is kept, so the stall ticks lie inside the run.
/// Control: the same ticks with no reset start the network run when the stall ends.
#[test]
fn a_host_stall_after_a_reset_does_not_move_the_start_of_the_network_run() {
    let wifi = LiveVerdict::new(Verdict::WifiProblem, false);
    let stalled = LiveVerdict { host_stalled: true, ..wifi };
    // (case, a driver reset at t10, the run after the stall: origin and since)
    for (case, reset, want_since) in [("reset at the run start", true, t(10)), ("control: no reset", false, t(91))] {
        let mut path = live("p0", &WIFI_BAD, t(10));
        let events: VecDeque<_> = reset.then(|| reset_at("p0", t(10))).into_iter().collect();
        let mut origins = Vec::new();
        for s in 10..=100 {
            let v = if (65..=90).contains(&s) { stalled } else { wifi };
            tick(&mut path, Some(v), &events, t(s));
            origins.push((s, path.il.open_run.map(|r| r.origin)));
        }
        let at_90 = origins.iter().find(|(s, _)| *s == 90).map(|x| x.1);
        assert_eq!(at_90, Some(Some(RunOrigin::Observer)), "{case}: the stall is the observer's");
        let run = path.il.open_run.expect("the path is still bad");
        assert_eq!((run.origin, run.since), (RunOrigin::Network, want_since), "{case}");
    }
}

/// The observer is never blamed on the network (task 0379): a run that starts in our own
/// speed test, or after a few bad ticks before it (r3 f1), shows the first bad tick after it; a
/// test inside an open run is our own load from its first tick, and the network run after it
/// starts when the test ends. The report
/// episode starts at its first bad tick (task 0402 r2 f2). A run whose episode the report has
/// closed is over: a cable pulled later starts a new run at its debounced start, and a USB
/// adapter pulled then is the host (r2 f1).
#[test]
fn a_new_run_starts_after_our_own_test_and_after_a_closed_episode() {
    use IfaceRole::{Ethernet, Wifi};
    use Net::{Gone as Absent, Ok as Up, OwnWan, Unplugged, Wan};
    use RunOrigin::{Network, Observer, OwnLoad};
    // (case, role, phases, resets at ticks, (tick, since, origin) of the open run, report start)
    type Row = (&'static str, IfaceRole, &'static [(Net, i64)], &'static [(i64, HostAlertCause)], &'static [(usize, i64, RunOrigin)], i64);
    let rows: [Row; 5] = [
        ("our speed test, then the outage goes on", Wifi, &[(Up, 10), (OwnWan, 30), (Wan, 10)], &[], &[(49, 40, Network)], 10),
        (
            "2 counted ticks, our speed test, then the outage",
            Wifi,
            &[(Up, 10), (Wan, 2), (OwnWan, 30), (Wan, 10)],
            &[],
            &[(51, 42, Network)],
            10,
        ),
        (
            "our speed test inside an open run",
            Wifi,
            &[(Up, 10), (Wan, 5), (OwnWan, 20), (Wan, 10)],
            &[],
            &[(14, 10, Network), (20, 15, OwnLoad), (44, 35, Network)],
            10,
        ),
        (
            "wired: cable out after a closed episode",
            Ethernet,
            &[(Up, 10), (Wan, 3), (Up, 3), (Unplugged, 10)],
            &[],
            &[(25, 18, Network)],
            10,
        ),
        (
            "wired: USB adapter pulled after a closed episode",
            Ethernet,
            &[(Up, 10), (Wan, 3), (Up, 3), (Absent, 10)],
            &[(16, HostAlertCause::Gone)],
            &[(25, 18, Observer)],
            10,
        ),
    ];
    let wrong: Vec<_> = rows
        .into_iter()
        .filter_map(|(case, role, phases, resets, want, start)| {
            let s = session(role, 1000, phases, resets);
            let got: Vec<_> = want.iter().map(|&(i, ..)| s.runs[i].map(|r| (i, r.since, r.origin))).collect();
            let want: Vec<_> = want.iter().map(|&(i, since, origin)| Some((i, t(since), origin))).collect();
            let report = s.episodes.first().map(|e| e.start);
            (got != want || report != Some(t(start))).then_some((case, got, report))
        })
        .collect();
    assert!(wrong.is_empty(), "(case, (tick, since, origin), report start): {wrong:#?}");
}

/// The open run ends where the report closes the episode: a short return inside the merge gap
/// keeps it open with its start, and it ends at the first tick more than the merge gap after
/// the last bad tick (task 0402 r2 f3).
#[test]
fn the_live_run_ends_where_the_report_closes_the_episode() {
    use Net::{Ok as Up, Wan};
    let s = session(IfaceRole::Wifi, 1000, &[(Up, 10), (Wan, 50), (Up, 4), (Wan, 10), (Up, 10)], &[]);
    let [episode] = &s.episodes[..] else { panic!("one episode: {:?}", s.episodes.len()) };
    let last_bad = (episode.end - t(0)).num_seconds() - 1;
    let open: Vec<_> = (0i64..).zip(&s.runs).filter_map(|(i, r)| r.map(|r| (i, r.since))).collect();
    let want: Vec<_> = (12..=last_bad + s.merge_gap_s).map(|i| (i, t(10))).collect();
    assert_eq!((episode.start, last_bad), (t(10), 73));
    assert_eq!(open, want, "one open run from t12 (debounced) to the close of the episode, since t10");
}

/// With a debounce longer than the merge gap, the outage run can end while the debounced
/// state is still bad. The open run keeps its start and reset, so its origin does not change
/// when the live event list has dropped the reset (task 0402 r2 f4).
#[test]
fn a_run_keeps_its_reset_when_its_outage_run_ends_under_a_bad_state() {
    let mut path = live("wlo1", &WIFI_BAD, t(109));
    let v = Some(LiveVerdict::new(Verdict::WifiProblem, false));
    let cfg = Classify::default();
    let run = OutageRun { start: t(100), first_counted: Some(t(100)), last_bad: t(109) };
    step(&mut path.il, &mut path.mem, Some(run), v, &[reset_at("wlo1", t(99))].into(), &cfg, t(109));
    let observer = Some(OpenRun { since: t(100), origin: RunOrigin::Observer });
    assert_eq!(path.il.open_run, observer);
    step(&mut path.il, &mut path.mem, None, v, &VecDeque::new(), &cfg, t(120));
    assert_eq!(path.il.open_run, observer, "the outage run ended, the debounced state is still bad");
}

/// The live open run and the report blame a driver reset for the same runs: one near the start,
/// and only while the run is not longer than the recovery after it (60 s, task 0502).
#[test]
fn the_live_origin_of_a_driver_reset_is_the_origin_of_the_report() {
    use HostAlertCause::{Gone, IndexChange};
    use Net::{Gone as Absent, Lan, Ok as Up, Wan};
    // (case, probe ms, phases, resets at ticks, the observer is to blame)
    type Row = (&'static str, u64, &'static [(Net, i64)], &'static [(i64, HostAlertCause)], bool);
    let rows: [Row; 18] = [
        ("gone 3 s into an outage", 1000, &[(Up, 10), (Wan, 20)], &[(13, Gone)], false),
        ("adapter pulled 3 s into an outage", 1000, &[(Up, 10), (Wan, 3), (Absent, 20)], &[(13, Gone)], false),
        ("another bad state long after a reset", 1000, &[(Up, 10), (Lan, 40), (Wan, 10)], &[(10, IndexChange)], true),
        ("adapter gone at the start", 1000, &[(Up, 10), (Absent, 40)], &[(10, Gone)], true),
        ("reset inside the run", 1000, &[(Up, 10), (Wan, 40)], &[(40, IndexChange)], false),
        ("the first of two resets decides", 1000, &[(Up, 10), (Wan, 20)], &[(13, Gone), (14, IndexChange)], false),
        ("a reset before the window and one in it", 1000, &[(Up, 50), (Wan, 10)], &[(5, IndexChange), (48, IndexChange)], true),
        ("a reset before the window only", 1000, &[(Up, 50), (Wan, 10)], &[(19, IndexChange)], false),
        ("bad from the first tick", 1000, &[(Wan, 20)], &[(0, IndexChange)], true),
        ("a short return inside one outage", 1000, &[(Up, 10), (Wan, 40), (Up, 4), (Wan, 10)], &[(10, IndexChange)], true),
        ("a short return, the outage past the bound", 1000, &[(Up, 10), (Wan, 50), (Up, 4), (Wan, 10)], &[(10, IndexChange)], false),
        ("an outage of 60 s after a reset", 1000, &[(Up, 10), (Wan, 60)], &[(10, IndexChange)], true),
        ("an outage of 61 s after a reset", 1000, &[(Up, 10), (Wan, 61)], &[(10, IndexChange)], false),
        ("an outage of 1800 s after a reset", 1000, &[(Up, 10), (Wan, 1800)], &[(10, IndexChange)], false),
        ("5 s ticks, seen by the next tick", 5000, &[(Up, 4), (Wan, 8)], &[(5, IndexChange)], true),
        ("5 s ticks, gone two ticks later", 5000, &[(Up, 4), (Wan, 8)], &[(6, Gone)], false),
        ("5 s ticks, 60 s after a reset", 5000, &[(Up, 4), (Wan, 12)], &[(5, IndexChange)], true),
        ("5 s ticks, 65 s after a reset", 5000, &[(Up, 4), (Wan, 13)], &[(5, IndexChange)], false),
    ];
    let wrong: Vec<_> = rows
        .into_iter()
        .filter_map(|(case, probe_ms, phases, resets, observer)| {
            let got = observer_live_and_report(probe_ms, phases, resets);
            (got != (observer, observer)).then_some((case, got))
        })
        .collect();
    assert!(wrong.is_empty(), "(case, (live, report)): {wrong:#?}");
}
