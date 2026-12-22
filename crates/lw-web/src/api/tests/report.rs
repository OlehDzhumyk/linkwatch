//! Tests of the report tab (`api/report.rs`): export, compare, the live report cache and the
//! incremental report of the running session.

use crate::analyze::Report;
use crate::api::report::{analyze_session_raw, build_report, report_episodes};
use crate::api::report_cache::{Monitor, REPORT_FRESH, RUNNING_IDLE_MAX, sweep};
use crate::api::{ReportCache, RunningSession};
use crate::demo::write_session;
use crate::live::Live;
use crate::model::{EventKind, HostAlertKind, IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Record, Sample};
use crate::model::{LiveVerdict, Verdict};
use crate::store::synth::{self, SynthSession};
use crate::test_util::*;
use chrono::{DateTime, Duration as TimeDelta, TimeZone, Utc};
use std::sync::Arc;
use std::time::Duration;

/// A live verdict in which two or more paths take part.
fn monitor(verdict: Verdict) -> Monitor {
    Monitor { verdict: Some(LiveVerdict::new(verdict, false)) }
}

#[tokio::test]
async fn report_export_and_compare_endpoints() {
    let d = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now();
    let h = chrono::TimeDelta::hours;
    write_session(d.path(), &meta_at("s1", Some("Room 1"), now - h(8)), now - h(6), None);
    write_session(d.path(), &meta_at("s2", Some("Room 2"), now - h(4)), now - h(2), None);
    let (addr, stop) = start(Live::new(), d.path().to_path_buf(), None).await;

    let raw_md =
        raw(addr, &format!("GET /api/report/export?session=s1&format=md HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n")).await;
    assert!(raw_md.starts_with("HTTP/1.1 200"), "{raw_md}");
    assert!(raw_md.contains("filename=\"linkwatch-s1.md\""), "{raw_md}");
    assert!(raw_md.contains("# linkwatch"), "{raw_md}");

    let (c, body_json) = get(addr, "/api/report/export?session=s1&format=json").await;
    assert_eq!(c, 200, "{body_json}");
    assert!(json(&body_json)["ifaces"].is_array(), "{body_json}");
    assert!(json(&body_json)["verdict_code"].is_string(), "{body_json}");

    assert_eq!(get(addr, "/api/compare?sessions=s1").await.0, 400);

    let (c, cmp_json) = get(addr, "/api/compare?sessions=s1,s2").await;
    assert_eq!(c, 200, "{cmp_json}");
    assert!(json(&cmp_json)["sessions"].as_array().is_some(), "{cmp_json}");

    let (c, cmp_md) = get(addr, "/api/compare?sessions=s1,s2&format=md").await;
    assert_eq!(c, 200, "{cmp_md}");
    assert!(cmp_md.contains("# linkwatch comparison report"), "{cmp_md}");
    let _ = stop.send(());
}

#[test]
fn live_report_is_reused_for_one_minute() {
    let rep = Arc::new(build_report(Report::default(), "s".into(), Monitor::default()));
    assert_eq!(REPORT_FRESH, Duration::from_secs(60));
    let mut c = ReportCache::default();
    assert!(c.get_fresh("k").is_none());
    c.put_fresh("k".into(), rep);
    c.age_fresh("k", Duration::from_secs(59));
    assert!(c.get_fresh("k").is_some(), "reused inside the window");
    c.age_fresh("k", Duration::from_secs(61));
    assert!(c.get_fresh("k").is_none(), "rebuilt after the window");
}

/// A report with two interfaces and two incidents that could not be attributed.
fn inconclusive_report() -> Report {
    let iface = |name: &str, role| crate::analyze::IfaceReport { iface: name.into(), role: Some(role), ..Default::default() };
    Report {
        ifaces: vec![iface("eth0", IfaceRole::Ethernet), iface("wlo1", IfaceRole::Wifi)],
        inconclusive_incidents: 2,
        ..Default::default()
    }
}

#[test]
fn a_cached_report_gets_the_headline_of_a_fresh_build_when_the_live_verdict_changes() {
    // Built while the monitor said Wi-Fi problem; now the paths are healthy again.
    let cached = build_report(inconclusive_report(), "s".into(), monitor(Verdict::WifiProblem));
    assert_eq!(cached.response.inconclusive_incidents, 2);
    let fresh = build_report(inconclusive_report(), "s".into(), monitor(Verdict::AllOk)).response;
    assert_eq!(fresh.verdict_code, "inconclusive", "the fresh build names the incidents it could not attribute");
    for live in [monitor(Verdict::AllOk), monitor(Verdict::Unknown), Monitor::default()] {
        let now = cached.with_live(live);
        let fresh = build_report(inconclusive_report(), "s".into(), live).response;
        assert_eq!(serde_json::to_value(&*now).unwrap(), serde_json::to_value(&fresh).unwrap(), "live {live:?}");
    }
    // The cached copy itself keeps the headline of its own build.
    assert_eq!(cached.response.verdict, Some(Verdict::WifiProblem));
}

// ---------- the running session is read incrementally ----------

fn base() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap()
}

fn sample(state: PathState) -> Record {
    sample_on("wlo1", IfaceRole::Wifi, state)
}

fn sample_on(iface: &str, role: IfaceRole, state: PathState) -> Record {
    let bad = state == PathState::LanDown;
    Record::Sample(Sample {
        v6: Default::default(),
        iface: iface.into(),
        role,
        link: Some(LinkState::default()),
        gw: Some(if bad { ProbeResult::fail("timeout") } else { ProbeResult::ok(4.0) }),
        isp: None,
        net: MultiResult { ok: if bad { 0 } else { 3 }, of: 3, rtt_ms: Some(12.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: None,
        freq_mhz: Some(5180),
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    })
}

/// Writes ticks `from..to` (one per second; seconds 100..110 of every 300 are an outage).
fn write(s: &mut SynthSession, from: i64, to: i64) {
    for i in from..to {
        let bad = (100..110).contains(&(i % 300));
        let mut recs = vec![sample(if bad { PathState::LanDown } else { PathState::Ok })];
        if i % 300 == 150 {
            recs.push(Record::Event(EventKind::host_alert(HostAlertKind::HighCpu, "cpu", None)));
        }
        s.write(base() + TimeDelta::seconds(i), recs);
    }
}

fn as_json(r: &crate::analyze::Report) -> serde_json::Value {
    serde_json::to_value(r).unwrap()
}

#[test]
fn running_report_equals_a_full_read_after_every_refresh() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    let dir = s.dir().to_path_buf();
    let mut running = RunningSession::default();
    let mut next = 0;
    for end in [250, 280, 700, 1200] {
        write(&mut s, next, end);
        next = end;
        let live = running.report(&dir).unwrap();
        let full = analyze_session_raw(&dir).unwrap();
        assert_eq!(as_json(&live), as_json(&full), "after tick {end}");
    }
    assert!(!analyze_session_raw(&dir).unwrap().episodes.is_empty());
    s.finish().unwrap();
}

#[test]
fn running_session_is_forgotten_when_another_session_is_current() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    write(&mut s, 0, 20);
    let dir = s.dir().to_path_buf();
    let mut running = RunningSession::default();
    running.report(&dir).unwrap();
    running.keep_only(Some(&dir));
    assert!(running.is_held(), "the running session stays");
    running.keep_only(Some(&d.path().join("other")));
    assert!(!running.is_held(), "a session that is not running is dropped");
    running.report(&dir).unwrap();
    running.keep_only(None);
    assert!(!running.is_held());
    assert!(running.report(&d.path().join("missing")).is_err());
    s.finish().unwrap();
}

#[test]
fn the_running_session_is_dropped_when_nobody_asks_for_it() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    write(&mut s, 0, 20);
    let dir = s.dir().to_path_buf();
    let slot = std::sync::Mutex::new(RunningSession::default());
    assert!(!sweep(&slot, std::time::Instant::now() + RUNNING_IDLE_MAX), "nothing held, nothing dropped");
    slot.lock().unwrap().report(&dir).unwrap();
    let asked = std::time::Instant::now();
    assert!(!sweep(&slot, asked + RUNNING_IDLE_MAX - Duration::from_secs(1)), "asked for a short time ago");
    assert!(slot.lock().unwrap().is_held());
    // A request that is reading the session holds the lock: the sweep neither waits nor drops.
    let reading = slot.lock().unwrap();
    assert!(!sweep(&slot, asked + 2 * RUNNING_IDLE_MAX));
    drop(reading);
    assert!(sweep(&slot, asked + RUNNING_IDLE_MAX + Duration::from_secs(5)), "idle for the whole period");
    assert!(!slot.lock().unwrap().is_held());
    // It comes back with the next request, from the start, with the same result.
    let again = slot.lock().unwrap().report(&dir).unwrap();
    assert_eq!(as_json(&again), as_json(&analyze_session_raw(&dir).unwrap()));
    s.finish().unwrap();
}

/// A recorded session `S` of 400 ticks (one outage and one host alert per 300 ticks) in `d`.
/// The synthetic writer has its own runtime, so it runs off the async test threads.
async fn recorded_session(d: &std::path::Path) -> std::path::PathBuf {
    let d = d.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut s = SynthSession::create(&d, &synth::meta("S", base()), base()).unwrap();
        write(&mut s, 0, 400);
        let dir = s.dir().to_path_buf();
        s.finish().unwrap();
        dir
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn report_export_waits_for_the_build_permit_and_is_reused_for_a_minute() {
    let d = tempfile::tempdir().unwrap();
    let dir = recorded_session(d.path()).await;
    let (addr, st, stop) = start_with_state(Live::new(), d.path().to_path_buf()).await;
    let url = "/api/report/export?session=S&format=json";
    let busy = st.report_build.lock().await;
    let waiting = tokio::time::timeout(Duration::from_millis(400), get(addr, url)).await;
    assert!(waiting.is_err(), "an export waits while another report is being built");
    drop(busy);
    let (code, first) = get(addr, url).await;
    assert_eq!(code, 200, "{first}");
    assert!(!json(&first)["ifaces"].as_array().unwrap().is_empty(), "{first}");
    // The session changes (here: its files are gone); the export is still the one of a minute ago.
    for f in crate::store::list_stream_files(&dir).unwrap() {
        std::fs::remove_file(f.path).unwrap();
    }
    let (_, second) = get(addr, url).await;
    assert_eq!(second, first, "the second export is the cached first one");
    let _ = stop.send(());
}

#[tokio::test]
async fn a_busy_running_session_does_not_block_a_cached_report() {
    // The report of the running session is read under the `running` lock for seconds. A request
    // that is answered from the cache must not wait for that lock: it would hold an async thread.
    let d = tempfile::tempdir().unwrap();
    recorded_session(d.path()).await;
    let live = Live::new();
    live.update(|snap| snap.session = Some(meta_at("S", None, base())));
    let (addr, st, stop) = start_with_state(live, d.path().to_path_buf()).await;
    let (code, _) = get(addr, "/api/report").await;
    assert_eq!(code, 200, "the first request builds and caches the report");
    let (held_tx, held_rx) = std::sync::mpsc::channel();
    let slot = st.running.clone();
    let reader = std::thread::spawn(move || {
        let _reading = slot.lock().unwrap();
        held_tx.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(1500));
    });
    held_rx.recv().unwrap();
    let started = std::time::Instant::now();
    let (code, _) = get(addr, "/api/report").await;
    assert_eq!(code, 200);
    assert!(started.elapsed() < Duration::from_millis(700), "a cached report waited {:?} for the running session", started.elapsed());
    reader.join().unwrap();
    let _ = stop.send(());
}

#[tokio::test]
async fn the_live_headline_and_status_carry_the_one_path_caveat_of_the_monitor() {
    // Task 0317 (ADR 0010): the monitor decides whether one path takes part in its verdict; the
    // report headline and `/api/status` show what it decided, not a count of their own. Task
    // 0364: the same for the stall mark (`host_stalled` and the stall headline).
    for (one_path, stalled, code) in [(true, false, "single_line"), (false, false, "line"), (false, true, "live_host_stalled")] {
        let d = tempfile::tempdir().unwrap();
        let live = Live::new();
        live.update(|snap| {
            snap.session = Some(meta_at("S", None, base()));
            snap.verdict = Some(LiveVerdict { host_stalled: stalled, ..LiveVerdict::new(Verdict::LineProblem, one_path) });
        });
        let (addr, _st, stop) = start_with_state(live, d.path().to_path_buf()).await;
        let (c, body) = get(addr, "/api/report").await;
        assert_eq!(c, 200, "{body}");
        assert_eq!(json(&body)["verdict_code"], code, "one path {one_path}: {body}");
        let (c, body) = get(addr, "/api/status").await;
        assert_eq!(c, 200, "{body}");
        assert_eq!(json(&body)["verdict"], "line_problem", "{body}");
        assert_eq!(json(&body)["router_not_excluded"], one_path, "{body}");
        assert_eq!(json(&body)["host_stalled"], stalled, "{body}");
        let _ = stop.send(());
    }
}

#[tokio::test]
async fn the_live_headline_reads_the_outage_start_from_the_session_not_from_verdict_since() {
    // Tasks 0291, 0336: a DHCP server change at second 10 and a line outage that is open at the
    // end of the session. The outage began 30 s after the change: the DHCP headline, also when
    // the monitor's verdict began much later (a kind change resets it). It began 700 s after the
    // change: the layer sentence, also when the monitor does not say when its verdict began.
    let rows = [(40, Some(base() + TimeDelta::minutes(20)), "dhcp_server_changed"), (710, None, "line")];
    for (outage_from, since, code) in rows {
        let d = tempfile::tempdir().unwrap();
        let dd = d.path().to_path_buf();
        tokio::task::spawn_blocking(move || {
            let mut s = SynthSession::create(&dd, &synth::meta("S", base()), base()).unwrap();
            for i in 0..outage_from + 60 {
                let mut recs = vec![sample(if i >= outage_from { PathState::LanDown } else { PathState::Ok })];
                if i == 10 {
                    let detail = "DHCP server changed from 192.0.2.1 to 192.0.2.9".into();
                    let ev = EventKind::Security {
                        detector: "rogue_gateway".into(),
                        severity: "high".into(),
                        iface: Some("wlo1".into()),
                        detail,
                    };
                    recs.push(Record::Event(ev));
                }
                s.write(base() + TimeDelta::seconds(i), recs);
            }
            s.finish().unwrap();
        })
        .await
        .unwrap();
        let live = Live::new();
        live.update(|snap| {
            snap.session = Some(meta_at("S", None, base()));
            snap.verdict = Some(LiveVerdict::new(Verdict::LineProblem, false));
            snap.verdict_since = since;
        });
        let (addr, _st, stop) = start_with_state(live, d.path().to_path_buf()).await;
        let (c, body) = get(addr, "/api/report").await;
        assert_eq!(c, 200, "{body}");
        assert_eq!(json(&body)["verdict_code"], code, "outage from {outage_from} s, verdict since {since:?}: {body}");
        let _ = stop.send(());
    }
}

#[tokio::test]
async fn an_old_session_gets_the_headline_of_its_own_data_not_the_live_verdict() {
    // `S` has an outage; the monitor now runs another session (no files here) and says all is well.
    let d = tempfile::tempdir().unwrap();
    let dir = recorded_session(d.path()).await;
    let live = Live::new();
    live.update(|snap| snap.verdict = Some(LiveVerdict::new(Verdict::AllOk, false)));
    let (addr, _st, stop) = start_with_state(live, d.path().to_path_buf()).await;
    let loaded = crate::session::load(&dir, &crate::session::LoadOpts::default()).unwrap().report;
    let cli = build_report(loaded.clone(), "S".into(), Monitor::default()).response;
    let with_live = build_report(loaded, "S".into(), monitor(Verdict::AllOk)).response;
    assert_ne!(cli.verdict_code, with_live.verdict_code, "the test needs a session whose headline the live verdict would change");
    let (code, body) = get(addr, "/api/report?session=S").await;
    assert_eq!(code, 200, "{body}");
    let v = json(&body);
    assert_eq!(v["verdict_code"], cli.verdict_code.as_str(), "{body}");
    assert_eq!(v["verdict"], serde_json::to_value(cli.verdict).unwrap());
    let _ = stop.send(());
}

#[tokio::test]
async fn the_build_permit_stays_with_the_analysis_when_the_handler_is_dropped() {
    // A blocking analysis cannot be cancelled. If its permit went away with the handler (a client
    // that disconnects drops it), the next request would start a second whole-session analysis
    // while the first one still runs.
    let d = tempfile::tempdir().unwrap();
    recorded_session(d.path()).await;
    let live = Live::new();
    live.update(|snap| snap.session = Some(meta_at("S", None, base())));
    let (_addr, st, stop) = start_with_state(live, d.path().to_path_buf()).await;
    // Another reader holds the running session until the test lets it go.
    let (held_tx, held_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let slot = st.running.clone();
    let reader = std::thread::spawn(move || {
        let _reading = slot.lock().unwrap();
        held_tx.send(()).unwrap();
        let _ = release_rx.recv();
    });
    held_rx.recv().unwrap();
    let query = serde_json::from_value(serde_json::json!({})).unwrap();
    let mut handler = Box::pin(crate::api::report::report(
        axum::extract::State(st.clone()),
        axum::Extension(crate::Role::Owner),
        axum::extract::Query(query),
    ));
    // Poll the handler until its analysis holds the permit; the analysis then waits for the reader.
    // The wait is bounded: a handler that waits for something else must fail the test, not hang it.
    let give_up = std::time::Instant::now() + Duration::from_secs(30);
    while st.report_build.try_lock().is_ok() {
        assert!(std::time::Instant::now() < give_up, "the handler never took the build permit within 30 s");
        assert!(futures::poll!(handler.as_mut()).is_pending(), "the analysis must wait for the running session");
        tokio::task::yield_now().await;
    }
    drop(handler);
    assert!(st.report_build.try_lock().is_err(), "the analysis still runs, so its permit is still taken");
    release_tx.send(()).unwrap();
    tokio::task::spawn_blocking(move || reader.join().unwrap()).await.unwrap();
    let freed = tokio::time::timeout(Duration::from_secs(5), st.report_build.lock()).await;
    assert!(freed.is_ok(), "the permit is free when the analysis ends");
    let _ = stop.send(());
}

#[test]
fn report_episodes_are_the_reverse_of_the_time_order_of_the_analysis() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    // Outages of 10 s: eth0 at 100 and 200, wlo1 at 100 and 300. Two paths fail in second 100.
    let down = |i: i64, from: i64| (from..from + 10).contains(&i);
    for i in 0..400 {
        let state = |from: &[i64]| if from.iter().any(|f| down(i, *f)) { PathState::LanDown } else { PathState::Ok };
        let recs = vec![sample_on("wlo1", IfaceRole::Wifi, state(&[100, 300])), sample_on("eth0", IfaceRole::Ethernet, state(&[100, 200]))];
        s.write(base() + TimeDelta::seconds(i), recs);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    let rep = analyze_session_raw(&dir).unwrap();
    let key = |iface: &str, start: &DateTime<Utc>| format!("{iface}@{}", (*start - base()).num_seconds());
    let in_time_order: Vec<String> = rep.episodes.iter().map(|e| key(&e.iface, &e.start)).collect();
    assert_eq!(in_time_order, ["eth0@100", "wlo1@100", "eth0@200", "wlo1@300"], "start, then interface name");
    let listed: Vec<String> = report_episodes(&rep).iter().map(|e| key(&e.iface, &e.start)).collect();
    assert_eq!(listed, ["wlo1@300", "eth0@200", "wlo1@100", "eth0@100"], "newest first, the reverse of the time order");
}

/// `analyze` (Markdown and JSON) and the web report give one headline for one session.
#[test]
fn analyze_gives_the_headline_of_the_web_report() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/golden/synthetic-dual-path");
    let web = build_report(analyze_session_raw(&dir).unwrap(), "s".into(), Monitor::default()).response;
    let rep = crate::session::load(&dir, &Default::default()).unwrap().report;
    assert!(!web.verdict_summary.is_empty());

    let md = crate::analyze::analysis_text(&rep, false).unwrap();
    let first = md.lines().find(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("Period:"));
    assert_eq!(first, Some(web.verdict_summary.as_str()), "{md}");
    assert!(md.find(&web.verdict_summary) < md.find("## Findings"), "{md}");

    let cli = json(&crate::analyze::analysis_text(&rep, true).unwrap());
    let web = serde_json::to_value(&web).unwrap();
    for k in ["verdict", "verdict_summary", "verdict_code", "verdict_args"] {
        assert_eq!(cli.get(k), web.get(k), "{k}");
    }
}

/// Task 0401: the Now view counts an episode by `network_caused`, so each flag follows the core rule
/// of `analyze`, which also drives the report, the Markdown file and the support pack.
#[test]
fn report_episodes_carry_the_network_and_load_flags_of_the_core_rule() {
    use crate::analyze::attribution::Attribution::{self, Inconclusive, Network};
    use crate::model::IncidentOrigin::{self, Observer};

    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    write(&mut s, 0, 200);
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    let mut rep = analyze_session_raw(&dir).unwrap();
    let real = rep.episodes[0].clone();
    // (name, origin, attribution, speed test, seconds, network_caused, load_provoked)
    let rows: [(&str, IncidentOrigin, Attribution, bool, f64, bool, bool); 5] = [
        ("inconclusive", IncidentOrigin::Network, Inconclusive, false, 10.0, false, false),
        ("network", IncidentOrigin::Network, Network, false, 10.0, true, false),
        ("speed test, 45 s", IncidentOrigin::Network, Network, true, 45.0, false, true),
        ("speed test, 46 s", IncidentOrigin::Network, Network, true, 46.0, true, false),
        ("observer in a speed test", Observer, Network, true, 10.0, false, false),
    ];
    for (name, origin, attribution, speedtest_active, duration_s, network_caused, load_provoked) in rows {
        let mut ep = crate::analyze::Episode { origin, speedtest_active, duration_s, ..real.clone() };
        ep.finding.attribution = attribution;
        rep.episodes = vec![ep];
        let sent = serde_json::to_value(&report_episodes(&rep)[0]).unwrap();
        assert_eq!(sent["network_caused"], serde_json::json!(network_caused), "{name}: network_caused");
        assert_eq!(sent["load_provoked"], serde_json::json!(load_provoked), "{name}: load_provoked");
    }
}

/// Task 0261 UI: the web report row of a layer that one path named alone says that the router
/// itself is not excluded, as the Markdown report and the support pack do; the API sends the core
/// rule (`Episode::is_one_path_layer`), so the UI decides nothing.
#[test]
fn report_episodes_carry_the_one_path_layer_of_the_core_rule() {
    use crate::analyze::attribution::Attribution::{self, Inconclusive, Network};

    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    write(&mut s, 0, 200);
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    let mut rep = analyze_session_raw(&dir).unwrap();
    let real = rep.episodes[0].clone();
    // (name, one path, attribution, cause, one_path_layer)
    let rows: [(&str, bool, Attribution, Verdict, bool); 5] = [
        ("one path, line", true, Network, Verdict::LineProblem, true),
        ("one path, DNS", true, Network, Verdict::Dns, true),
        ("two paths, line", false, Network, Verdict::LineProblem, false),
        ("one path, inconclusive", true, Inconclusive, Verdict::LineProblem, false),
        ("one path, Wi-Fi", true, Network, Verdict::WifiProblem, false),
    ];
    for (name, one_path, attribution, cause, want) in rows {
        let mut ep = crate::analyze::Episode {
            origin: crate::model::IncidentOrigin::Network,
            speedtest_active: false,
            duration_s: 10.0,
            one_path,
            cause,
            ..real.clone()
        };
        ep.finding.attribution = attribution;
        rep.episodes = vec![ep];
        let sent = serde_json::to_value(&report_episodes(&rep)[0]).unwrap();
        assert_eq!(sent["one_path_layer"], serde_json::json!(want), "{name}");
    }
}

/// Task 0507: the report cuts the episode list at 100 and sends the total, so the UI can say
/// "100 of 120". A list of 100 or fewer is whole, and the total is its length. The cut changes no
/// incident count and no headline.
#[test]
fn a_cut_episode_list_sends_the_total_of_the_session() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    write(&mut s, 0, 200);
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    let mut rep = analyze_session_raw(&dir).unwrap();
    let real = rep.episodes[0].clone();
    // (episodes in the session, rows sent, total sent)
    for (n, rows, total) in [(55usize, 55usize, 55usize), (100, 100, 100), (101, 100, 101), (120, 100, 120)] {
        rep.episodes = (0..n as i64)
            .map(|i| crate::analyze::Episode {
                start: real.start + TimeDelta::seconds(60 * i),
                end: real.end + TimeDelta::seconds(60 * i),
                ..real.clone()
            })
            .collect();
        let incidents = (rep.network_incidents, rep.observer_incidents, rep.inconclusive_incidents, rep.load_incidents);
        let headline = crate::verdict::headline(&rep, None).text;
        let sent = serde_json::to_value(build_report(rep.clone(), "s".into(), Monitor::default()).response).unwrap();
        assert_eq!(sent["episodes"].as_array().map(Vec::len), Some(rows), "{n} episodes: rows");
        assert_eq!(sent["episodes_total"], serde_json::json!(total), "{n} episodes: total");
        let newest = (real.start + TimeDelta::seconds(60 * (n as i64 - 1))).to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
        assert_eq!(sent["episodes"][0]["start"], serde_json::json!(newest), "{n} episodes: the newest is first");
        let sent_incidents =
            ["network_incidents", "observer_incidents", "inconclusive_incidents", "load_incidents"].map(|k| sent[k].as_u64());
        let want = [incidents.0, incidents.1, incidents.2, incidents.3].map(|v| Some(u64::from(v)));
        assert_eq!(sent_incidents, want, "{n} episodes: the incident counts are the analysis counts");
        assert_eq!(sent["verdict_summary"], serde_json::json!(headline), "{n} episodes: the headline");
    }
}

/// Task 0510: the Now badge counts the network-caused episodes of the whole session, not of the
/// cut list of 100. 120 episodes: the 20 oldest (not in the list) and 40 of the newest 100 are
/// network-caused, so the total is 60 and the list holds 40. A list that is not cut gives the same
/// number as the list. `network_incidents` counts incidents, not episodes: it is not this count.
/// Each path row sends the end of the newest network-caused episode of that path (review 0510 f1).
#[test]
fn the_report_sends_the_network_caused_episodes_of_the_whole_session() {
    use crate::analyze::attribution::Attribution;
    use crate::model::IncidentOrigin;

    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    write(&mut s, 0, 200);
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    let mut rep = analyze_session_raw(&dir).unwrap();
    let mut real = rep.episodes[0].clone();
    real.speedtest_active = false;
    real.finding.attribution = Attribution::Network;
    // (episodes in the session, network-caused index rule, network-caused total, in the list).
    // 101: the first cut; the one network-caused episode is the oldest, not in the list.
    type IsNet = fn(i64) -> bool;
    let rows: [(i64, IsNet, usize, usize); 4] =
        [(120, |i| i < 20 || (i - 20) % 5 < 2, 60, 40), (101, |i| i == 0, 1, 0), (100, |i| i % 2 == 0, 50, 50), (30, |i| i < 7, 7, 7)];
    for (n, is_net, want, listed) in rows {
        rep.episodes = (0..n)
            .map(|i| crate::analyze::Episode {
                start: real.start + TimeDelta::seconds(60 * i),
                end: real.end + TimeDelta::seconds(60 * i),
                origin: if is_net(i) { IncidentOrigin::Network } else { IncidentOrigin::Observer },
                ..real.clone()
            })
            .collect();
        let sent = serde_json::to_value(build_report(rep.clone(), "s".into(), Monitor::default()).response).unwrap();
        let in_list = sent["episodes"].as_array().unwrap().iter().filter(|e| e["network_caused"] == true).count();
        assert_eq!(in_list, listed, "{n} episodes: network-caused in the list");
        assert_eq!(sent["network_episodes_total"], serde_json::json!(want), "{n} episodes: network-caused in the session");
        // Review 0510 f1: each path row sends the end of its newest network-caused episode, also
        // one not in the list, so the Now view does not count an open run that it covers again.
        let last = (0..n).filter(|&i| is_net(i)).max().map(|i| real.end + TimeDelta::seconds(60 * i));
        for row in sent["ifaces"].as_array().unwrap() {
            let mine = row["iface"] == serde_json::json!(real.iface);
            let end = last.filter(|_| mine).map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true));
            assert_eq!(row["network_last_end"], serde_json::json!(end), "{n} episodes: newest network end of {}", row["iface"]);
        }
    }
}
