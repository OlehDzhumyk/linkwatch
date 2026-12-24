//! Task 0427a: the outage trigger carries the paths, the live verdict and `network_caused`.

use super::*;
use crate::model::{Envelope, EventKind, HostAlertKind, LiveVerdict, Record, Verdict};
use chrono::TimeZone;

fn t(s: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap() + TimeDelta::seconds(s)
}

fn failing(v: Verdict) -> LiveVerdict {
    LiveVerdict::new(v, false)
}

fn go() -> RunFacts {
    RunFacts { readiness: Some(StartReadiness::Go), host_alerts: Vec::new() }
}

#[test]
fn a_healthy_canary_and_a_layer_make_a_network_caused_trigger() {
    let mut b = BundleTask::default();
    b.see(failing(Verdict::RouterProblem), ["eth0".to_owned(), "wlo1".to_owned()]);
    b.see(failing(Verdict::WifiProblem), ["wlo1".to_owned()]);
    b.see(failing(Verdict::AllOk), ["eth9".to_owned()]);
    let tr = b.finish(t(0), t(30), &go()).unwrap();
    assert_eq!(tr.paths, ["eth0", "wlo1"], "only failing ticks give paths");
    assert_eq!(tr.network_caused, Some(true));
    let live = tr.live.unwrap();
    assert_eq!((live.verdict, live.network_caused), (Some(Verdict::WifiProblem), Some(true)), "the verdict at the end");
    assert_eq!(live.canary.map(|c| c.healthy), Some(true));
    assert!(b.finish(t(100), t(130), &go()).unwrap().paths.is_empty(), "the next incident starts empty");
}

#[test]
fn a_host_stall_or_a_near_host_alert_makes_it_not_network_caused() {
    let mut b = BundleTask::default();
    b.see(failing(Verdict::InternetProblem), ["wlo1".to_owned()]);
    let mut stall = LiveVerdict::new(Verdict::AllOk, false);
    stall.host_stalled = true;
    b.see(stall, Vec::new());
    let tr = b.finish(t(0), t(30), &go()).unwrap();
    assert_eq!(tr.network_caused, Some(false));
    assert_eq!(tr.live.unwrap().canary.and_then(|c| c.reason).as_deref(), Some("host_stalled"));

    let mut b = BundleTask::default();
    b.see(failing(Verdict::InternetProblem), ["wlo1".to_owned()]);
    let alert = RunFacts { readiness: Some(StartReadiness::Go), host_alerts: vec![t(40)] };
    assert_eq!(b.finish(t(0), t(30), &alert).unwrap().network_caused, Some(false), "an alert 10 s after the end is near");
}

/// Task 0219 r3 f1: `vpn_down` at the onset of an outage (a tunnel that dropped with the line) and
/// `ac_power_back` near it are records only: the outage stays network-caused, the canary healthy.
/// A driver reset at the same time still blames the host.
#[test]
fn the_host_state_alerts_of_part_a_do_not_change_network_caused() {
    for (alert, want) in [
        (HostAlertKind::VpnDown, Some(true)),
        (HostAlertKind::VpnUp, Some(true)),
        (HostAlertKind::AcPowerLost, Some(true)),
        (HostAlertKind::AcPowerBack, Some(true)),
        (HostAlertKind::DriverReset, Some(false)),
        // Task 0220 r1 f1: a weak sign at the end of an AP-reboot outage must not blame the host.
        (HostAlertKind::DriverResetSoft, Some(true)),
    ] {
        let live = Live::new();
        live.update(|s| s.readiness = Some(StartReadiness::Go));
        written(&live, 0, EventKind::host_alert(alert, "d", None));
        let mut b = BundleTask::default();
        b.see(failing(Verdict::InternetProblem), ["wlo1".to_owned()]);
        let tr = b.finish(t(0), t(30), &run_facts(&live)).unwrap();
        assert_eq!(tr.network_caused, want, "{}", alert.as_str());
        assert_eq!(tr.live.unwrap().canary.map(|c| c.healthy), Some(want == Some(true)), "{}", alert.as_str());
    }
}

/// Task 0481 f6 (0461 r1 f6): the readiness comes from `LiveSnapshot::readiness`, the value that
/// the tick reads too, not from the event ring (2000 events: a long session loses the event, and
/// the bundle would say unknown while the alert of the same outage has a mark). Host alerts come
/// from their own list, and a new session starts with an empty one, as its event list (task 0753).
#[test]
fn the_run_facts_come_from_the_live_readiness_and_the_host_alerts_of_the_session() {
    let live = Live::new();
    assert!(run_facts(&live).readiness.is_none(), "no readiness: unknown");
    live.update(|s| s.readiness = Some(StartReadiness::GoWithCaveats));
    written(&live, 5, reset());
    let f = run_facts(&live);
    assert_eq!((f.readiness, f.host_alerts), (Some(StartReadiness::GoWithCaveats), vec![t(5)]));
    live.update(|s| *s = lw_live::LiveSnapshot::default()); // what the run does when it opens a session
    assert!(run_facts(&live).host_alerts.is_empty());
}

fn written(live: &Live, s: i64, kind: EventKind) {
    let env = Envelope { v: 1, run: "r".into(), seq: 0, ts: t(s), mono_ns: 0, rec: Record::Event(kind) };
    crate::store::Sink::written(live, std::sync::Arc::new(env));
}

fn reset() -> EventKind {
    EventKind::host_alert(HostAlertKind::DriverReset, "d", None)
}

/// The mark of an outage from 0 s to `end` with the facts of `live`: its health and its cause.
fn outage(live: &Live, end: i64) -> (Option<bool>, Option<bool>) {
    let mut b = BundleTask::default();
    b.see(failing(Verdict::InternetProblem), ["wlo1".to_owned()]);
    let tr = b.finish(t(0), t(end), &run_facts(live)).unwrap();
    (tr.live.and_then(|l| l.canary).map(|c| c.healthy), tr.network_caused)
}

/// Task 0753: other events fill the shared list; the host alert in the outage still blames the host.
#[test]
fn a_flood_of_other_events_does_not_hide_a_host_alert() {
    let live = Live::new();
    live.update(|s| s.readiness = Some(StartReadiness::Go));
    written(&live, 10, reset());
    for _ in 0..=crate::live::EVENTS_KEPT {
        written(&live, 20, EventKind::Note { text: "n".into() });
    }
    assert_eq!(run_facts(&live).host_alerts, vec![t(10)]);
    assert_eq!(outage(&live, 30), (Some(false), Some(false)), "never a healthy canary");
}

/// Task 0753: the host alerts flood their own list. An outage whose first alerts left the full
/// list, and one that a flood follows until the mark is read, are never healthy.
#[test]
fn a_flood_of_host_alerts_never_makes_the_canary_healthy() {
    let live = Live::new();
    live.update(|s| s.readiness = Some(StartReadiness::Go));
    let end = 60 * lw_live::HOST_ALERTS_KEPT as i64;
    (0..=end + 60).for_each(|s| written(&live, s, reset()));
    let facts = run_facts(&live);
    assert_eq!(facts.host_alerts.len(), lw_live::HOST_ALERTS_KEPT);
    assert!(!facts.host_alerts.contains(&t(0)), "the list is full and lost its oldest time");
    assert_eq!(outage(&live, end), (Some(false), Some(false)));

    let live = Live::new();
    live.update(|s| s.readiness = Some(StartReadiness::Go));
    written(&live, 10, reset());
    for i in 0..=2 * lw_live::HOST_ALERTS_KEPT as i64 {
        written(&live, 50 + i % 40, reset());
    }
    assert_eq!(outage(&live, 30), (Some(false), Some(false)), "the alert at 10 s stays");
}

/// Task 0753: an alert outside the near window does not count, and a clock step back after the
/// alert does not remove it.
#[test]
fn an_old_host_alert_does_not_count_and_a_clock_step_keeps_a_near_one() {
    let live = Live::new();
    live.update(|s| s.readiness = Some(StartReadiness::Go));
    written(&live, -31, reset());
    assert_eq!(outage(&live, 30), (Some(true), Some(true)), "31 s before the outage");
    written(&live, 10, reset());
    (-3600..-3500).for_each(|s| written(&live, s, reset()));
    assert_eq!(outage(&live, 30), (Some(false), Some(false)));
}
