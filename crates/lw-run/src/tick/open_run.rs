//! The open run of bad ticks of each path and its origin, written to the live state after the
//! verdict of the tick (task 0379). The web lists it and counts only `network` runs, with no rule
//! of its own.

use super::*;
use crate::live::{OpenRun, RunOrigin};
use std::collections::VecDeque;

/// Thresholds of the driver-reset fact of an open run.
mod limits {
    /// A driver reset of the path up to this long (s) before the debounced bad state began still
    /// explains the run: the alert comes in the first tick without the interface, and the
    /// debounced state turns bad some ticks later. Engineering estimate: well above the debounce
    /// time of a few 1 s ticks.
    pub(super) const RESET_BEFORE_S: i64 = 30;
    /// A driver reset up to this long (s) after the start still explains the run; a later one is
    /// a consequence. The same window as the analyzer (`DRIVER_RESET_MAX_OFFSET_S`, task 0335).
    pub(super) const RESET_AFTER_S: i64 = 5;
}

/// What the tick knows of one path for its open run.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct RunFacts {
    /// The debounced state is bad ([`classify::is_bad`]).
    bad: bool,
    /// The path takes part in the verdict ([`classify::takes_part_in_verdict`], as `note_link`).
    in_verdict: bool,
    /// Our speed test or scan loads this path in this tick.
    own_load: bool,
    /// The measuring host is the cause: the interface is gone, or a driver reset of it came near
    /// the start of the bad state.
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

/// A driver reset of `iface` in `events` from [`limits::RESET_BEFORE_S`] before `since` to
/// [`limits::RESET_AFTER_S`] after it.
fn driver_reset_near(events: &VecDeque<Envelope>, iface: &str, since: chrono::DateTime<chrono::Utc>) -> bool {
    let from = since - chrono::TimeDelta::seconds(limits::RESET_BEFORE_S);
    let to = since + chrono::TimeDelta::seconds(limits::RESET_AFTER_S);
    events.iter().rev().take_while(|e| e.ts >= from).any(|e| {
        e.ts <= to
            && matches!(&e.rec, Record::Event(EventKind::HostAlert { alert: HostAlertKind::DriverReset, iface: i, detail, .. })
                if host_alert_iface(i.as_deref(), detail) == Some(iface))
    })
}

/// The facts of one path from its live state after the tick at `at`. Keeps the carrier memory of
/// the path (`IfaceLive::carrier_seen`), as `note_link` does for the verdict.
fn facts_of(il: &mut IfaceLive, events: &VecDeque<Envelope>, at: chrono::DateTime<chrono::Utc>) -> Option<RunFacts> {
    let s = il.last.as_ref()?;
    if s.link.carrier {
        il.carrier_seen = Some(at);
    }
    let reset = il.state_since.is_some_and(|since| driver_reset_near(events, &il.name, since));
    Some(RunFacts {
        bad: il.state.is_some_and(classify::is_bad),
        in_verdict: classify::takes_part_in_verdict(s.role, s.link.carrier, il.carrier_seen, at),
        own_load: s.speedtest_active || s.scan_active,
        host_fault: !s.link.present || reset,
    })
}

/// Sets the open run of one path after the tick at `at`. A new run starts at the start of the bad
/// state; a change of origin starts it again at `at`.
fn step(il: &mut IfaceLive, v: Option<LiveVerdict>, events: &VecDeque<Envelope>, at: chrono::DateTime<chrono::Utc>) {
    let origin = facts_of(il, events, at).and_then(|f| origin_of(f, v));
    let start = if il.open_run.is_none() { il.state_since.unwrap_or(at).min(at) } else { at };
    il.open_run = OpenRun::next(il.open_run, origin, start);
}

/// Writes the open run of every path after the verdict of the tick at `at` is public.
pub(super) fn publish(live: &Live, at: chrono::DateTime<chrono::Utc>) {
    live.update(|snap| {
        let LiveSnapshot { verdict, events, ifaces, .. } = snap;
        for il in ifaces.values_mut() {
            step(il, *verdict, events, at);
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

    fn live(name: &str, p: &Path, since: T) -> IfaceLive {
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
        IfaceLive {
            name: name.into(),
            role: Some(p.role),
            state: Some(p.state),
            state_since: Some(since),
            last: Some(s),
            carrier_seen: p.had_link.then(|| since - chrono::TimeDelta::seconds(60)),
            ..Default::default()
        }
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
            ("USB Wi-Fi gone", usb_gone, Some(wifi), false, Some(Observer)),
            ("link_down after a driver reset", assoc_lost, Some(wifi), true, Some(Observer)),
            ("Wi-Fi lost association, no reset", assoc_lost, Some(wifi), false, Some(Network)),
            ("path fine", ok, Some(wifi), false, None),
        ];
        for (case, p, v, reset, want) in rows {
            let mut il = live("p0", &p, t(100));
            let events: VecDeque<_> = reset.then(|| reset_at("p0", t(98))).into_iter().collect();
            step(&mut il, v, &events, t(160));
            assert_eq!(il.open_run.map(|r| r.origin), want, "{case}");
        }
    }

    #[test]
    fn a_network_run_after_our_speed_test_starts_when_the_test_ends() {
        let mut il = live("wlo1", &Path { own: true, ..WIFI_BAD }, t(100));
        let v = Some(LiveVerdict::new(Verdict::SinglePath, true));
        step(&mut il, v, &VecDeque::new(), t(100));
        assert_eq!(il.open_run, Some(OpenRun { since: t(100), origin: RunOrigin::OwnLoad }));
        il.last.as_mut().unwrap().speedtest_active = false;
        step(&mut il, v, &VecDeque::new(), t(130));
        step(&mut il, v, &VecDeque::new(), t(131));
        assert_eq!(il.open_run, Some(OpenRun { since: t(130), origin: RunOrigin::Network }), "the run starts at the end of the test");
    }

    #[test]
    fn a_wired_path_takes_part_only_for_a_short_time_after_it_lost_carrier() {
        let plugged =
            Path { role: IfaceRole::Ethernet, state: PathState::LinkDown, present: true, carrier: true, own: false, had_link: true };
        let mut il = live("eth0", &plugged, t(100));
        let v = Some(LiveVerdict::new(Verdict::WiredProblem, false));
        step(&mut il, v, &VecDeque::new(), t(100));
        il.last.as_mut().unwrap().link.carrier = false;
        step(&mut il, v, &VecDeque::new(), t(101));
        assert_eq!(il.open_run.map(|r| r.origin), Some(RunOrigin::Network), "just unplugged: in the verdict");
        step(&mut il, v, &VecDeque::new(), t(100 + classify::limits::WIRED_LINK_LOSS_WINDOW_S + 5));
        assert_eq!(il.open_run.map(|r| r.origin), Some(RunOrigin::NotInVerdict), "unplugged for long: out of the verdict");
    }

    #[test]
    fn a_driver_reset_long_before_the_run_does_not_explain_it() {
        let mut il = live("wlo1", &WIFI_BAD, t(100));
        let events: VecDeque<_> = [reset_at("wlo1", t(100 - limits::RESET_BEFORE_S - 1))].into();
        step(&mut il, Some(LiveVerdict::new(Verdict::WifiProblem, false)), &events, t(110));
        assert_eq!(il.open_run.map(|r| r.origin), Some(RunOrigin::Network));
    }
}
