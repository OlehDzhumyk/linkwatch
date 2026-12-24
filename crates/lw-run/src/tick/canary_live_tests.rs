//! Task 0461: the canary health mark of the live tick and of the outage alert. The ticks go through
//! the step of the tick loop (`read_canary`, then `step`), with the facts in the live state as the
//! run puts them there: the readiness of the start check and the host alert events.

use super::*;
use chrono::{DateTime, Duration, Utc};
use lw_core::verdict::text::Lang;

fn t0() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default()
}

fn at(s: i64) -> DateTime<Utc> {
    t0() + Duration::seconds(s)
}

const WIFI: LiveVerdict = LiveVerdict::new(Verdict::WifiProblem, false);
const ON_TIME: Late = Late { overrun: false, after_long_run: false };
const LATE: Late = Late { overrun: true, after_long_run: false };

/// The words of the network alert of a healthy host: the layer sentence and the network blame.
const NETWORK_WORDS: [&str; 4] = ["linkwatch: network outage", "Blame: the network", "linkwatch: збій мережі", "винна мережа"];

/// A live state with the readiness `readiness` and a driver reset alert at each second of `alerts`.
fn live(readiness: Option<StartReadiness>, alerts: &[i64]) -> Live {
    let live = Live::new();
    live.update(|s| {
        s.readiness = readiness;
        for (i, a) in alerts.iter().enumerate() {
            let alert =
                EventKind::HostAlert { alert: HostAlertKind::DriverReset, iface: Some("wlo1".into()), detail: String::new(), cause: None };
            s.events.push_back(Envelope { v: 1, run: "r".into(), seq: i as u64, ts: at(*a), mono_ns: 0, rec: Record::Event(alert) });
        }
    });
    live
}

/// What the ticks gave: the alert entries, and the mark of the last tick.
struct Run {
    entries: Vec<lw_live::AlertEntry>,
    msgs: Vec<notify::AlertMsg>,
    tick: Option<DailyCanary>,
}

/// One tick per second from second 0: `ticks` gives the live verdict, the lateness and the class of
/// each tick. The bad run starts at second 0; the alert comes after `min_outage_s` = 30 s.
fn run(live: &Live, ticks: impl IntoIterator<Item = (LiveVerdict, Late, TickClass)>) -> Run {
    let mut track = VerdictTrack::new(crate::model::classify_cfg::DEFAULT_DEBOUNCE_TICKS, 30, at(0)).with_lang(Lang::En);
    let mut out = Run { entries: vec![], msgs: vec![], tick: None };
    for (i, (v, late, class)) in (0i64..).zip(ticks) {
        track.read_canary(live, at(i));
        let step = track.step(v, v.verdict, late, class, at(i));
        out.entries.extend(step.entry);
        out.msgs.extend(step.alert);
        out.tick = step.canary;
    }
    out
}

/// A Wi-Fi outage of 40 s on time: one alert at 30 s.
fn outage(live: &Live) -> Run {
    run(live, std::iter::repeat_n((WIFI, ON_TIME, TickClass::Evidence), 40))
}

fn all_words(e: &lw_live::AlertEntry) -> String {
    format!("{} {} {} {}", e.en.title, e.en.body, e.uk.title, e.uk.body)
}

fn not_healthy(reason: &str) -> Option<DailyCanary> {
    Some(DailyCanary { healthy: false, reason: Some(reason.into()) })
}

const HEALTHY: Option<DailyCanary> = Some(DailyCanary { healthy: true, reason: None });

/// The rejects of the brief: a driver reset near the outage, or readiness NO-GO, gives "canary not
/// healthy" in the entry and in the text (EN and UK) and names no network fault; GO and no host
/// alert gives "canary healthy".
#[test]
fn a_host_alert_or_no_go_marks_the_outage_alert_and_go_with_no_alert_is_healthy() {
    use StartReadiness::{Go, NoGo};
    let rows: [(&str, Live, Option<DailyCanary>); 3] = [
        ("driver reset 10 s before the outage", live(Some(Go), &[-10]), not_healthy("host_alert")),
        ("readiness NO-GO", live(Some(NoGo), &[]), not_healthy("readiness_no_go")),
        ("GO and no host alert", live(Some(Go), &[]), HEALTHY),
    ];
    for (case, live, want) in rows {
        let got = outage(&live);
        let [entry] = &got.entries[..] else { panic!("{case}: one alert: {:?}", got.entries) };
        assert_eq!(entry.canary, want, "{case}");
        let words = all_words(entry);
        let msg = &got.msgs[0];
        assert_eq!((&msg.title, &msg.body), (&entry.en.title, &entry.en.body), "{case}: ntfy says what the web says");
        if want == HEALTHY {
            assert!(entry.en.body.ends_with("Canary healthy.") && entry.uk.body.ends_with("Канарка в нормі."), "{case}: {words}");
            assert!(words.contains("network outage"), "{case}: {words}");
        } else {
            assert!(words.contains("canary not healthy, no one is blamed") && words.contains("канарка не в нормі"), "{case}: {words}");
            assert!(NETWORK_WORDS.iter().all(|w| !words.contains(w)), "{case}: names a network fault: {words}");
            assert!(!words.contains("Wi-Fi") && !words.contains("wifi_problem"), "{case}: a layer sentence: {words}");
        }
    }
}

/// The hard cases of the brief: missing readiness is unknown (never healthy); a host alert just
/// outside the near window does not count, one inside the outage does; the mark of the tick
/// follows the tick.
#[test]
fn missing_readiness_is_unknown_and_the_near_window_has_its_edges() {
    use StartReadiness::Go;
    let rows: [(&str, Live, Option<DailyCanary>); 5] = [
        ("no readiness (the check runs, or a session of an older version)", live(None, &[]), None),
        ("no readiness, a host alert: not healthy", live(None, &[5]), not_healthy("host_alert")),
        ("host alert 31 s before the outage: outside the window", live(Some(Go), &[-31]), HEALTHY),
        ("host alert 30 s before the outage: the window end", live(Some(Go), &[-30]), not_healthy("host_alert")),
        ("host alert 20 s into the outage", live(Some(Go), &[20]), not_healthy("host_alert")),
    ];
    for (case, live, want) in rows {
        let got = outage(&live);
        assert_eq!(got.entries.iter().map(|e| e.canary.clone()).collect::<Vec<_>>(), vec![want], "{case}");
        if case.starts_with("no readiness (") {
            assert!(got.entries[0].en.body.ends_with("Canary health unknown."), "{case}: {}", got.entries[0].en.body);
            assert_eq!(got.tick, None, "{case}: the Now view says unknown");
        }
    }
    // The tick mark: at second 39 the alert at 20 s is 19 s back (inside), at 5 s it is 34 s back.
    assert_eq!(outage(&live(Some(Go), &[20])).tick, not_healthy("host_alert"));
    assert_eq!(outage(&live(Some(Go), &[5])).tick, HEALTHY);
}

/// Task 0481 f1 (0461 r1 f1): a host stall inside the outage marks the urgent alert of that outage,
/// also after the proof gate (task 0371): the alert, the daily summary (`stalled_in`) and the
/// lw-core doc of `Facts::host_stalled` give one mark. The stall alert names the host.
#[test]
fn a_host_stall_inside_the_outage_marks_the_urgent_alert_as_the_daily_summary_does() {
    let late = classify::limits::MAX_HELD_OVERRUN_TICKS + 58;
    let ok = std::iter::once((LiveVerdict::new(Verdict::AllOk, false), ON_TIME, TickClass::Good));
    let rp = LiveVerdict::new(Verdict::RouterProblem, false);
    let stall = std::iter::repeat_n((rp, LATE, TickClass::Evidence), late as usize);
    let on_time = std::iter::repeat_n((rp, ON_TIME, TickClass::Evidence), 200);
    let got = run(&live(Some(StartReadiness::Go), &[]), ok.chain(stall).chain(on_time));
    let marks: Vec<_> = got.entries.iter().map(|e| (e.kind, e.canary.clone())).collect();
    let stalled = not_healthy("host_stalled");
    assert_eq!(marks, vec![(lw_live::AlertKind::HostStalled, stalled.clone()), (lw_live::AlertKind::Network, stalled)]);
    let first = &got.entries[0];
    assert!(
        first.en.title.contains("host stalled") && first.en.body.contains("Canary (the measuring host) not healthy"),
        "{}",
        first.en.body
    );
}

/// Hard cases of task 0481 f1, as the daily rule reads them: a stall that starts before the outage
/// and ends inside it marks the outage; a stall that comes after the outage ended does not mark
/// the next outage (the bad run ended between them).
#[test]
fn a_stall_counts_only_for_the_outage_it_touches() {
    let late = (classify::limits::MAX_HELD_OVERRUN_TICKS + 58) as usize;
    let good = LiveVerdict::new(Verdict::AllOk, false);
    let rp = LiveVerdict::new(Verdict::RouterProblem, false);
    let stall_good = std::iter::repeat_n((good, LATE, TickClass::Good), 5);
    let stall_bad = std::iter::repeat_n((rp, LATE, TickClass::Evidence), late);
    let bad = |n| std::iter::repeat_n((rp, ON_TIME, TickClass::Evidence), n);
    let ok = |n| std::iter::repeat_n((good, ON_TIME, TickClass::Good), n);
    let urgent =
        |r: &Run| -> Vec<_> { r.entries.iter().filter(|e| e.kind == lw_live::AlertKind::Network).map(|e| e.canary.clone()).collect() };
    let go = || live(Some(StartReadiness::Go), &[]);
    let before = run(&go(), ok(1).chain(stall_good).chain(stall_bad).chain(bad(200)));
    assert_eq!(urgent(&before), vec![not_healthy("host_stalled")], "a stall from before into the outage");
    let after = run(
        &go(),
        ok(1).chain(bad(60)).chain(ok(60)).chain(std::iter::repeat_n((good, LATE, TickClass::Good), late)).chain(ok(60)).chain(bad(60)),
    );
    assert_eq!(urgent(&after), vec![HEALTHY, HEALTHY], "a stall between two outages marks neither");
}

/// Task 0219 r3 f1: the host-state kinds of part a (`vpn_down`, `ac_power_back`, ...) are no canary
/// fact: the outage alert of a healthy host stays "Canary healthy" (a tunnel that drops with the
/// line must not hide the outage).
#[test]
fn a_vpn_or_power_alert_near_the_outage_leaves_the_canary_healthy() {
    use StartReadiness::Go;
    for kind in [HostAlertKind::VpnDown, HostAlertKind::VpnUp, HostAlertKind::AcPowerLost, HostAlertKind::AcPowerBack] {
        let live = live(Some(Go), &[]);
        live.update(|s| {
            let alert = EventKind::host_alert(kind, "d", None);
            s.events.push_back(Envelope { v: 1, run: "r".into(), seq: 1, ts: at(0), mono_ns: 0, rec: Record::Event(alert) });
        });
        let got = outage(&live);
        assert_eq!(got.entries.iter().map(|e| e.canary.clone()).collect::<Vec<_>>(), vec![HEALTHY], "{}", kind.as_str());
        assert_eq!(got.tick, HEALTHY, "{}: the Now view", kind.as_str());
    }
}

/// Task 0481 f3 (0461 r1 f3): an NTP step back of 40 s during the outage. The newest events of the
/// live state then have a time older than a driver reset of 10 s before the outage; the look
/// still finds the reset, so the alert is not "Canary healthy".
#[test]
fn a_clock_step_back_does_not_hide_a_host_alert() {
    let live = live(Some(StartReadiness::Go), &[-10]);
    live.update(|s| {
        let note = EventKind::Note { text: "after the step".into() };
        s.events.push_back(Envelope { v: 1, run: "r".into(), seq: 9, ts: at(-50), mono_ns: 0, rec: Record::Event(note) });
    });
    let got = outage(&live);
    assert_eq!(got.entries.iter().map(|e| e.canary.clone()).collect::<Vec<_>>(), vec![not_healthy("host_alert")]);
}

/// The store sink writes an event at second `s`, as in the run.
fn written(live: &Live, s: i64, kind: EventKind) {
    let env = Envelope { v: 1, run: "r".into(), seq: 0, ts: at(s), mono_ns: 0, rec: Record::Event(kind) };
    crate::store::Sink::written(live, Arc::new(env));
}

/// Task 0753: other events fill the shared list after a driver reset in the outage. The Now mark,
/// the outage alert and the bundle of the outage all still blame the host.
#[test]
fn a_flood_of_other_events_does_not_hide_a_host_alert_from_the_live_mark() {
    let live = live(Some(StartReadiness::Go), &[]);
    written(&live, 20, EventKind::host_alert(HostAlertKind::DriverReset, "d", Some("wlo1")));
    for _ in 0..=crate::live::EVENTS_KEPT {
        written(&live, 21, EventKind::Note { text: "n".into() });
    }
    let got = outage(&live);
    let mut bundle = crate::bundle_task::BundleTask::default();
    bundle.see(WIFI, ["wlo1".to_owned()]);
    let trigger = bundle.finish(at(0), at(40), &crate::bundle_task::run_facts(&live)).unwrap();
    let want = not_healthy("host_alert");
    assert_eq!(trigger.live.and_then(|l| l.canary), want, "the bundle");
    assert_eq!(got.tick, want, "the Now mark");
    assert_eq!(got.entries.iter().map(|e| e.canary.clone()).collect::<Vec<_>>(), vec![want], "the outage alert");
}
