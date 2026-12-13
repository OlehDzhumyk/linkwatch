//! Tests of the host readers against fake /proc and /sys text.

#[test]
fn chrony_tracking_reply_parses() {
    // Header (28 bytes) + tracking data (76 bytes), as sent by chronyd 4.x.
    let mut d = vec![0u8; 104];
    d[0] = 6;
    d[1] = 2;
    d[4..6].copy_from_slice(&33u16.to_be_bytes());
    d[6..8].copy_from_slice(&5u16.to_be_bytes());
    d[16..20].copy_from_slice(&77u32.to_be_bytes());
    d[28..32].copy_from_slice(&0xB97D_BE7Bu32.to_be_bytes());
    d[52..54].copy_from_slice(&3u16.to_be_bytes()); // stratum
    // offset 0.5 s: coef 2^24-1 would overflow sign; use coef 1 << 23, exp -24 -> 0.5
    let f = |exp: i32, coef: u32| (((exp + 25) as u32 & 0x7f) << 25) | (coef & 0x1ff_ffff);
    d[68..72].copy_from_slice(&f(-24, 1 << 23).to_be_bytes());
    d[96..100].copy_from_slice(&f(-30, 1 << 23).to_be_bytes()); // root dispersion ~0.0078
    let t = super::parse_chrony_tracking(&d, 77).unwrap();
    assert!(t.synced);
    assert_eq!(t.stratum, 3);
    assert!((t.offset_s + 0.5).abs() < 1e-9, "{}", t.offset_s);
    assert!((t.max_error_s - (0.5 + 0.0078125)).abs() < 1e-6, "{}", t.max_error_s);
    assert!(super::parse_chrony_tracking(&d, 78).is_none(), "foreign sequence");
    d[54..56].copy_from_slice(&3u16.to_be_bytes()); // leap = unsynchronised
    assert!(!super::parse_chrony_tracking(&d, 77).unwrap().synced);
    assert_eq!(super::chrony_float(0), 0.0);
    let r = super::chrony_tracking_request(9);
    assert_eq!((r.len(), r[0], r[1], &r[4..6], &r[8..12]), (104, 6, 1, &[0u8, 33][..], &9u32.to_be_bytes()[..]));
}

use super::*;

#[test]
fn proc_parsers() {
    let stat = "cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 50 0 25 400 25 0 0 0 0 0\n";
    assert_eq!(parse_proc_stat(stat), Some((150, 1000)));
    assert_eq!(parse_proc_stat("nope"), None);

    assert_eq!(parse_loadavg("0.42 0.35 0.28 1/200 1234\n"), Some(0.42));
    assert_eq!(parse_loadavg("bad"), None);

    let mem = "MemTotal:       16000000 kB\nMemFree:         2000000 kB\nMemAvailable:   12000000 kB\n";
    let (used, avail) = parse_meminfo(mem).unwrap();
    assert!((used - 25.0).abs() < 1e-6);
    assert_eq!(avail, 12000000 / 1024);
    assert_eq!(parse_meminfo(""), None);

    assert_eq!(parse_rpi_throttled("0x50005\n"), Some(0x50005));
    assert_eq!(parse_rpi_throttled("50000"), Some(0x50000));
    assert_eq!(parse_rpi_throttled(""), None);
}

#[test]
fn host_id_hashes_without_exposing_raw() {
    let a = fnv1a_hex(b"0123456789abcdef0123456789abcdef");
    let b = fnv1a_hex(b"fedcba9876543210fedcba9876543210");
    assert_eq!(a.len(), 16);
    assert_ne!(a, b);
}

#[test]
fn fs_b05_monitor_emits_alerts_on_transitions() {
    let mut m = HostMonitor::new();
    let mut ps = BTreeMap::new();
    ps.insert("wlo1".into(), true);

    let base = HostSample {
        cpu_pct: Some(95.0),
        mem_used_pct: Some(96.0),
        mem_avail_mb: Some(50),
        temp_c: Some(86.0),
        rpi_throttled: Some(0x1),
        wifi_power_save: ps.clone(),
        ..Default::default()
    };

    let (s1, ev1) = m.evaluate(base.clone());
    assert!(s1.throttled);
    assert!(ev1.iter().any(|e| matches!(e, EventKind::HostAlert { alert: HostAlertKind::Undervoltage, .. })));
    assert!(ev1.iter().any(|e| matches!(e, EventKind::HostAlert { alert: HostAlertKind::LowMemory, .. })));
    assert!(ev1.iter().any(|e| matches!(e, EventKind::HostAlert { alert: HostAlertKind::WifiPowerSave, .. })));
    assert!(!ev1.iter().any(|e| matches!(e, EventKind::HostAlert { alert: HostAlertKind::HighCpu, .. })));

    // Second high-CPU sample: still below streak 3; undervoltage/low_mem/ps do not repeat.
    let (_, ev2) = m.evaluate(base.clone());
    assert!(ev2.is_empty(), "{ev2:?}");

    // Third high-CPU sample => high_cpu fires.
    let (_, ev3) = m.evaluate(base);
    assert!(ev3.iter().any(|e| matches!(e, EventKind::HostAlert { alert: HostAlertKind::HighCpu, .. })));
}

fn sample(ps: Option<bool>, synced: Option<bool>) -> HostSample {
    let mut s = HostSample { clock_synced: synced, ..Default::default() };
    if let Some(on) = ps {
        s.wifi_power_save.insert("wlo1".into(), on);
    }
    s
}

fn adv(evs: &[EventKind]) -> Vec<String> {
    evs.iter()
        .map(|e| match e {
            EventKind::HostAlert { alert, .. } => format!("start:{}", alert.as_str()),
            EventKind::Note { text } => format!("note:{}", text.split_whitespace().nth(1).unwrap_or("")),
            _ => "other".into(),
        })
        .collect()
}

#[test]
fn latch_reports_start_and_clear_once() {
    let mut l = Latch::default();
    assert_eq!(l.update(false), None);
    assert_eq!(l.update(true), Some(Edge::Started));
    assert_eq!(l.update(true), None);
    assert_eq!(l.update(false), Some(Edge::Cleared));
    assert_eq!(l.update(true), None, "a return in the same session is silent");
    assert_eq!(l.update(false), None);
}

#[test]
fn advisor_events_once_per_session() {
    let mut m = HostMonitor::new();
    assert!(adv(&m.evaluate(sample(Some(false), Some(true))).1).is_empty());
    assert_eq!(adv(&m.evaluate(sample(Some(true), Some(false))).1), ["start:wifi_power_save", "start:clock_unsynced"]);
    assert!(m.evaluate(sample(Some(true), Some(false))).1.is_empty());
    // Unknown clock state changes nothing.
    assert!(m.evaluate(sample(Some(true), None)).1.is_empty());
    assert_eq!(adv(&m.evaluate(sample(Some(false), Some(true))).1), ["note:wifi_power_save", "note:clock_unsynced"]);
    // Conditions return: silent for the rest of the session.
    assert!(m.evaluate(sample(Some(true), Some(false))).1.is_empty());
    assert!(m.evaluate(sample(Some(false), Some(true))).1.is_empty());
}

#[test]
fn accepted_advisor_conditions_are_silent() {
    let mut m = HostMonitor::with_accept(vec!["wifi_power_save".into(), "clock_unsynced".into()]);
    assert!(m.evaluate(sample(Some(true), Some(false))).1.is_empty());
    assert!(m.evaluate(sample(Some(false), Some(true))).1.is_empty());
}

fn power_vpn(on_battery: Option<bool>, tunnel_up: Option<bool>) -> HostSample {
    HostSample { on_battery, tunnel_up, ..Default::default() }
}

/// The names of the alerts that one sample gives.
fn names(m: &mut HostMonitor, s: HostSample) -> Vec<&'static str> {
    m.evaluate(s).1.iter().filter_map(|e| if let EventKind::HostAlert { alert, .. } = e { Some(alert.as_str()) } else { None }).collect()
}

#[test]
fn power_alerts_come_on_a_change_only() {
    let mut m = HostMonitor::new();
    assert!(names(&mut m, power_vpn(Some(false), None)).is_empty(), "the first sample: the value only");
    assert!(names(&mut m, power_vpn(Some(false), None)).is_empty());
    assert_eq!(names(&mut m, power_vpn(Some(true), None)), ["ac_power_lost"]);
    assert!(names(&mut m, power_vpn(Some(true), None)).is_empty(), "no alert on each sample");
    assert_eq!(names(&mut m, power_vpn(Some(false), None)), ["ac_power_back"]);
    let mut first = HostMonitor::new();
    assert!(names(&mut first, power_vpn(Some(true), None)).is_empty(), "the first sample is on battery: no alert");
}

#[test]
fn a_read_error_gives_no_alert_and_keeps_the_last_known_value() {
    let mut m = HostMonitor::new();
    names(&mut m, power_vpn(Some(true), Some(true)));
    assert!(names(&mut m, power_vpn(None, None)).is_empty(), "unknown is not a change, and not a return");
    assert!(names(&mut m, power_vpn(Some(true), Some(true))).is_empty(), "the same as before the gap");
    assert!(names(&mut m, power_vpn(None, None)).is_empty());
    assert_eq!(names(&mut m, power_vpn(Some(false), Some(false))), ["ac_power_back", "vpn_down"], "a real change after the gap");
}

#[test]
fn vpn_alerts_come_on_a_change_only() {
    let mut m = HostMonitor::new();
    assert!(names(&mut m, power_vpn(None, Some(false))).is_empty());
    assert_eq!(names(&mut m, power_vpn(None, Some(true))), ["vpn_up"]);
    assert!(names(&mut m, power_vpn(None, Some(true))).is_empty());
    assert_eq!(names(&mut m, power_vpn(None, Some(false))), ["vpn_down"]);
}

/// Task 0219 r3 f4: a path joins or leaves the monitored set (hot-add, hot-remove) while its
/// tunnel interface stays up. The tunnel state changes only because the rule now skips that name:
/// no `vpn_down` / `vpn_up` for it. A real change of the tunnel with the same set still alerts.
#[test]
fn a_change_of_the_monitored_set_gives_no_vpn_alert_in_that_round() {
    let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let mut m = HostMonitor::new();
    m.note_monitored(&set(&["eth0"]));
    assert!(names(&mut m, power_vpn(None, Some(true))).is_empty(), "the first sample");
    m.note_monitored(&set(&["eth0", "wg0"]));
    assert!(names(&mut m, power_vpn(None, Some(false))).is_empty(), "wg0 joined: it is a path now, not a VPN");
    m.note_monitored(&set(&["wg0", "eth0"]));
    assert!(names(&mut m, power_vpn(None, Some(false))).is_empty(), "the same set in another order");
    m.note_monitored(&set(&["eth0"]));
    assert!(names(&mut m, power_vpn(None, Some(true))).is_empty(), "wg0 left: it is a VPN again");
    assert_eq!(names(&mut m, power_vpn(None, Some(false))), ["vpn_down"], "a real change with the same set");
}

#[test]
fn a_sample_without_the_new_fields_gives_no_alert() {
    let mut m = HostMonitor::new();
    for _ in 0..3 {
        assert!(names(&mut m, HostSample::default()).is_empty());
    }
}
