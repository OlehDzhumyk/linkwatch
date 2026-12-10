//! Task 0502 (review 0496 r1 f1): a driver reset explains only the recovery after it (the adapter
//! comes back, re-associates and gets an address), as a suspend does. A long outage after a reset
//! is a network incident, also on a laptop with one Wi-Fi path and a resume.

use super::*;

/// The recovery bound of a driver reset (`DRIVER_RESET_RECOVER_MAX_S`).
const BOUND: u32 = 60;

/// A driver reset of this path 2 s before the start of an outage of `out_s` seconds.
fn reset(mut f: IncidentFacts) -> IncidentFacts {
    f.driver_reset = Some(DriverReset { offset_s: -2.0, cause: Some(HostAlertCause::IndexChange) });
    f
}

/// Hard cases: the dose of a driver reset at the limit, past it and long after it; alone, with a
/// path that stays fine, with a resume, and contradicted by another path that fails too.
#[test]
fn the_driver_reset_dose_is_bounded_by_the_recovery_after_it() {
    use Attribution::{HostAndNetwork, NetworkDespiteHost, ObserverConfirmed};
    let b = f64::from(BOUND);
    // (case, facts, attribution, host s, network s)
    type Row = (&'static str, IncidentFacts, Attribution, f64, f64);
    let suspend = |mut f: IncidentFacts| {
        f.suspend_near = true;
        f
    };
    let rows: Vec<Row> = vec![
        ("one path, 5 s", reset(wifi(5)), ObserverConfirmed, 5.0, 0.0),
        ("one path, at the limit", reset(wifi(BOUND)), ObserverConfirmed, b, 0.0),
        ("one path, limit + 1 s", reset(wifi(BOUND + 1)), HostAndNetwork, b, 1.0),
        ("one path, 1800 s", reset(wifi(1800)), NetworkDespiteHost, b, 1800.0),
        ("cable fine, at the limit", reset(eth_ok(wifi(BOUND))), ObserverConfirmed, b, 0.0),
        ("cable fine, limit + 1 s", reset(eth_ok(wifi(BOUND + 1))), HostAndNetwork, b, 1.0),
        ("cable fine, 1800 s", reset(eth_ok(wifi(1800))), NetworkDespiteHost, b, 1800.0),
        // Another path fails too: the reset is contradicted. Within the limit its own value still
        // grades the outage (one tick left to the network); past it the network has the outage.
        ("contradicted, 40 s", reset(both_out(wifi(40))), HostAndNetwork, 39.0, 1.0),
        ("contradicted, 1800 s", reset(both_out(wifi(1800))), NetworkDespiteHost, b, 1800.0),
        // A resume and a reset: the larger recovery counts, but never the whole long outage.
        ("resume, 20 s", reset(suspend(wifi(20))), ObserverConfirmed, 20.0, 0.0),
        ("resume, at the limit", reset(suspend(wifi(BOUND))), ObserverConfirmed, b, 0.0),
        ("resume, limit + 1 s", reset(suspend(wifi(BOUND + 1))), HostAndNetwork, b, 1.0),
        ("resume, 1800 s", reset(suspend(wifi(1800))), NetworkDespiteHost, b, 1800.0),
    ];
    for (case, f, want, host_s, network_s) in rows {
        let r = attribute(&f);
        assert_eq!(r.attribution, want, "{case}: {r:#?}");
        assert!(near(r.host_s, host_s) && near(r.network_s, network_s), "{case}: host {} network {}", r.host_s, r.network_s);
    }
}

/// One Wi-Fi path only (a laptop). Fine for 100 s; with `sleep`, the host sleeps to 400 s
/// (`SuspendGap` at 400 s). The driver of `wlo1` resets at the first bad tick, then `wan_down`
/// (the router answers) for `out_s` seconds, then fine for 60 s.
fn laptop(sleep: bool, out_s: i64) -> Report {
    let mut a = Analyzer::new(Opts::default());
    let at = |sec: i64| t0() + Duration::seconds(sec);
    let start = if sleep { 400 } else { 100 };
    if sleep {
        a.push(&env(at(400), Record::Event(EventKind::SuspendGap { secs: 300.0 })));
    }
    let alert = EventKind::host_alert(HostAlertKind::DriverReset, "ifindex 3 -> 7", Some("wlo1"));
    a.push(&env(at(start), Record::Event(alert)));
    for sec in (0..100).chain(start..start + out_s + 60) {
        let state = if (start..start + out_s).contains(&sec) { PathState::WanDown } else { PathState::Ok };
        let Record::Sample(mut s) = samp("wlo1", IfaceRole::Wifi, state, 3.0) else { unreachable!() };
        s.gw = Some(ProbeResult::ok(3.0));
        a.push(&env(at(sec), Record::Sample(s)));
    }
    a.finish(&[])
}

/// f1, the review row: one Wi-Fi path, a resume, a driver reset of `wlo1` at resume, then the ISP
/// is down for 1800 s. That is a network incident and its headline names a failure. A short outage
/// after the reset stays the observer's (one path: the headline is `single_clean`).
#[test]
fn a_driver_reset_at_resume_does_not_hide_a_long_isp_outage() {
    // (case, sleep, outage s, observer)
    let rows = [
        ("reset at resume, 20 s", true, 20, true),
        ("reset at resume, 1800 s", true, 1800, false),
        ("reset alone, 50 s", false, 50, true),
        ("reset alone, 1800 s", false, 1800, false),
    ];
    for (case, sleep, out_s, observer) in rows {
        let r = laptop(sleep, out_s);
        assert_eq!(r.episodes.len(), 1, "{case}: {:#?}", r.episodes);
        let e = &r.episodes[0];
        assert_eq!(e.finding.attribution.is_observer(), observer, "{case}: {e:#?}");
        let h = crate::verdict::headline(&r, None);
        if observer {
            // One path only: the observer has the incident, and the headline says "clean".
            assert_eq!((r.network_incidents, r.observer_incidents, h.code), (0, 1, "single_clean"), "{case}: {h:?}");
            continue;
        }
        assert_eq!(r.network_incidents, 1, "{case}: {:?}", r.incidents);
        assert_ne!(h.code, "single_clean", "{case}: {h:?}");
        assert!(h.verdict.is_some_and(Verdict::names_failure), "{case}: {h:?}");
        assert!(e.finding.network_s >= (out_s - i64::from(BOUND)) as f64, "{case}: {e:#?}");
    }
}
