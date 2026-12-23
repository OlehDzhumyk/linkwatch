//! Stage `attribute`: what do the host, the router and the events around an episode say about
//! its origin? The stage makes the public [`Episode`] from a [`ClosedEp`], its cross-path result
//! and its finding, so an `Episode` always has a cause and a real finding.
//!
//! [`incident_facts`] collects the facts for one episode. The pure rules live in
//! [`attribution::attribute`]; this stage then sets the episode `finding` and `origin`.

use super::super::accs::{Parts, RadioAcc};
use super::super::engine::HostAcc;
use super::super::*;
use super::cross_path::PathContext;
use super::episodes::{ClosedEp, Tracked};
use super::telemetry::RouterEvents;
use super::windows::*;

/// Everything outside the episode that the facts need.
pub(in crate::analyze) struct FactsInput<'a> {
    /// Time-sorted events.
    pub events: &'a [(DateTime<Utc>, EventKind)],
    pub host: &'a HostAcc,
    pub router_events: &'a RouterEvents,
    pub router_log: &'a [RouterLine],
    /// Signal and channel readings of every path.
    pub radios: &'a Parts<'a, RadioAcc>,
    pub tick_s: f64,
}

/// One attributed [`Episode`] per closed episode, in the same order, with its counters.
/// `paths` has one entry per episode (stage `cross_path`). Unequal lengths are a defect of the
/// caller: a silent `zip` would drop the last episodes, so this stops instead.
pub(in crate::analyze) fn attribute(episodes: Vec<ClosedEp>, paths: Vec<PathContext>, inp: &FactsInput) -> Vec<Tracked> {
    assert_eq!(episodes.len(), paths.len(), "attribute: one cross-path result per episode");
    episodes
        .into_iter()
        .zip(paths)
        .map(|(ep, path)| {
            let facts = incident_facts(&ep, &path, inp);
            let finding = attribution::attribute(&facts);
            let origin = origin_of(path.cause, &finding, &facts, inp.host.samples);
            let episode = Episode {
                iface: ep.iface,
                role: ep.role,
                start: ep.start,
                end: ep.end,
                duration_s: ep.duration_s,
                ticks: ep.ticks,
                state: ep.state,
                onset_state: ep.onset_state,
                cause: path.cause,
                origin,
                band: ep.band,
                speedtest_active: ep.flags.own.speedtest > 0,
                context: texts(&ep.context),
                context_msg: ep.context,
                finding,
                one_path: path.alone,
                part_proven: path.part_proven,
            };
            (episode, ep.flags)
        })
        .collect()
}

/// Who owns the episode: the observer (host), the network, or nobody can say yet.
fn origin_of(cause: Verdict, finding: &attribution::Finding, facts: &attribution::IncidentFacts, host_samples: u64) -> IncidentOrigin {
    if finding.attribution.is_observer() {
        IncidentOrigin::Observer
    } else if finding.attribution != attribution::Attribution::Network
        || !matches!(cause, Verdict::SinglePath | Verdict::Unknown)
        || facts.ap_disconnect
        || facts.router_hit
        || host_samples > 0
    {
        IncidentOrigin::Network
    } else {
        IncidentOrigin::Unknown
    }
}

/// The AP disconnected `on` (or, with `timeout`, the association timed out).
fn ap_disconnect_of(ev: &EventKind, on: &str, timeout: bool) -> bool {
    matches!(ev, EventKind::WifiDisconnect { iface, by_ap, timed_out, .. } if iface == on && (*by_ap == Some(true) || (timeout && *timed_out)))
}

/// A channel change of `on`; with `exact`, only one with an exact time (not one a poll saw).
fn channel_change_of(ev: &EventKind, on: &str, exact: bool) -> bool {
    matches!(ev, EventKind::ChannelChange { iface, not_before, .. } if iface == on && (!exact || not_before.is_none()))
}

/// The cable of `on` lost carrier.
fn carrier_loss_of(ev: &EventKind, on: &str) -> bool {
    matches!(ev, EventKind::LinkChange { iface, from, to } if iface == on && from.carrier && !to.carrier)
}

fn is_low_memory(ev: &EventKind) -> bool {
    matches!(ev, EventKind::HostAlert { alert: HostAlertKind::LowMemory, .. })
}

/// The DNS queries of a `dns_down` episode with classed queries (task 0224). Another state: a
/// lower layer failed, and it wins over any DNS cause (scenario 4).
fn dns_facts(ep: &ClosedEp) -> Option<attribution::DnsFacts> {
    (ep.state == PathState::DnsDown && !ep.flags.dns.classes.is_empty()).then_some(ep.flags.dns)
}

/// The facts for one episode (docs/INCIDENT-ATTRIBUTION.md).
pub(super) fn incident_facts(ep: &ClosedEp, path: &PathContext, inp: &FactsInput) -> attribution::IncidentFacts {
    let flags = &ep.flags;
    let events = inp.events;
    let host = inp.host;
    let (near_lo, near_hi) = (ep.start - Duration::seconds(HOST_NEAR_BEFORE_S), ep.end + Duration::seconds(HOST_NEAR_AFTER_S));
    let around =
        |before_s: i64, after_s: i64| in_window(events, ep.start - Duration::seconds(before_s), ep.end + Duration::seconds(after_s));
    let ev_near = |before_s: i64, after_s: i64, pred: &dyn Fn(&EventKind) -> bool| around(before_s, after_s).iter().any(|(_, ev)| pred(ev));
    // A roam or a channel change that only a poll saw matches by its window
    // (`windows::span_in_window`): a hint only (`channel_switch_hint`, `roam_near`), never AP
    // evidence, so it never contradicts a host suspect.
    let span_near = |before_s: i64, after_s: i64, pred: &dyn Fn(&EventKind) -> bool| {
        span_in_window(events, ep.start - Duration::seconds(before_s), ep.end + Duration::seconds(after_s)).any(|(_, ev)| pred(ev))
    };
    let ap_near = |timeout: bool| ev_near(AP_DISCONNECT_WINDOW_S, AP_DISCONNECT_WINDOW_S, &|ev| ap_disconnect_of(ev, &ep.iface, timeout));
    let router_window = |window_s: i64| (ep.start - Duration::seconds(window_s), ep.end + Duration::seconds(window_s));
    let (reboot_lo, reboot_hi) = router_window(ROUTER_REBOOT_WINDOW_S);
    let (down_lo, down_hi) = router_window(ROUTER_WAN_DOWN_WINDOW_S);
    let mut facts = attribution::IncidentFacts {
        role: ep.role,
        duration_s: ep.duration_s,
        ticks: ep.ticks,
        tick_s: inp.tick_s,
        own: flags.own,
        suspend_near: ev_near(SUSPEND_WINDOW_S, SUSPEND_WINDOW_S, &|ev| matches!(ev, EventKind::SuspendGap { .. })),
        driver_reset: attribution::DriverReset::first_for_run(
            in_window(events, near_lo, near_hi).iter().map(|(t, ev)| (*t, ev)),
            &ep.iface,
            ep.start,
        )
        .map(|(_, reset)| reset),
        throttled_near: {
            let (lo, hi) = (host.throttled_at.partition_point(|t| *t < near_lo), host.throttled_at.partition_point(|t| *t <= near_hi));
            lo < hi
        },
        low_memory_near: in_window(events, near_lo, near_hi).iter().any(|(_, ev)| is_low_memory(ev)),
        // On at this episode: a reading from the host window before it to its end (task 0496).
        power_save_on: host.power_save.get(&ep.iface).is_some_and(|p| p.on_between(near_lo, ep.end)),
        other_failed: path.others.clone(),
        comparable_paths: path.comparable,
        router_hit: inp.router_log.iter().any(|r| router_log_near(r.ts, ep.start, ep.end)),
        ap_disconnect: ap_near(true),
        ap_timeout_only: ap_near(true) && !ap_near(false),
        clock_jump_near: ev_near(CLOCK_JUMP_WINDOW_S, CLOCK_JUMP_WINDOW_S, &|ev| matches!(ev, EventKind::ClockJump { .. })),
        router_reboot_near: !in_window_times(&inp.router_events.reboots, reboot_lo, reboot_hi).is_empty(),
        router_wan_down_near: touches_span(&inp.router_events.wan_down, down_lo, down_hi),
        // Strong evidence of the AP side: only a change with an exact time (not one a poll saw).
        channel_switch_near: ev_near(CHANNEL_CHANGE_BEFORE_S, CHANNEL_CHANGE_AFTER_S, &|ev| channel_change_of(ev, &ep.iface, true)),
        // Any change, also one a poll saw (by its window): the hint line only, no AP evidence.
        channel_switch_hint: span_near(CHANNEL_CHANGE_BEFORE_S, CHANNEL_CHANGE_AFTER_S, &|ev| channel_change_of(ev, &ep.iface, false)),
        roam_near: span_near(ROAM_BEFORE_S, ROAM_AFTER_S, &|ev| matches!(ev, EventKind::Roam { iface, .. } if *iface == ep.iface)),
        carrier_loss_near: ev_near(CARRIER_LOSS_WINDOW_S, CARRIER_LOSS_WINDOW_S, &|ev| carrier_loss_of(ev, &ep.iface)),
        no_ip: ep.state == PathState::NoIp,
        signal_dbm: None,
        busy_pct: None,
        busy_raised: None,
        air_full: None,
        others_on_busy_air: false,
        clock_unsynced: host.clock_unsynced,
        beyond_router_proven: crate::classify::proves_beyond_router(ep.state, ep.flags.gateway),
        layer_open: path.cause == Verdict::RouterOrBeyond,
        dns: dns_facts(ep),
    };
    if let Some(a) = inp.radios.get(ep.iface.as_str()) {
        let (w0, w1) = (ep.start - Duration::seconds(SIGNAL_WINDOW_S), ep.end + Duration::seconds(SIGNAL_WINDOW_S));
        facts.signal_dbm = median(in_window(&a.signal, w0, w1).iter().map(|(_, s)| f64::from(*s)));
        facts.busy_pct = a.busy_around(ep.start, ep.end);
        facts.busy_raised = a.busy_raised(ep.start, ep.end);
        facts.air_full = a.air_full(ep.start, ep.end);
        facts.others_on_busy_air = on_busy_air(a, ep) && others_on_busy_air(ep, path, inp.radios);
    }
    facts
}

/// The channel of the path `a` was too busy around `ep`.
fn on_busy_air(a: &RadioAcc, ep: &ClosedEp) -> bool {
    attribution::is_busy_air(a.busy_around(ep.start, ep.end), a.air_full(ep.start, ep.end).is_some())
}

/// Each other path that took part in `ep` failed on a busy channel too, and the router answered none of
/// them (`IncidentFacts`).
fn others_on_busy_air(ep: &ClosedEp, path: &PathContext, radios: &Parts<RadioAcc>) -> bool {
    let busy =
        |o: &attribution::OtherFailure| o.role == IfaceRole::Wifi && radios.get(o.iface.as_str()).is_some_and(|a| on_busy_air(a, ep));
    !path.witness && !path.others.is_empty() && path.others.iter().all(busy)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::{closed, episode, t0};
    use super::*;

    fn at(s: i64) -> DateTime<Utc> {
        t0() + Duration::seconds(s)
    }

    fn no_path() -> PathContext {
        PathContext { cause: Verdict::SinglePath, others: vec![], comparable: 0, witness: false, alone: true, part_proven: false }
    }

    /// Facts of an 8 s Wi-Fi outage at t0+100 with the given events and host.
    fn facts_of(
        events: Vec<(DateTime<Utc>, EventKind)>,
        host: HostAcc,
        router_events: RouterEvents,
        router_log: Vec<RouterLine>,
    ) -> attribution::IncidentFacts {
        let mut ep = closed("wlo1", IfaceRole::Wifi, 100, 8, PathState::LanDown);
        ep.flags.own.scan = 2;
        let ifs = BTreeMap::new();
        let inp =
            FactsInput { events: &events, host: &host, router_events: &router_events, router_log: &router_log, radios: &ifs, tick_s: 1.0 };
        incident_facts(&ep, &no_path(), &inp)
    }

    #[test]
    fn quiet_session_has_no_near_facts() {
        let f = facts_of(vec![], HostAcc::default(), RouterEvents::default(), vec![]);
        assert!(!f.suspend_near && !f.roam_near && !f.ap_disconnect && !f.router_hit && !f.throttled_near);
        assert_eq!((f.own.scan, f.ticks, f.comparable_paths), (2, 8, 0));
        assert_eq!(f.driver_reset, None);
        assert_eq!((f.signal_dbm, f.busy_pct), (None, None));
    }

    #[test]
    fn events_count_only_inside_their_window() {
        let roam = |s: i64| (at(s), EventKind::Roam { iface: "wlo1".into(), from_bssid: None, to_bssid: None, not_before: None });
        // 10 s before the start is the edge of the roam window; 11 s is outside.
        assert!(facts_of(vec![roam(90)], HostAcc::default(), RouterEvents::default(), vec![]).roam_near);
        assert!(!facts_of(vec![roam(89)], HostAcc::default(), RouterEvents::default(), vec![]).roam_near);
        // 5 s after the end is the edge of the tolerance after the loss.
        assert!(facts_of(vec![roam(113)], HostAcc::default(), RouterEvents::default(), vec![]).roam_near);
        assert!(!facts_of(vec![roam(114)], HostAcc::default(), RouterEvents::default(), vec![]).roam_near);
        // A roam of another interface does not count.
        let other = vec![(at(100), EventKind::Roam { iface: "wlan1".into(), from_bssid: None, to_bssid: None, not_before: None })];
        assert!(!facts_of(other, HostAcc::default(), RouterEvents::default(), vec![]).roam_near);
    }

    /// Review 0286 M1 and review 9 S-A: a channel change is strong AP-side evidence only with an
    /// exact time. A change that a poll saw (its window touches the episode 100..108 s) gives the
    /// channel-switch hint, but no AP evidence (the confidence stays low). A roam that a poll saw
    /// counts by its window (a hint).
    #[test]
    fn a_channel_change_is_ap_evidence_only_with_an_exact_time() {
        let ch = |iface: &str, t: i64, nb: Option<i64>| {
            (at(t), EventKind::ChannelChange { iface: iface.into(), from_mhz: Some(5500), to_mhz: Some(5180), not_before: nb.map(at) })
        };
        // (case, event, the hint shows, AP evidence)
        let rows = [
            ("the listener saw it at the start", ch("wlo1", 100, None), true, true),
            ("DFS 5500 -> 5180 MHz, poll at 110 s, last poll at 95 s, listener down", ch("wlo1", 110, Some(95)), true, false),
            ("a poll window 115..130 s after the hint window", ch("wlo1", 130, Some(115)), false, false),
            ("another interface", ch("wlan1", 100, None), false, false),
        ];
        for (case, ev, hint, ap) in rows {
            let mut f = facts_of(vec![ev], HostAcc::default(), RouterEvents::default(), vec![]);
            assert_eq!(f.channel_switch_near, ap, "{case}: AP evidence");
            f.own = attribution::OwnTicks::default();
            let r = attribution::attribute(&f);
            assert_eq!(r.attribution, attribution::Attribution::Network, "{case}: {r:#?}");
            let shown = r.evidence.iter().any(|e| e.msg.code == "a_channel_switch")
                && r.network_causes.contains(&attribution::NetworkCause::ChannelSwitch);
            assert_eq!(shown, hint, "{case}: the hint; {r:#?}");
            let high = r.confidence == attribution::Confidence::High;
            assert_eq!(high, ap, "{case}: only AP evidence makes a lone path certain; {r:#?}");
        }
        let roam = (at(125), EventKind::Roam { iface: "wlo1".into(), from_bssid: None, to_bssid: None, not_before: Some(at(95)) });
        assert!(facts_of(vec![roam], HostAcc::default(), RouterEvents::default(), vec![]).roam_near, "a poll window 95..125 s");
    }

    /// Task 0335 (review 0305 f1): an own scan in all 8 ticks explains the outage. A channel
    /// change that a poll saw is a hint only: the observer keeps the outage. The same change with
    /// an exact time is AP evidence and contradicts the scan (the control row).
    #[test]
    fn a_poll_channel_change_hint_does_not_contradict_a_host_suspect() {
        let ch = |nb: Option<i64>| {
            (at(110), EventKind::ChannelChange { iface: "wlo1".into(), from_mhz: Some(5500), to_mhz: Some(5180), not_before: nb.map(at) })
        };
        for (case, nb, observer) in [("a poll saw it, window 95..110 s", Some(95), true), ("exact time", None, false)] {
            let mut f = facts_of(vec![ch(nb)], HostAcc::default(), RouterEvents::default(), vec![]);
            assert!(f.channel_switch_hint, "{case}: the hint shows");
            f.own.scan = 8;
            let r = attribution::attribute(&f);
            assert_eq!(r.main_suspect, Some(attribution::Suspect::Scan), "{case}: {r:#?}");
            assert_eq!(r.attribution.is_observer(), observer, "{case}: {r:#?}");
        }
    }

    #[test]
    fn host_throttling_and_router_reboot_use_their_windows() {
        let mut host = HostAcc::default();
        host.throttled_at.push(at(100 - HOST_NEAR_BEFORE_S));
        let down = |from: i64, to: i64| RouterEvents { reboots: vec![], wan_down: vec![(at(from), at(to))] };
        let (first, last) = (100 - ROUTER_WAN_DOWN_WINDOW_S, 108 + ROUTER_WAN_DOWN_WINDOW_S);
        for (from, to, near) in [(last + 1, 900, false), (last, 900, true), (0, first, true), (0, first - 1, false), (0, 900, true)] {
            let f = facts_of(vec![], HostAcc::default(), down(from, to), vec![]);
            assert_eq!(f.router_wan_down_near, near, "WAN down from {from} s to {to} s");
        }
        let ev = RouterEvents { reboots: vec![at(108 + ROUTER_REBOOT_WINDOW_S)], ..Default::default() };
        let f = facts_of(vec![], host, ev, vec![]);
        assert!(f.throttled_near);
        assert!(f.router_reboot_near);
        assert!(!f.router_wan_down_near);
    }

    #[test]
    fn router_log_line_near_the_episode_is_a_hit() {
        let line = |s: i64| RouterLine { ts: at(s), priority: "Critical".into(), text: "T3 timeout".into() };
        assert!(facts_of(vec![], HostAcc::default(), RouterEvents::default(), vec![line(108 + ROUTER_LOG_WINDOW_S)]).router_hit);
        assert!(!facts_of(vec![], HostAcc::default(), RouterEvents::default(), vec![line(108 + ROUTER_LOG_WINDOW_S + 1)]).router_hit);
    }

    #[test]
    fn driver_reset_of_this_interface_gives_its_offset_from_the_start() {
        let reset = |s: i64, iface: &str| (at(s), EventKind::host_alert(HostAlertKind::DriverReset, "iwlwifi", Some(iface)));
        let f =
            facts_of(vec![reset(95, "wlo1"), reset(97, "wlo1"), reset(99, "wlan1")], HostAcc::default(), RouterEvents::default(), vec![]);
        let reset = |offset_s, cause| Some(attribution::DriverReset { offset_s, cause });
        assert_eq!(f.driver_reset, reset(-5.0, None), "the earliest reset of this interface; an alert without a cause");
        let gone = |s: i64, cause| {
            let ev = EventKind::HostAlert { alert: HostAlertKind::DriverReset, detail: "d".into(), iface: Some("wlo1".into()), cause };
            (at(s), ev)
        };
        let f = facts_of(
            vec![gone(101, Some(HostAlertCause::IndexChange)), gone(103, Some(HostAlertCause::Gone))],
            HostAcc::default(),
            RouterEvents::default(),
            vec![],
        );
        assert_eq!(f.driver_reset, reset(1.0, Some(HostAlertCause::IndexChange)), "the earliest reset gives the cause");
        let f = facts_of(vec![gone(103, Some(HostAlertCause::Gone))], HostAcc::default(), RouterEvents::default(), vec![]);
        assert_eq!(f.driver_reset, reset(3.0, Some(HostAlertCause::Gone)));
    }

    #[test]
    fn signal_and_busy_are_medians_around_the_episode() {
        let ep = closed("wlo1", IfaceRole::Wifi, 100, 8, PathState::LanDown);
        let mut ifs = BTreeMap::new();
        let a = RadioAcc {
            signal: vec![(at(60), -60), (at(100), -70), (at(110), -80), (at(500), -30)],
            busy: vec![(at(105), 40.0)],
            ..Default::default()
        };
        ifs.insert("wlo1", &a);
        let (host, re) = (HostAcc::default(), RouterEvents::default());
        let inp = FactsInput { events: &[], host: &host, router_events: &re, router_log: &[], radios: &ifs, tick_s: 1.0 };
        let f = incident_facts(&ep, &no_path(), &inp);
        assert_eq!(f.signal_dbm, Some(-70.0));
        assert_eq!(f.busy_pct, Some(40.0));
    }

    #[test]
    fn origin_follows_the_attribution_and_the_evidence() {
        let facts = attribution::IncidentFacts::new(IfaceRole::Wifi, 8);
        let observer = attribution::Finding { attribution: attribution::Attribution::ObserverConfirmed, ..attribution::Finding::network() };
        assert_eq!(origin_of(Verdict::WifiProblem, &observer, &facts, 0), IncidentOrigin::Observer);
        let network = attribution::Finding::network();
        assert_eq!(
            origin_of(Verdict::SinglePath, &network, &facts, 0),
            IncidentOrigin::Unknown,
            "a lone path with no evidence stays unknown"
        );
        assert_eq!(origin_of(Verdict::WifiProblem, &network, &facts, 0), IncidentOrigin::Network);
        assert_eq!(
            origin_of(Verdict::SinglePath, &network, &facts, 5),
            IncidentOrigin::Network,
            "host data shows the observer was healthy"
        );
        let hit = attribution::IncidentFacts { router_hit: true, ..attribution::IncidentFacts::new(IfaceRole::Wifi, 8) };
        assert_eq!(origin_of(Verdict::SinglePath, &network, &hit, 0), IncidentOrigin::Network);
    }

    #[test]
    fn attribute_makes_an_episode_with_cause_speedtest_flag_finding_and_origin() {
        let mut ep = closed("wlo1", IfaceRole::Wifi, 100, 8, PathState::LanDown);
        ep.flags.own.speedtest = 3;
        ep.context = vec![crate::msg!("c_own_speed", "monitor's own speed test was running")];
        let ifs = BTreeMap::new();
        let (host, re) = (HostAcc::default(), RouterEvents::default());
        let inp = FactsInput { events: &[], host: &host, router_events: &re, router_log: &[], radios: &ifs, tick_s: 1.0 };
        let path =
            PathContext { cause: Verdict::WifiProblem, others: vec![], comparable: 1, witness: true, alone: false, part_proven: false };
        let out = attribute(vec![ep], vec![path], &inp);
        let (e, flags) = &out[0];
        assert_eq!((e.cause, e.state, e.ticks), (Verdict::WifiProblem, PathState::LanDown, 8));
        assert!(e.speedtest_active);
        assert_eq!(flags.own.speedtest, 3, "the counters stay with the episode");
        assert_ne!(e.origin, IncidentOrigin::Unknown);
        assert_eq!(e.context, ["monitor's own speed test was running"]);
        assert_eq!(e.context_msg.len(), 1);
    }

    #[test]
    #[should_panic(expected = "one cross-path result per episode")]
    fn attribute_stops_when_an_episode_has_no_cross_path_result() {
        let eps =
            vec![closed("wlo1", IfaceRole::Wifi, 100, 8, PathState::LanDown), closed("wlo1", IfaceRole::Wifi, 300, 8, PathState::LanDown)];
        let ifs = BTreeMap::new();
        let (host, re) = (HostAcc::default(), RouterEvents::default());
        let inp = FactsInput { events: &[], host: &host, router_events: &re, router_log: &[], radios: &ifs, tick_s: 1.0 };
        attribute(eps, vec![no_path()], &inp);
    }

    #[test]
    fn an_inconclusive_episode_is_not_network_caused() {
        let mut ep = episode("wlo1", IfaceRole::Wifi, 100, 8, PathState::LanDown);
        ep.finding.attribution = attribution::Attribution::Inconclusive;
        assert!(!ep.is_network_caused());
    }
}
