//! Task 0496 (release arch review A, f1 and f2): a host suspend explains only the recovery after
//! resume, and Wi-Fi power save explains a drop only when it was on at that drop. Through the
//! `Analyzer` and the headline, so a wrong layer or a hidden outage fails here.

use super::*;

/// A sample of `iface` in `state`; the gateway answers, so `wan_down` is a fault beyond it.
fn wan(iface: &str, role: IfaceRole, state: PathState) -> Record {
    let Record::Sample(mut s) = samp(iface, role, state, 2.0) else { unreachable!() };
    s.gw = Some(ProbeResult::ok(2.0));
    Record::Sample(s)
}

/// Both paths in `state` at second `sec`.
fn both(a: &mut Analyzer, sec: i64, state: PathState) {
    let t = t0() + Duration::seconds(sec);
    a.push(&env(t, wan("wlo1", IfaceRole::Wifi, state)));
    a.push(&env(t, wan("eth0", IfaceRole::Ethernet, state)));
}

/// Both paths fine for 100 s, then `wan_down` from `bad.start` to `bad.end`, then fine for 60 s.
/// The host sleeps over each `(from, to)` of `sleeps` (no samples; `SuspendGap` at `to`).
fn session(bad: std::ops::Range<i64>, sleeps: &[(i64, i64)]) -> Report {
    let mut a = Analyzer::new(Opts::default());
    for sec in 0..bad.end + 60 {
        if let Some(&(from, to)) = sleeps.iter().find(|(from, to)| (*from..*to).contains(&sec)) {
            if sec == from {
                let gap = EventKind::SuspendGap { secs: (to - from) as f64 };
                a.push(&env(t0() + Duration::seconds(to), Record::Event(gap)));
            }
            continue;
        }
        both(&mut a, sec, if bad.contains(&sec) { PathState::WanDown } else { PathState::Ok });
    }
    a.finish(&[])
}

/// f1 hard cases: the share of a suspend in an outage right after resume, both paths out or one
/// path alone. The suspend explains at most `SUSPEND_RECOVER_MAX_S` (30 s), and an outage longer
/// than that is never rounded up to the observer.
#[test]
fn the_suspend_dose_is_bounded_by_the_recovery_after_resume() {
    use Attribution::{HostAndNetwork, NetworkDespiteHost, ObserverConfirmed};
    // (outage s, attribution, host s, network s)
    let rows = [
        (10, ObserverConfirmed, 10.0, 0.0),
        (30, ObserverConfirmed, 30.0, 0.0),
        (31, HostAndNetwork, 30.0, 1.0),
        (100, HostAndNetwork, 30.0, 70.0),
        (1800, NetworkDespiteHost, 30.0, 1800.0),
    ];
    for (out_s, want, host_s, network_s) in rows {
        for (case, f) in [("both paths", both_out(wifi(out_s))), ("one path", wifi(out_s))] {
            let mut f = f;
            f.suspend_near = true;
            let r = attribute(&f);
            assert_eq!(r.attribution, want, "{case}, {out_s} s: {r:#?}");
            assert!(near(r.host_s, host_s) && near(r.network_s, network_s), "{case}, {out_s} s: {r:#?}");
        }
    }
}

/// f1: a suspend explains at most the recovery after resume (re-association and DHCP). A short
/// outage right after resume stays the observer's; a long one is a network incident, and its
/// headline is not "healthy".
#[test]
fn a_suspend_explains_only_the_recovery_after_resume() {
    // (case, outage after resume in s, observer)
    let rows = [("20 s after resume", 20, true), ("1800 s after resume", 1800, false)];
    for (case, out_s, observer) in rows {
        let r = session(400..400 + out_s, &[(100, 400)]);
        assert!(!r.episodes.is_empty(), "{case}");
        for e in &r.episodes {
            assert_eq!(e.finding.attribution.is_observer(), observer, "{case}: {e:#?}");
        }
        let h = crate::verdict::headline(&r, None);
        if observer {
            assert_eq!((r.network_incidents, h.code), (0, "all_ok_observer"), "{case}: {h:?}");
            continue;
        }
        assert_eq!(r.network_incidents, 1, "{case}: {:?}", r.incidents);
        assert_ne!(h.code, "all_ok_observer", "{case}: {h:?}");
        assert!(h.verdict.is_some_and(Verdict::names_failure), "{case}: {h:?}");
        let net_s: f64 = r.episodes.iter().map(|e| e.finding.network_s).sum::<f64>() / r.episodes.len() as f64;
        assert!(net_s >= (out_s - 30) as f64, "{case}: network {net_s} s of {out_s} s");
    }
}

/// f1: a 5 s suspend cuts a 1800 s outage in two. Neither part is the observer's.
#[test]
fn a_short_suspend_inside_a_long_outage_hides_neither_part() {
    let r = session(100..1900, &[(1000, 1005)]);
    assert!(r.episodes.len() >= 2, "{:#?}", r.episodes);
    for e in &r.episodes {
        assert!(e.is_network_caused(), "{e:#?}");
    }
    assert_ne!(crate::verdict::headline(&r, None).code, "all_ok_observer");
}

/// One hour, `wlo1` and a cable that stays fine. A Wi-Fi station record every 30 s says power
/// save `ps(sec)` (`None`: not known). `wlo1` drops for 2 s at each second of `drops`.
fn power_save_session(ps: impl Fn(i64) -> Option<bool>, drops: &[i64]) -> Report {
    let mut a = Analyzer::new(Opts::default());
    for sec in 0..3600 {
        let t = t0() + Duration::seconds(sec);
        if sec % 30 == 0 {
            let w = WifiStation { iface: "wlo1".into(), connected: true, power_save: ps(sec), ..Default::default() };
            a.push(&env(t, Record::Wifi(w)));
        }
        let down = drops.iter().any(|d| (*d..*d + 2).contains(&sec));
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, if down { PathState::LanDown } else { PathState::Ok }, 3.0)));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
    }
    a.finish(&[])
}

/// f2: power save explains a 2 s Wi-Fi drop only when a reading of that interface from 30 s
/// before the drop to its end says "on". On in the first 10 minutes only (the owner turned it
/// off), the later drops are Wi-Fi drops, and the headline names Wi-Fi.
#[test]
fn power_save_explains_a_drop_only_when_it_was_on_at_that_drop() {
    let drops = [1200, 1800, 2400, 3000];
    // (case, power save at second s, observer)
    type Row<'a> = (&'a str, &'a dyn Fn(i64) -> Option<bool>, bool);
    let rows: [Row; 5] = [
        ("on in the first 10 min only", &|s| Some(s < 600), false),
        ("on the whole hour", &|_| Some(true), true),
        ("off in each window, on outside", &|s| Some(drops.iter().all(|d| !(d - 30..=d + 2).contains(&s))), false),
        ("one reading on in each window", &|s| Some(drops.iter().any(|d| s == d - 30)), true),
        ("never known", &|_| None, false),
    ];
    for (case, ps, observer) in rows {
        let r = power_save_session(ps, &drops);
        assert_eq!(r.episodes.len(), drops.len(), "{case}: {:#?}", r.episodes);
        for e in &r.episodes {
            assert_eq!(e.finding.attribution.is_observer(), observer, "{case}: {e:#?}");
        }
        if !observer {
            assert_eq!(r.incidents.get("wifi_problem"), Some(&4), "{case}: {:?}", r.incidents);
            assert_eq!(crate::verdict::headline(&r, None).code, "wifi", "{case}");
        }
    }
}
