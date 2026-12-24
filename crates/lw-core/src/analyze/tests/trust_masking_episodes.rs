//! Observer trust, session-wide blinds (masking), episode state rules.
use super::*;

#[test]
fn observer_trust_levels() {
    let clean = observer_trust(&TrustInputs { host_samples: 100, ..Default::default() });
    assert_eq!(clean.level, TrustLevel::Clean);
    assert!(clean.reasons.is_empty());
    let caution = observer_trust(&TrustInputs { overrun_pct: 0.3, observer_incidents: 2, host_samples: 100, ..Default::default() });
    assert_eq!(caution.level, TrustLevel::Caution);
    assert_eq!(caution.reasons.iter().map(|m| m.code.as_str()).collect::<Vec<_>>(), ["t_overrun", "t_observer_incidents"]);
    let polluted = observer_trust(&TrustInputs { power_save_ifaces: vec!["wlo1".into()], clock_unsynced: true, ..Default::default() });
    assert_eq!(polluted.level, TrustLevel::Polluted);
    assert_eq!(polluted.reasons[0].code, "t_power_save");
    assert_eq!(polluted.reasons[1].code, "t_ntp");
    let thr = observer_trust(&TrustInputs { throttled_samples: 20, host_samples: 100, ..Default::default() });
    assert_eq!(thr.level, TrustLevel::Polluted);
}

#[test]
fn fs_b04_late_ticks_lower_observer_trust_in_report() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..200 {
        let mut r = samp("wlo1", IfaceRole::Wifi, PathState::Ok, 3.0);
        if let Record::Sample(s) = &mut r {
            s.overrun = i % 50 == 0;
        }
        a.push(&env(t0 + Duration::seconds(i), r));
    }
    let r = a.finish(&[]);
    assert_eq!(r.observer_trust.level, TrustLevel::Polluted, "{:?}", r.observer_trust);
}

// ---------- masking phase 2: session-wide blinds (section 10: M4, M6, M9, M10, M13) ----------

fn evening_start() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 20, 18, 5, 0).unwrap()
}

fn host_ps(on: bool) -> Record {
    let mut h = HostSample::default();
    h.wifi_power_save.insert("wlo1".into(), on);
    Record::Host(h)
}

fn blind_codes(r: &Report) -> Vec<&str> {
    r.session_blinds.iter().map(|b| b.msg.code.as_str()).collect()
}

fn ps_report(on_samples: i64, total: i64) -> Report {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..total {
        let t = t0 + Duration::seconds(i);
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, PathState::Ok, 3.0)));
        a.push(&env(t, host_ps(i < on_samples)));
    }
    a.finish(&[])
}

#[test]
fn m4_power_save_share_blinds_latency_only_above_five_percent() {
    let r = ps_report(10, 100);
    let b = r.session_blinds.iter().find(|b| b.msg.code == "sb_power_save").expect("blind");
    assert_eq!(b.element, attribution::Element::Latency);
    assert_eq!(b.by, attribution::BlindCause::PowerSave);
    assert!((b.share_pct - 10.0).abs() < 0.01);
    // Rule 2: 4 % is tolerated.
    let r = ps_report(4, 100);
    assert!(!blind_codes(&r).contains(&"sb_power_save"), "{:?}", r.session_blinds);
}

/// One path, 1000 ticks; ticks 500..505 fail beyond the router (`WanDown`). `isp_ok` is the ISP
/// hop result of every sample (`None`: no ISP probe).
fn wan_down_report(isp_ok: Option<bool>) -> Report {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..1000 {
        let state = if (500..505).contains(&i) { PathState::WanDown } else { PathState::Ok };
        let mut r = samp("eth0", IfaceRole::Ethernet, state, 1.0);
        if let Record::Sample(s) = &mut r {
            s.gw = Some(ProbeResult::ok(1.0));
            s.isp = isp_ok.map(|ok| if ok { ProbeResult::ok(9.0) } else { ProbeResult::fail("timeout") });
        }
        a.push(&env(t0 + Duration::seconds(i), r));
    }
    a.finish(&[])
}

/// One tick of `iface` in run `run`: the gateway answers, the ISP hop answers when `isp_ok`, and
/// the path fails beyond the router when `down`.
fn hop_tick(run: &str, sec: i64, (iface, role): (&str, IfaceRole), isp_ok: bool, down: bool) -> Envelope {
    let mut r = samp(iface, role, if down { PathState::WanDown } else { PathState::Ok }, 1.0);
    if let Record::Sample(s) = &mut r {
        s.gw = Some(ProbeResult::ok(1.0));
        s.isp = Some(if isp_ok { ProbeResult::ok(9.0) } else { ProbeResult::fail("timeout") });
    }
    let mut e = env(DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap(), r);
    e.run = run.into();
    e
}

const PATHS: [(&str, IfaceRole); 2] = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];

/// Task 0208 (a): hop A answers at 0..=50 s; discovery notes hop B at 55 s; B never answers; the
/// paths `down` fail beyond the router at 100..=160 s. The hop answered once, but not for the outage.
fn hop_change_report(down: &[&str]) -> Report {
    let mut a = Analyzer::new(Opts::default());
    for sec in 0..=170 {
        if sec == 55 {
            let text = super::hop::change_note(std::net::Ipv4Addr::new(198, 51, 100, 9), Some(std::net::Ipv4Addr::new(198, 51, 100, 1)));
            a.push(&env(DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap(), Record::Event(EventKind::Note { text })));
        }
        for p in PATHS {
            a.push(&hop_tick("r", sec, p, sec <= 50, down.contains(&p.0) && (100..=160).contains(&sec)));
        }
    }
    a.finish(&[])
}

/// Task 0208 (b): run `r1` of 1 h, the hop answers; run `r2` of 6 days, the hop never answers and
/// both paths fail beyond the router 30 times for 60 s. Between outages `r2` has a tick per minute.
fn two_runs_report() -> Report {
    const R2_S: i64 = 6 * 86_400;
    const OUTAGES: i64 = 30;
    let outage_at = |k: i64| 3_600 + 7_200 + k * (R2_S / OUTAGES);
    let down = |sec: i64| (0..OUTAGES).any(|k| (outage_at(k)..outage_at(k) + 60).contains(&sec));
    let mut secs: std::collections::BTreeSet<i64> = (3_600..3_600 + R2_S).step_by(60).collect();
    secs.extend((0..OUTAGES).flat_map(|k| outage_at(k)..outage_at(k) + 60));
    let mut a = Analyzer::new(Opts::default());
    for sec in (0..3_600).chain(secs) {
        for p in PATHS {
            let e = if sec < 3_600 { hop_tick("r1", sec, p, true, false) } else { hop_tick("r2", sec, p, false, down(sec)) };
            a.push(&e);
        }
    }
    a.finish(&[])
}

#[test]
fn m16_an_outage_beyond_the_router_with_the_isp_hop_unknown_blinds_the_line() {
    // Task 0201: no sample has an ISP probe, or the hop never answers. Task 0208: the hop answered,
    // but not in the run or after the hop change of the outage.
    // Task 0209: the text counts the outages (incidents, both paths at once are one) whose hop
    // was not known, and does not say "never found" when the hop answered at other times.
    let rows = [
        ("no ISP probe", wan_down_report(None), "1"),
        ("the hop never answers", wan_down_report(Some(false)), "1"),
        ("(a) a new hop that never answers", hop_change_report(&["wlo1", "eth0"]), "1"),
        ("(b) a run without answers", two_runs_report(), "30"),
    ];
    for (name, r, n) in &rows {
        assert!(r.episodes.iter().any(|e| e.state == PathState::WanDown), "{name}: {:#?}", r.episodes);
        let b = r
            .session_blinds
            .iter()
            .find(|b| b.msg.code == "sb_isp_hop_unknown")
            .unwrap_or_else(|| panic!("{name}: {:?}", r.session_blinds));
        assert_eq!(b.element, attribution::Element::Line, "{name}");
        assert_eq!(b.by, attribution::BlindCause::IspHopUnknown, "{name}");
        assert_eq!(b.msg.args.get("n").map(String::as_str), Some(*n), "{name}: {:?}", b.msg);
        let want = format!(
            "The ISP hop was not known during {n} outage(s) beyond the router: the line and the internet beyond it are not separated for them."
        );
        assert!(b.msg.text.starts_with(&want), "{name}: {}", b.msg.text);
        // Task 0250: M16 counts incidents, so it never counts more outages than there are.
        let incidents: u32 = r.incidents.values().sum();
        assert!(n.parse::<u32>().unwrap() <= incidents, "{name}: {n} > {incidents} incidents");
    }
    assert_eq!(rows[3].1.incidents.values().sum::<u32>(), 30, "(b): {:?}", rows[3].1.incidents);
    // The hop answered for the outage: line and internet are separated, no blind.
    assert!(!blind_codes(&wan_down_report(Some(true))).contains(&"sb_isp_hop_unknown"));
}

#[test]
fn m16_no_blind_without_a_failure_beyond_the_router() {
    let r = ps_report(0, 50);
    assert!(!blind_codes(&r).contains(&"sb_isp_hop_unknown"), "{:?}", r.session_blinds);
    // Task 0250 item 1: only Wi-Fi fails beyond the router and the cable is fine: the layer
    // verdict blames the Wi-Fi, so its `WanDown` is not an outage beyond the router.
    let r = hop_change_report(&["wlo1"]);
    assert!(r.episodes.iter().all(|e| e.cause == Verdict::WifiProblem), "{:#?}", r.episodes);
    assert!(!blind_codes(&r).contains(&"sb_isp_hop_unknown"), "{:?}", r.session_blinds);
}

#[test]
fn m9_monitor_gaps_are_one_session_blind_with_total_seconds() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..200 {
        a.push(&env(t0 + Duration::seconds(i), samp("wlo1", IfaceRole::Wifi, PathState::Ok, 3.0)));
    }
    a.push(&env(t0 + Duration::seconds(50), Record::Event(EventKind::SuspendGap { secs: 40.0 })));
    a.push(&env(
        t0 + Duration::seconds(100),
        Record::Event(EventKind::Start { version: "x".into(), gap_s: Some(20.0), boot_id: "b".into(), prev_boot_id: None }),
    ));
    // A gap of 5 s or less is not a gap.
    a.push(&env(
        t0 + Duration::seconds(150),
        Record::Event(EventKind::Start { version: "x".into(), gap_s: Some(3.0), boot_id: "b".into(), prev_boot_id: None }),
    ));
    let r = a.finish(&[]);
    let b = r.session_blinds.iter().find(|b| b.msg.code == "sb_monitor_gap").expect("blind");
    assert_eq!(b.by, attribution::BlindCause::MonitorGap);
    assert_eq!(b.msg.args.get("secs").map(String::as_str), Some("60"), "{b:?}");
    // No gaps: no blind.
    let r = ps_report(0, 50);
    assert!(r.session_blinds.is_empty(), "{:?}", r.session_blinds);
}

#[test]
fn m10_polluted_observer_caps_confidence_and_adds_one_blind() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let build = |late: bool| {
        let mut a = Analyzer::new(Opts::default());
        for i in 0..300 {
            let t = t0 + Duration::seconds(i);
            let bad = (100..130).contains(&i);
            // Both paths fail together: a line problem, the strongest network verdict.
            let st = if bad { PathState::IspDown } else { PathState::Ok };
            let mut w = samp("wlo1", IfaceRole::Wifi, st, 3.0);
            if let Record::Sample(s) = &mut w {
                s.overrun = late && i % 20 == 0 && !bad;
            }
            a.push(&env(t, router_answers(w)));
            a.push(&env(t, router_answers(samp("eth0", IfaceRole::Ethernet, st, 1.0))));
        }
        a.finish(&[])
    };
    let clean = build(false);
    let polluted = build(true);
    assert_eq!(polluted.observer_trust.level, TrustLevel::Polluted);
    assert_eq!(blind_codes(&polluted).iter().filter(|c| **c == "sb_observer_polluted").count(), 1);
    let c = clean.episodes.iter().map(|e| e.finding.confidence).max().unwrap();
    assert!(c > attribution::Confidence::Medium, "baseline must be high for the cap to show: {c:?}");
    assert!(polluted.episodes.iter().all(|e| e.finding.confidence <= attribution::Confidence::Medium));
    assert!(!blind_codes(&clean).contains(&"sb_observer_polluted"));
}

fn evening_report(self_share_pct: i64, speed_tests: i64) -> Report {
    let t0 = evening_start();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..1000 {
        let mut r = samp("wlo1", IfaceRole::Wifi, PathState::Ok, 3.0);
        if let Record::Sample(s) = &mut r
            && i % 100 < self_share_pct
        {
            s.rx_delta = Some(5_000_000);
        }
        a.push(&env(t0 + Duration::seconds(i), r));
    }
    for k in 0..speed_tests {
        let res = SpeedResult {
            iface: "wlo1".into(),
            url: "u".into(),
            bytes: 1,
            secs: 1.0,
            mbps: Some(50.0),
            mbps_all: None,
            warmup_excluded_s: None,
            err: None,
            tcp: None,
        };
        a.push(&env(t0 + Duration::seconds(k * 10), Record::Speed(res)));
    }
    a.finish(&[])
}

#[test]
fn m13_evening_self_traffic_blinds_isp_from_ten_percent() {
    let r = evening_report(30, 0);
    let b = r.session_blinds.iter().find(|b| b.msg.code == "sb_self_traffic").expect("blind");
    assert_eq!((b.element, b.by), (attribution::Element::Isp, attribution::BlindCause::SelfTraffic));
    assert!(b.share_pct >= 25.0 && b.share_pct <= 35.0, "{}", b.share_pct);
    // Rule 2: 5 % is tolerated.
    let r = evening_report(5, 0);
    assert!(!blind_codes(&r).contains(&"sb_self_traffic"), "{:?}", r.session_blinds);
}

#[test]
fn m6_frequent_evening_speed_tests_blind_isp_and_rare_ones_do_not() {
    // 1000 s of evening, 3 tests: far more often than every 2 h.
    let r = evening_report(0, 3);
    let b = r.session_blinds.iter().find(|b| b.msg.code == "sb_own_speed_tests").expect("blind");
    assert_eq!((b.element, b.by), (attribution::Element::Isp, attribution::BlindCause::OwnSpeedTests));
    // Rule 2: one test, or none, blinds nothing.
    assert!(!blind_codes(&evening_report(0, 1)).contains(&"sb_own_speed_tests"));
    assert!(evening_report(0, 0).session_blinds.is_empty());
}

#[test]
fn short_power_save_is_caution_not_polluted() {
    let short = observer_trust(&TrustInputs {
        power_save_ifaces: vec!["wlo1".into()],
        power_save_pct: Some(2.0),
        host_samples: 100,
        ..Default::default()
    });
    assert_eq!(short.level, TrustLevel::Caution, "{short:?}");
    let long = observer_trust(&TrustInputs {
        power_save_ifaces: vec!["wlo1".into()],
        power_save_pct: Some(40.0),
        host_samples: 100,
        ..Default::default()
    });
    assert_eq!(long.level, TrustLevel::Polluted, "{long:?}");
}

#[test]
fn tie_between_states_picks_the_nearest_failure() {
    // One episode: 1 tick internet down, 1 tick gateway down (merged by the gap rule).
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..60 {
        let st = match i {
            30 => PathState::WanDown,
            32 => PathState::LanDown,
            _ => PathState::Ok,
        };
        a.push(&env(t0 + Duration::seconds(i), samp("wlo1", IfaceRole::Wifi, st, 3.0)));
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    assert_eq!(r.episodes[0].state, PathState::LanDown);
}

#[test]
fn router_reboot_is_named_by_the_dead_gateway_not_the_long_reconnect() {
    // 40 ticks gateway down, then 41 ticks WAN down while the router reconnects.
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..200 {
        let st = match i {
            50..90 => PathState::LanDown,
            90..131 => PathState::WanDown,
            _ => PathState::Ok,
        };
        a.push(&env(t0 + Duration::seconds(i), samp("wlo1", IfaceRole::Wifi, st, 3.0)));
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    assert_eq!(r.episodes[0].state, PathState::LanDown);
}

#[test]
fn short_blip_of_a_nearer_state_does_not_rename_a_long_outage() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..200 {
        let st = match i {
            50 => PathState::LanDown,
            51..131 => PathState::WanDown,
            _ => PathState::Ok,
        };
        a.push(&env(t0 + Duration::seconds(i), samp("wlo1", IfaceRole::Wifi, st, 3.0)));
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    assert_eq!(r.episodes[0].state, PathState::WanDown);
}

// ---------- long Degraded is a finding (R8) ----------

/// One path, `n` ticks of one second; `degraded(i)` says whether tick `i` is `Degraded`.
fn one_path_report(n: i64, degraded: impl Fn(i64) -> bool, own_load: impl Fn(i64) -> bool) -> Report {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..n {
        let st = if degraded(i) { PathState::Degraded } else { PathState::Ok };
        let mut rec = samp("wlo1", IfaceRole::Wifi, st, 3.0);
        if let Record::Sample(s) = &mut rec {
            s.speedtest_active = own_load(i);
        }
        a.push(&env(t0 + Duration::seconds(i), rec));
    }
    a.finish(&[])
}

fn degraded_msg(r: &Report) -> Option<&Msg> {
    r.findings_msg.iter().find(|m| m.code == "f_degraded")
}

#[test]
fn degraded_thresholds_cover_run_and_share() {
    use super::limits::*;
    let t = 1.0;
    // Nothing degraded, or no ticks: never a finding.
    assert!(!degraded_is_finding(0, 1000, t, 0.0));
    assert!(!degraded_is_finding(10, 0, t, 10.0));
    // The run rule alone: five unbroken minutes in a very long session.
    assert!(degraded_is_finding(300, 100_000, t, DEGRADED_RUN_S));
    assert!(!degraded_is_finding(299, 100_000, t, DEGRADED_RUN_S - 1.0));
    // The share rule: 5 % of the ticks and at least one minute in total.
    assert!(degraded_is_finding(100, 2000, t, 20.0));
    assert!(!degraded_is_finding(99, 2000, t, 20.0), "4.95 % is below the share");
    assert!(!degraded_is_finding(5, 100, t, 5.0), "5 % of a short session is only 5 s");
    assert!(degraded_is_finding(60, 1000, t, 20.0), "6 % and one minute");
    // The tick length counts: 12 ticks of 5 s are one minute.
    assert!(degraded_is_finding(12, 100, 5.0, 10.0));
}

#[test]
fn degraded_run_tracking_breaks_on_a_good_tick_and_on_a_gap() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let tick = Duration::seconds(1);
    let mut d = DegradedAcc::default();
    for i in 0..10 {
        d.feed(t0 + Duration::seconds(i), true, 5, tick);
    }
    assert_eq!((d.ticks, d.longest_s), (10, 10.0));
    d.feed(t0 + Duration::seconds(10), false, 5, tick);
    for i in 11..14 {
        d.feed(t0 + Duration::seconds(i), true, 5, tick);
    }
    assert_eq!((d.ticks, d.longest_s), (13, 10.0), "the good tick ended the first run");
    // A gap longer than the merge gap starts a new run even without a good tick.
    for i in 100..105 {
        d.feed(t0 + Duration::seconds(i), true, 5, tick);
    }
    assert_eq!(d.longest_s, 10.0);
    d.feed(t0 + Duration::seconds(105), true, 5, tick);
    for i in 106..120 {
        d.feed(t0 + Duration::seconds(i), true, 5, tick);
    }
    assert_eq!(d.longest_s, 20.0, "run 100..120");
}

#[test]
fn a_long_degraded_run_is_a_finding_and_not_an_incident() {
    // 400 s of Degraded in one hour: 11 % of the ticks and a run above five minutes.
    let r = one_path_report(3600, |i| (1000..1400).contains(&i), |_| false);
    let m = degraded_msg(&r).unwrap_or_else(|| panic!("{:?}", r.findings_msg));
    assert_eq!(m.args.get("pct").map(String::as_str), Some("11"));
    assert_eq!(m.args.get("total").map(String::as_str), Some("7"));
    assert_eq!(m.args.get("run").map(String::as_str), Some("7"));
    assert!(r.findings.iter().any(|f| f.contains("degraded") && f.contains("not an outage")));
    // It is not an episode: no incident, no cause, availability stays at 100 %.
    assert!(r.episodes.is_empty(), "{:?}", r.episodes);
    assert_eq!((r.network_incidents, r.observer_incidents, r.load_incidents), (0, 0, 0));
    assert!(r.incidents.is_empty());
    assert_eq!(r.ifaces[0].availability_pct, 100.0);
    assert_eq!((r.ifaces[0].degraded_ticks, r.ifaces[0].degraded_longest_s), (400, 400.0));
}

#[test]
fn a_high_share_of_short_degraded_runs_is_a_finding() {
    // Ten runs of 20 s in one hour: no run reaches five minutes, but 5.6 % of the ticks.
    let r = one_path_report(3600, |i| i % 360 < 20, |_| false);
    assert!(degraded_msg(&r).is_some(), "{:?}", r.findings_msg);
    assert!(r.ifaces[0].degraded_longest_s <= 20.0);
}

#[test]
fn one_five_minute_run_in_a_long_session_is_a_finding() {
    let r = one_path_report(36_000, |i| (5000..5300).contains(&i), |_| false);
    assert!(degraded_msg(&r).is_some(), "{:?}", r.findings_msg);
}

#[test]
fn a_short_degraded_blip_is_not_a_finding() {
    let r = one_path_report(3600, |i| (1000..1030).contains(&i), |_| false);
    assert!(degraded_msg(&r).is_none(), "{:?}", r.findings_msg);
    // The ticks are still counted in the report.
    assert_eq!(r.ifaces[0].degraded_ticks, 30);
}

#[test]
fn degraded_during_the_monitors_own_load_is_not_counted() {
    // A speed test saturates the line: latency rises by design.
    let r = one_path_report(3600, |i| (1000..1400).contains(&i), |i| (1000..1400).contains(&i));
    assert!(degraded_msg(&r).is_none(), "{:?}", r.findings_msg);
    assert_eq!(r.ifaces[0].degraded_ticks, 0);
}

// ---------- onset state (R8) ----------

/// Wi-Fi fails as WAN down for 4 s, then the router stops answering for 8 s (cable fine).
/// WAN down has a third of the bad ticks, so it is the onset (a 2 s start would be noise).
fn moving_failure_report() -> Report {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..60 {
        let w = match i {
            20..24 => PathState::WanDown,
            24..32 => PathState::LanDown,
            _ => PathState::Ok,
        };
        a.push(&env(t0 + Duration::seconds(i), samp("wlo1", IfaceRole::Wifi, w, 3.0)));
        a.push(&env(t0 + Duration::seconds(i), samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
    }
    a.finish(&[])
}

#[test]
fn episode_keeps_the_first_bad_state_next_to_the_naming_state() {
    let r = moving_failure_report();
    assert_eq!(r.episodes.len(), 1, "{:?}", r.episodes);
    assert_eq!((r.episodes[0].onset_state, r.episodes[0].state), (PathState::WanDown, PathState::LanDown));
    let json = serde_json::to_value(&r.episodes[0]).unwrap();
    assert_eq!(json["onset_state"], "wan_down");
    assert_eq!(json["state"], "lan_down");
}

#[test]
fn markdown_shows_the_onset_only_when_it_differs_from_the_state() {
    let mut r = moving_failure_report();
    let md = to_markdown(&r);
    assert!(md.contains("lan_down (started as wan_down)"), "{md}");
    r.episodes[0].onset_state = r.episodes[0].state;
    let md = to_markdown(&r);
    assert!(!md.contains("started as"), "{md}");
    assert!(md.contains("| lan_down |"), "{md}");
}

// ---------- one "ISP hop known" rule (live, --reclassify and analyzer) ----------

/// A sample of `samp` with a router answer and an ISP-hop result: `Some(true)` answered,
/// `Some(false)` timed out.
fn samp_isp(iface: &str, role: IfaceRole, state: PathState, isp_ok: Option<bool>) -> Record {
    let Record::Sample(mut s) = samp(iface, role, state, 3.0) else { unreachable!("samp gives a sample") };
    s.isp = isp_ok.map(|ok| if ok { ProbeResult::ok(9.0) } else { ProbeResult::fail("timeout") });
    router_answers(Record::Sample(s))
}

/// Both paths lose the internet for 20 s, recorded as `down`. `isp(i)` is the ISP-hop result of
/// tick `i`. Returns the two episodes.
fn joint_outage(down: PathState, isp: impl Fn(i64) -> Option<bool>) -> Vec<Episode> {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..100 {
        let st = if (40..60).contains(&i) { down } else { PathState::Ok };
        a.push(&env(t0 + Duration::seconds(i), samp_isp("wlo1", IfaceRole::Wifi, st, isp(i))));
        a.push(&env(t0 + Duration::seconds(i), samp_isp("eth0", IfaceRole::Ethernet, st, isp(i))));
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 2, "{:#?}", r.episodes);
    assert_eq!(r.episodes[0].cause, r.episodes[1].cause);
    r.episodes
}

fn joint_wan_outage_cause(isp: impl Fn(i64) -> Option<bool>) -> Verdict {
    joint_outage(PathState::WanDown, isp)[0].cause
}

#[test]
fn a_recorded_isp_down_before_the_hop_answered_is_wan_down() {
    // An older version counted a configured hop as known from the first tick and recorded
    // `isp_down` although the hop never answered. That is no evidence against the line.
    let unseen: [fn(i64) -> Option<bool>; 3] = [|_| Some(false), |_| None, |i| (i >= 60).then_some(true)];
    for isp in unseen {
        let eps = joint_outage(PathState::IspDown, isp);
        for ep in &eps {
            assert_eq!(ep.cause, Verdict::UpstreamProblem, "{ep:#?}");
            assert_eq!((ep.state, ep.onset_state), (PathState::WanDown, PathState::WanDown), "{ep:#?}");
        }
    }
    // The hop answered before the outage: the recorded `isp_down` is evidence.
    let eps = joint_outage(PathState::IspDown, |i| Some(i < 40));
    assert_eq!((eps[0].cause, eps[0].state), (Verdict::LineProblem, PathState::IspDown));
}

#[test]
fn an_isp_hop_that_never_answered_is_not_known() {
    // The samples carry an `isp` result, but it is a timeout every time (DOCSIS first hop).
    // Live and `--reclassify` call this `wan_down`; the analyzer must not call it
    // `internet_problem` as if the hop were known, nor `line_problem` without seeing the hop.
    assert_eq!(joint_wan_outage_cause(|_| Some(false)), Verdict::UpstreamProblem);
    // No `isp` field at all: also not known.
    assert_eq!(joint_wan_outage_cause(|_| None), Verdict::UpstreamProblem);
}

#[test]
fn an_isp_hop_that_answered_once_is_known_for_the_rest_of_the_run() {
    // It answers before the outage (40..60) and in the last 8 of its 20 ticks. It is known in all of them.
    assert_eq!(joint_wan_outage_cause(|i| Some(!(40..52).contains(&i))), Verdict::InternetProblem);
}

// ---------- cross_path sees the paths that are still fine (3+ paths) ----------

/// Two Wi-Fi adapters and one cable. `wifi1` and `wifi2` are the states of the adapters at tick
/// `i`; the cable is `Ok`.
fn three_path_report(wifi1: impl Fn(i64) -> PathState, wifi2: impl Fn(i64) -> PathState) -> Report {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..120 {
        let t = t0 + Duration::seconds(i);
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, wifi1(i), 3.0)));
        a.push(&env(t, samp("wlo2", IfaceRole::Wifi, wifi2(i), 3.0)));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
    }
    a.finish(&[])
}

#[test]
fn two_wifi_adapters_down_with_a_good_cable_are_a_wifi_problem() {
    let down = |i: i64| if (50..70).contains(&i) { PathState::LanDown } else { PathState::Ok };
    let r = three_path_report(down, down);
    assert_eq!(r.episodes.len(), 2, "{:#?}", r.episodes);
    assert!(r.episodes.iter().all(|e| e.cause == Verdict::WifiProblem), "{:#?}", r.episodes);
    assert_eq!(r.incidents.get("wifi_problem"), Some(&1), "{:?}", r.incidents);
    assert_eq!(r.incidents.get("router_problem"), None, "{:?}", r.incidents);
}

#[test]
fn a_wifi_adapter_and_the_cable_down_next_to_a_good_wifi_adapter_are_mixed() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..120 {
        let t = t0 + Duration::seconds(i);
        let down = (50..70).contains(&i);
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, if down { PathState::LanDown } else { PathState::Ok }, 3.0)));
        a.push(&env(t, samp("wlo2", IfaceRole::Wifi, PathState::Ok, 3.0)));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, if down { PathState::IspDown } else { PathState::Ok }, 1.0)));
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 2, "{:#?}", r.episodes);
    assert!(r.episodes.iter().all(|e| e.cause == Verdict::Mixed), "{:#?}", r.episodes);
}

// ---------- a router reboot drops both links (same window rule as the live loop) ----------

/// Like `samp`, but the link has carrier, an address and a gateway unless the state is `LinkDown`.
fn samp_link(iface: &str, role: IfaceRole, state: PathState) -> Record {
    let Record::Sample(mut s) = samp(iface, role, state, 3.0) else { unreachable!("samp gives a sample") };
    if state != PathState::LinkDown {
        s.link = Some(LinkState {
            v6: Default::default(),
            present: true,
            up: true,
            carrier: true,
            ipv4: Some("192.0.2.10".parse().unwrap()),
            prefix_len: Some(24),
            gateway: Some("192.0.2.1".parse().unwrap()),
            rx_bytes: 0,
            tx_bytes: 0,
        });
    }
    Record::Sample(s)
}

/// 200 ticks of Wi-Fi and cable. `wifi(i)` and `cable(i)` give the state at tick `i`.
fn wifi_and_cable(wifi: impl Fn(i64) -> PathState, cable: impl Fn(i64) -> PathState) -> Report {
    wifi_and_cable_with_step(wifi, cable, None)
}

/// [`wifi_and_cable`]; `step_back` is `(tick, to)`: at that tick the clock of the cable's sample
/// reads `to` seconds, an earlier time (a clock step back), and goes on from the real time.
fn wifi_and_cable_with_step(wifi: impl Fn(i64) -> PathState, cable: impl Fn(i64) -> PathState, step_back: Option<(i64, i64)>) -> Report {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..200 {
        let t = t0 + Duration::seconds(i);
        a.push(&env(t, samp_link("wlo1", IfaceRole::Wifi, wifi(i))));
        a.push(&env(t, samp_link("eth0", IfaceRole::Ethernet, cable(i))));
        if let Some((at, to)) = step_back.filter(|(at, _)| *at == i) {
            a.push(&env(t0 + Duration::seconds(to), samp_link("eth0", IfaceRole::Ethernet, cable(at))));
        }
    }
    a.finish(&[])
}

#[test]
fn fs_a03_router_reboot_that_drops_both_links_is_a_router_problem() {
    // Wi-Fi disassociates for 40 s; the cable loses carrier at the same second and stays down 60 s.
    let r = wifi_and_cable(
        |i| if (100..140).contains(&i) { PathState::LinkDown } else { PathState::Ok },
        |i| if (100..160).contains(&i) { PathState::LinkDown } else { PathState::Ok },
    );
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    assert_eq!(r.episodes[0].cause, Verdict::RouterProblem);
    assert_eq!(r.incidents.get("router_problem"), Some(&1), "{:?}", r.incidents);
}

#[test]
fn a_clock_step_back_does_not_shorten_the_cable_span_without_link() {
    // The cable loses carrier at 100 s and is down to 160 s. The Wi-Fi drops at 102 s. At 150 s
    // one cable sample reads 101 s (the clock stepped back). The span without link must still
    // reach 160 s: a span cut at 102 s ends before the Wi-Fi episode and the cable is no witness.
    let wifi = |i: i64| if (102..140).contains(&i) { PathState::LinkDown } else { PathState::Ok };
    let cable = |i: i64| if (100..160).contains(&i) { PathState::LinkDown } else { PathState::Ok };
    for (name, step) in [("no step", None), ("clock step back", Some((150, 101)))] {
        let r = wifi_and_cable_with_step(wifi, cable, step);
        assert_eq!(r.episodes.len(), 1, "{name}: {:#?}", r.episodes);
        assert_eq!(r.episodes[0].cause, Verdict::RouterProblem, "{name}");
    }
}

#[test]
fn a_cable_unplugged_long_before_a_wifi_drop_is_not_a_router_problem() {
    // The cable goes down at 20 s and stays down; the Wi-Fi drop at 100 s is a single-path case.
    let r = wifi_and_cable(
        |i| if (100..140).contains(&i) { PathState::LinkDown } else { PathState::Ok },
        |i| if (20..160).contains(&i) { PathState::LinkDown } else { PathState::Ok },
    );
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    assert_eq!(r.episodes[0].cause, Verdict::SinglePath);
}

// ---------- onset state follows the noise rule ----------

/// One Wi-Fi path (cable fine): `lan` ticks of `LanDown`, then `wan` ticks of `WanDown`; an
/// optional single `LanDown` blip comes first when `lan == 1`.
fn lan_then_wan(lan: i64, wan: i64) -> Report {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..(lan + wan + 100) {
        let st = match i - 50 {
            d if d < 0 => PathState::Ok,
            d if d < lan => PathState::LanDown,
            d if d < lan + wan => PathState::WanDown,
            _ => PathState::Ok,
        };
        a.push(&env(t0 + Duration::seconds(i), samp("wlo1", IfaceRole::Wifi, st, 3.0)));
        a.push(&env(t0 + Duration::seconds(i), samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
    }
    a.finish(&[])
}

#[test]
fn a_one_tick_blip_before_the_failure_is_not_the_onset() {
    let r = lan_then_wan(1, 80);
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    assert_eq!((r.episodes[0].onset_state, r.episodes[0].state), (PathState::WanDown, PathState::WanDown));
    assert!(!to_markdown(&r).contains("started as"), "the onset equals the state, so no badge");
}

#[test]
fn a_real_first_state_is_the_onset() {
    let r = lan_then_wan(40, 41);
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    assert_eq!((r.episodes[0].onset_state, r.episodes[0].state), (PathState::LanDown, PathState::LanDown));
}
