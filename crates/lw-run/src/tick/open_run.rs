//! The open run of bad ticks of each path and its origin, written to the live state after the
//! verdict of the tick (task 0379). The web never decides an origin; it chooses which origins it
//! lists (`isListed` in the UI file `now.ts`) and counts only `network` runs.

use super::paths::PathSet;
use super::*;
use crate::config::Classify;
use crate::live::{OpenRun, RunOrigin};
use analyze::attribution::DriverReset;
use classify::OutageRun;
use std::collections::VecDeque;

type At = chrono::DateTime<chrono::Utc>;

/// A driver reset of a path: its time and cause.
type Reset = (At, Option<HostAlertCause>);

/// What the open run keeps of one path between ticks. It is the monitor's memory, so it stays in
/// the tick loop and not in the live snapshot (task 0402).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct RunMemory {
    /// The last time the path had carrier in this run (the input of
    /// [`classify::takes_part_in_verdict`], as `note_link`).
    carrier_seen: Option<At>,
    /// The start of the run of bad ticks that `reset` counts for.
    run_start: Option<At>,
    /// The first driver reset that counts for the run from `run_start`. Kept, so a long run does
    /// not lose it when the live event list drops old events.
    reset: Option<Reset>,
}

/// The open run memory of every path, by interface name.
pub(super) type Runs = HashMap<String, RunMemory>;

/// What the tick knows of one path for its open run.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct RunFacts {
    /// The debounced state is bad ([`classify::is_bad`]).
    bad: bool,
    /// The path takes part in the verdict ([`classify::takes_part_in_verdict`], as `note_link`).
    in_verdict: bool,
    /// Our speed test or scan loads this path in this tick.
    own_load: bool,
    /// The measuring host is the cause: a driver reset of the interface (also: it is gone) came
    /// near the start of the run.
    host_fault: bool,
}

/// The origin of the run of a path with the facts `f` under the live verdict `v`; `None` while the
/// path is not bad. Only a bad path in the verdict under a failing verdict without the stall view
/// is a network run (task 0364: under the stall view no bad path is a network incident).
fn origin_of(f: RunFacts, v: Option<LiveVerdict>) -> Option<RunOrigin> {
    if !f.bad {
        return None;
    }
    let failing = v.is_some_and(LiveVerdict::failing);
    Some(if f.host_fault || v.is_some_and(LiveVerdict::host_stall_caveat) {
        RunOrigin::Observer
    } else if f.own_load {
        RunOrigin::OwnLoad
    } else if !f.in_verdict || !failing {
        RunOrigin::NotInVerdict
    } else {
        RunOrigin::Network
    })
}

/// The start of the run of bad ticks of `il` after the tick at `at`: the classifier's outage run
/// (`outage`), which starts where the report episode of the same ticks starts. A path without one
/// (a wired path without link: the report has no episode) has the start of its debounced bad
/// state. `None` while the path has neither.
fn run_start(il: &IfaceLive, outage: Option<OutageRun>, at: At) -> Option<At> {
    let debounced = || il.state.is_some_and(classify::is_bad).then(|| il.state_since.unwrap_or(at).min(at));
    outage.map(|r| r.start).or_else(debounced)
}

/// The first driver reset of path `iface` that counts for the run from `start`, kept in `mem`
/// for the whole run. A new run forgets the reset of the old one.
fn reset_of(mem: &mut RunMemory, start: Option<At>, events: &VecDeque<Envelope>, iface: &str) -> Option<Reset> {
    if mem.run_start != start {
        (mem.run_start, mem.reset) = (start, None);
    }
    let start = start?;
    let seen = events.iter().filter_map(|e| match &e.rec {
        Record::Event(ev) => Some((e.ts, ev)),
        _ => None,
    });
    mem.reset = mem.reset.or_else(|| DriverReset::first_for_run(seen, iface, start).map(|(t, d)| (t, d.cause)));
    mem.reset
}

/// The facts of one path from its live state after the tick at `at`, for its run from `start`.
/// Keeps the carrier memory of the path in `mem`, as `note_link` does for the verdict.
fn facts_of(
    il: &IfaceLive,
    mem: &mut RunMemory,
    start: Option<At>,
    events: &VecDeque<Envelope>,
    cfg: &Classify,
    at: At,
) -> Option<RunFacts> {
    let s = il.last.as_ref()?;
    if s.link.carrier {
        mem.carrier_seen = Some(at);
    }
    let reset = match (start, reset_of(mem, start, events, &il.name)) {
        (Some(start), Some((t, cause))) => DriverReset::seen_at(t, cause, start).is_near_start(cfg.tick_s),
        _ => false,
    };
    let in_verdict = classify::takes_part_in_verdict(s.role, s.link.carrier, mem.carrier_seen, at);
    Some(RunFacts {
        bad: il.state.is_some_and(classify::is_bad),
        in_verdict,
        own_load: s.speedtest_active || s.scan_active,
        // An adapter that is absent and out of the verdict is only a path that takes no part.
        host_fault: reset && (s.link.present || in_verdict),
    })
}

/// Sets the open run of one path after the tick at `at`, with the classifier's outage run
/// `outage`. A new run starts at the start of the run of bad ticks ([`run_start`]); a change of
/// origin starts it again at `at`.
fn step(
    il: &mut IfaceLive,
    mem: &mut RunMemory,
    outage: Option<OutageRun>,
    v: Option<LiveVerdict>,
    events: &VecDeque<Envelope>,
    cfg: &Classify,
    at: At,
) {
    let start = run_start(il, outage, at);
    let origin = facts_of(il, mem, start, events, cfg, at).and_then(|f| origin_of(f, v));
    let since = if il.open_run.is_none() { start.unwrap_or(at) } else { at };
    il.open_run = OpenRun::next(il.open_run, origin, since);
}

/// Writes the open run of every path after the verdict of the tick at `at` is public. Reads the
/// outage run of each path from its classifier in `paths`; keeps the memory of each path in `runs`.
pub(super) fn publish(live: &Live, cfg: &Classify, paths: &PathSet, runs: &mut Runs, at: At) {
    live.update(|snap| {
        let LiveSnapshot { verdict, events, ifaces, .. } = snap;
        for il in ifaces.values_mut() {
            if !runs.contains_key(&il.name) {
                runs.insert(il.name.clone(), RunMemory::default());
            }
            let Some(mem) = runs.get_mut(&il.name) else { continue };
            let outage = paths.classifier(&il.name).and_then(PathClassifier::outage_run);
            step(il, mem, outage, *verdict, events, cfg, at);
        }
    });
}

#[cfg(test)]
mod tests {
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
            t: None,
            freq_mhz: None,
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

    const WIFI_BAD: Path =
        Path { role: IfaceRole::Wifi, state: PathState::WanDown, present: true, carrier: true, own: false, had_link: true };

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
    fn a_network_run_after_our_speed_test_starts_when_the_test_ends() {
        let mut path = live("wlo1", &Path { own: true, ..WIFI_BAD }, t(100));
        let v = Some(LiveVerdict::new(Verdict::SinglePath, true));
        tick(&mut path, v, &VecDeque::new(), t(100));
        assert_eq!(path.il.open_run, Some(OpenRun { since: t(100), origin: RunOrigin::OwnLoad }));
        path.il.last.as_mut().unwrap().speedtest_active = false;
        tick(&mut path, v, &VecDeque::new(), t(130));
        tick(&mut path, v, &VecDeque::new(), t(131));
        assert_eq!(path.il.open_run, Some(OpenRun { since: t(130), origin: RunOrigin::Network }), "the run starts at the end of the test");
    }

    #[test]
    fn a_wired_path_takes_part_only_for_a_short_time_after_it_lost_carrier() {
        let plugged =
            Path { role: IfaceRole::Ethernet, state: PathState::LinkDown, present: true, carrier: true, own: false, had_link: true };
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
        let gone =
            Path { role: IfaceRole::Ethernet, state: PathState::LinkDown, present: false, carrier: false, own: false, had_link: false };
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

    /// What one tick of the Wi-Fi path measures.
    #[derive(Clone, Copy, PartialEq)]
    enum Net {
        Ok,
        /// The router answers, the internet does not.
        Wan,
        /// Neither answers.
        Lan,
        /// The interface is gone.
        Gone,
    }

    fn measured(net: Net, at: T) -> Sample {
        let up = net != Net::Gone;
        let addr = up.then(|| Ipv4Addr::new(192, 0, 2, 1));
        let link = LinkState { present: up, up, carrier: up, ipv4: addr, gateway: addr, ..LinkState::default() };
        let gw = up.then(|| if net == Net::Lan { ProbeResult::fail("timeout") } else { ProbeResult::ok(2.0) });
        let ok = if net == Net::Ok { 3 } else { 0 };
        Sample {
            iface: "wlo1".into(),
            role: IfaceRole::Wifi,
            link,
            gw,
            isp: None,
            net: MultiResult { ok, of: 3, rtt_ms: (ok > 0).then_some(15.0) },
            tcp: None,
            dns: None,
            rx_delta: 0,
            tx_delta: 0,
            state: PathState::Unknown,
            speedtest_active: false,
            overrun: false,
            scan_active: false,
            t: Some(at),
            freq_mhz: None,
            pkt_delta: None,
        }
    }

    /// One session of `wlo1` through the live classifier, the open run and the report: the phases
    /// `(net, ticks)` with a tick of `probe_ms`, and a driver reset before the sample of each tick
    /// in `resets`. Returns the live open run and the last report episode.
    fn live_and_report(probe_ms: u64, phases: &[(Net, i64)], resets: &[(i64, HostAlertCause)]) -> (OpenRun, analyze::Episode) {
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
        let mut il = IfaceLive { name: "wlo1".into(), ..Default::default() };
        let mut mem = RunMemory::default();
        let mut events = VecDeque::new();
        let v = Some(LiveVerdict::new(Verdict::SinglePath, true));
        let nets = phases.iter().flat_map(|&(net, n)| (0..n).map(move |_| net));
        for (i, net) in (0i64..).zip(nets) {
            let at = t(i * probe_ms as i64 / 1000);
            let envelope = |ts, rec| Envelope { v: 1, run: "r".into(), seq: 1, ts, mono_ns: i as u64 * probe_ms * 1_000_000, rec };
            for &(_, cause) in resets.iter().filter(|r| r.0 == i) {
                let ev = EventKind::HostAlert {
                    alert: HostAlertKind::DriverReset,
                    detail: "wlo1".into(),
                    iface: Some("wlo1".into()),
                    cause: Some(cause),
                };
                // The alert is sent a few ms after the time of its tick.
                let env = envelope(at + chrono::TimeDelta::milliseconds(3), Record::Event(ev));
                report.push(&env);
                events.push_back(env);
            }
            let mut s = measured(net, at);
            s.state = classifier.feed(&s, false, at).0;
            report.push(&envelope(at, Record::Sample(s.clone())));
            (il.state, il.state_since, il.last) = (Some(classifier.state()), Some(classifier.since()), Some(s));
            step(&mut il, &mut mem, classifier.outage_run(), v, &events, &cfg, at);
        }
        let live = il.open_run.expect("the path is still bad");
        (live, report.report(&[]).episodes.pop().expect("an episode"))
    }

    /// Whether the live run and the last report episode blame the observer ([`live_and_report`]).
    fn observer_live_and_report(probe_ms: u64, phases: &[(Net, i64)], resets: &[(i64, HostAlertCause)]) -> (bool, bool) {
        let (live, episode) = live_and_report(probe_ms, phases, resets);
        (live.origin == RunOrigin::Observer, episode.finding.attribution.is_observer())
    }

    /// The live open run starts where the report episode of the same ticks starts: at its first
    /// bad tick, not when the debounced state turns bad (task 0402, arch review 14 f2).
    #[test]
    fn the_live_run_starts_where_the_report_episode_starts() {
        use Net::{Gone as Absent, Lan, Ok as Up, Wan};
        // (case, probe ms, phases, resets at ticks, start tick of the run and the episode)
        type Row = (&'static str, u64, &'static [(Net, i64)], &'static [(i64, HostAlertCause)], i64);
        let rows: [Row; 7] = [
            ("wan_down from t0, debounce 3", 1000, &[(Up, 10), (Wan, 20)], &[], 10),
            ("bad from the first tick", 1000, &[(Wan, 20)], &[], 0),
            ("a run shorter than the debounce, then a real run", 1000, &[(Up, 10), (Wan, 2), (Up, 10), (Wan, 20)], &[], 22),
            ("a blip inside the merge gap joins the run", 1000, &[(Up, 10), (Wan, 2), (Up, 3), (Wan, 20)], &[], 10),
            ("link lost and back inside one run", 1000, &[(Up, 10), (Wan, 5), (Absent, 3), (Lan, 10)], &[], 10),
            ("a short return inside one outage", 1000, &[(Up, 10), (Wan, 50), (Up, 4), (Wan, 10)], &[], 10),
            ("a driver reset near the run start", 1000, &[(Up, 10), (Absent, 20)], &[(10, HostAlertCause::Gone)], 10),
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

    #[test]
    fn the_live_origin_of_a_driver_reset_is_the_origin_of_the_report() {
        use HostAlertCause::{Gone, IndexChange};
        use Net::{Gone as Absent, Lan, Ok as Up, Wan};
        // (case, probe ms, phases, resets at ticks, the observer is to blame)
        type Row = (&'static str, u64, &'static [(Net, i64)], &'static [(i64, HostAlertCause)], bool);
        let rows: [Row; 12] = [
            ("gone 3 s into an outage", 1000, &[(Up, 10), (Wan, 20)], &[(13, Gone)], false),
            ("adapter pulled 3 s into an outage", 1000, &[(Up, 10), (Wan, 3), (Absent, 20)], &[(13, Gone)], false),
            ("another bad state long after a reset", 1000, &[(Up, 10), (Lan, 40), (Wan, 10)], &[(10, IndexChange)], true),
            ("adapter gone at the start", 1000, &[(Up, 10), (Absent, 40)], &[(10, Gone)], true),
            ("reset inside the run", 1000, &[(Up, 10), (Wan, 40)], &[(40, IndexChange)], false),
            ("the first of two resets decides", 1000, &[(Up, 10), (Wan, 20)], &[(13, Gone), (14, IndexChange)], false),
            ("a reset before the window and one in it", 1000, &[(Up, 50), (Wan, 10)], &[(5, IndexChange), (48, IndexChange)], true),
            ("a reset before the window only", 1000, &[(Up, 50), (Wan, 10)], &[(19, IndexChange)], false),
            ("bad from the first tick", 1000, &[(Wan, 20)], &[(0, IndexChange)], true),
            ("a short return inside one outage", 1000, &[(Up, 10), (Wan, 50), (Up, 4), (Wan, 10)], &[(10, IndexChange)], true),
            ("5 s ticks, seen by the next tick", 5000, &[(Up, 4), (Wan, 8)], &[(5, IndexChange)], true),
            ("5 s ticks, gone two ticks later", 5000, &[(Up, 4), (Wan, 8)], &[(6, Gone)], false),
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
}
