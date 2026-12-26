//! Tests of the sessions tab (`api/sessions.rs`): the list, the history and the support report.

use crate::demo::{demo_summary, write_session};
use crate::live::Live;
use crate::model::test_util::base_sample;
use crate::model::{EventKind, Record, SessionMeta};
use crate::test_util::*;
use crate::{WebRouterOpts, serve_on_with_opts};
use std::sync::Arc;
use tokio::net::TcpListener;

#[tokio::test]
async fn session_history_from_disk() {
    let d = tempfile::tempdir().unwrap();
    let meta = SessionMeta {
        v: 1,
        session: "s1".into(),
        // Older than a minute: shorter sessions are not listed.
        started: chrono::Utc::now() - chrono::TimeDelta::hours(1),
        host: "h".into(),
        version: "0".into(),
        point: Some("B1/F1/R1".into()),
        label: Some("test".into()),
        note: None,
        config: serde_json::json!({}),
        host_id: None,
        tz_offset_s: None,
        clock_synced: None,
        network: None,
        targets: Vec::new(),
        signals: None,
        adapters: Vec::new(),
    };
    let (h, _) = crate::store::open(d.path(), meta, &lw_config::Storage::default(), Live::new(), Arc::new(|| false)).await.unwrap();
    for i in 0..5 {
        h.send(Record::Event(EventKind::Note { text: format!("n{i}") }));
    }
    h.send(Record::Heartbeat { uptime_s: 1.0 });
    h.close(serde_json::json!({"verdict": "all_ok"})).await.unwrap();

    let (addr, stop) = start(Live::new(), d.path().to_path_buf(), None).await;
    let v = json(&get(addr, "/api/sessions").await.1);
    assert_eq!(v["sessions"][0]["id"], "s1");
    assert_eq!(v["sessions"][0]["point"], "B1/F1/R1");
    assert_eq!(v["sessions"][0]["summary"]["verdict"], "all_ok");
    assert!(v["sessions"][0]["last_seen"].is_string());

    let v = json(&get(addr, "/api/sessions/s1/events?limit=2").await.1);
    let ev = v["events"].as_array().unwrap();
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[0]["text"], "n4");

    let (c, body) = get(addr, "/api/sessions/s1/summary").await;
    assert_eq!(c, 200);
    assert_eq!(json(&body)["verdict"], "all_ok");
    let v = json(&get(addr, "/api/minutes?session=s1").await.1);
    assert!(v["ifaces"].as_object().unwrap().is_empty());
    let _ = stop.send(());
}

#[tokio::test]
async fn sessions_hide_tiny_ones_and_report_duration() {
    let d = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now();
    let h = chrono::TimeDelta::hours;
    let mut long = meta_at("long", Some("B1/F2/K"), now - h(5));
    long.note = Some("door open".into());
    write_session(d.path(), &long, now - h(1), Some(demo_summary(99.0, "wifi_problem", 8)));
    write_session(d.path(), &meta_at("tiny", Some("B1/F2/K"), now - h(3)), now - h(3) + chrono::TimeDelta::seconds(20), None);
    let no_hb = d.path().join("nohb");
    std::fs::create_dir_all(&no_hb).unwrap();
    std::fs::write(no_hb.join("meta.json"), serde_json::to_vec(&meta_at("nohb", None, now - h(2))).unwrap()).unwrap();
    // The running session is listed even when it has just started.
    write_session(d.path(), &meta_at("cur", Some("B1/F2/R3"), now), now, None);
    let live = Live::new();
    live.update(|s| s.session = Some(meta_at("cur", Some("B1/F2/R3"), now)));
    let (addr, stop) = start(live, d.path().to_path_buf(), None).await;
    let v = json(&get(addr, "/api/sessions").await.1);
    let ids: Vec<&str> = v["sessions"].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["cur", "long"]);
    assert_eq!(v["sessions"][0]["current"], true);
    let l = &v["sessions"][1];
    assert_eq!(l["duration_s"], 4.0 * 3600.0);
    assert_eq!(l["note"], "door open");
    assert_eq!(l["availability_pct"], 99.0);
    assert_eq!(l["drops_per_h"], 1.0);
    assert_eq!(l["verdict"], "wifi_problem");
    // Served again from the index cache: same answer.
    assert_eq!(json(&get(addr, "/api/sessions").await.1)["sessions"].as_array().unwrap().len(), 2);
    let _ = stop.send(());
}

#[tokio::test]
async fn support_report_endpoint_formats_and_redaction() {
    let d = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now();
    let h = chrono::TimeDelta::hours;
    write_session(d.path(), &meta_at("s1", Some("Room 1"), now - h(8)), now - h(6), None);
    // The id of `s1` for a reader without a token (task 0840).
    let s1 = crate::store::session_id::build(now - h(8), None);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let opts = WebRouterOpts { open_view: true, ..Default::default() };
    tokio::spawn(serve_on_with_opts(
        listener,
        Live::new(),
        d.path().to_path_buf(),
        None,
        Some(TOK.to_string()),
        None,
        opts,
        std::future::pending(),
    ));

    // Reject unknown/unsupported languages (including ru).
    assert_eq!(get(addr, &format!("/api/support-report?sessions={s1}&lang=ru")).await.0, 400);

    // JSON pack: an unauthenticated open_view reader always gets the strict redaction (task 0491).
    let (c, jbody) = get(addr, &format!("/api/support-report?sessions={s1}&audience=landlord&lang=uk&redact=none&format=json")).await;
    assert_eq!(c, 200, "{jbody}");
    let v = json(&jbody);
    assert_eq!(v["redaction"], "strict");
    assert_eq!(v["lang"], "uk");

    // With token, redact=none is honoured.
    let (c, jbody_auth) = get_auth(addr, "/api/support-report?sessions=s1&redact=none&format=json").await;
    assert_eq!(c, 200, "{jbody_auth}");
    assert_eq!(json(&jbody_auth)["redaction"], "none");

    // Plain text capped <= 2000 chars.
    let (c, txt) = get(addr, &format!("/api/support-report?sessions={s1}&format=text")).await;
    assert_eq!(c, 200, "{txt}");
    assert!(txt.chars().count() <= 2000);

    // Markdown & printable HTML return attachments without scripts.
    let raw_md =
        raw(addr, &format!("GET /api/support-report?sessions={s1}&format=md HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n")).await;
    assert!(raw_md.starts_with("HTTP/1.1 200"), "{raw_md}");
    assert!(raw_md.contains(&format!("filename=\"support-report-{s1}.md\"")), "{raw_md}");

    let raw_html =
        raw(addr, &format!("GET /api/support-report?sessions={s1}&format=html HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"))
            .await;
    assert!(raw_html.starts_with("HTTP/1.1 200"), "{raw_html}");
    assert!(raw_html.contains(&format!("filename=\"support-report-{s1}.html\"")), "{raw_html}");
    assert!(!raw_html.contains("<script"), "{raw_html}");
}

/// Task 0763: a request of the owner without `redact` gets a strict pack for a reader outside the
/// home, in every format; a named level wins.
#[tokio::test]
async fn a_support_report_without_redact_is_strict_for_the_provider_and_the_landlord() {
    let d = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now();
    let h = chrono::TimeDelta::hours;
    let meta = crate::model::SessionMeta {
        host: "narwhal-pc".into(),
        note: Some("Lynx Attic, router 192.168.77.1, on narwhal-pc".into()),
        ..meta_at("s1", Some("Lynx Attic"), now - h(8))
    };
    write_session(d.path(), &meta, now - h(6), None);
    let (addr, stop) = start(Live::new(), d.path().to_path_buf(), None).await;
    // (the query, the level of the pack)
    let rows = [
        ("", "strict"),
        ("&audience=isp", "strict"),
        ("&audience=landlord", "strict"),
        ("&audience=admin", "standard"),
        ("&audience=isp&redact=standard", "standard"),
        ("&audience=landlord&redact=none", "none"),
        ("&audience=admin&redact=strict", "strict"),
    ];
    for (query, level) in rows {
        for format in ["json", "text", "md", "html"] {
            let (code, body) = get(addr, &format!("/api/support-report?sessions=s1&format={format}{query}")).await;
            assert_eq!(code, 200, "{query} {format}: {body}");
            if format == "json" {
                assert_eq!(json(&body)["redaction"], level, "{query}");
            }
            let shown = ["Lynx", "192.168.77", "narwhal"].map(|v| body.contains(v));
            if level == "strict" {
                assert_eq!(shown, [false; 3], "{query} {format}: {body}");
            } else if format != "text" {
                assert_eq!(shown, [true; 3], "{query} {format}: {body}"); // the ticket text has no notes
            }
        }
    }
    let _ = stop.send(());
}

/// Task 0763, review f1: the id of a session holds the name of its point, and the name of a
/// download goes to the provider with the file. A strict pack is named by the time stamp only.
#[tokio::test]
async fn the_download_name_of_a_strict_pack_does_not_name_the_point() {
    let d = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now();
    let h = chrono::TimeDelta::hours;
    const STAMP: &str = "20261201T101010Z";
    // (the directory, the point, the name of a strict file)
    let rows = [
        (format!("{STAMP}_Lynx_Attic"), "Lynx Attic", STAMP),
        (format!("{STAMP}_12"), "12", STAMP),
        (format!("{STAMP}_attic-12"), "attic-12", STAMP),
        ("Lynx_Attic".to_string(), "Lynx Attic", "session"), // a person chose the name of the directory
    ];
    for (id, point, _) in &rows {
        write_session(d.path(), &meta_at(id, Some(point), now - h(8)), now - h(6), None);
    }
    let (addr, stop) = start(Live::new(), d.path().to_path_buf(), None).await;
    let head = async |id: &str, format: &str, query: &str| {
        let url = format!("/api/support-report?sessions={id}&format={format}{query}");
        let all = raw(addr, &format!("GET {url} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n")).await;
        assert!(all.starts_with("HTTP/1.1 200"), "{url}: {all}");
        all.split("\r\n\r\n").next().unwrap().to_string()
    };
    for (id, _, name) in &rows {
        for query in ["", "&audience=landlord", "&audience=admin&redact=strict"] {
            for format in ["json", "text", "md", "html"] {
                let head = head(id, format, query).await;
                assert!(!head.contains(id.as_str()), "{id} {format}: {head}");
                if matches!(format, "md" | "html") {
                    assert!(head.contains(&format!("filename=\"support-report-{name}.{format}\"")), "{id} {query}: {head}");
                }
            }
        }
        assert!(head(id, "md", "&redact=standard").await.contains(&format!("support-report-{id}.md")), "{id}");
    }
    let both = head(&format!("{},{}", rows[0].0, rows[1].0), "html", "").await;
    assert!(both.contains("filename=\"support-report-multi.html\""), "{both}");
    let _ = stop.send(());
}

/// A comparison and a support pack read several whole sessions. They take turns with every other
/// request of that kind (`report_build`): the analyzers of parallel requests would add up in
/// memory on a small device.
#[tokio::test]
async fn compare_and_support_pack_wait_for_the_build_permit() {
    let d = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now();
    let h = chrono::TimeDelta::hours;
    write_session(d.path(), &meta_at("s1", Some("Room 1"), now - h(8)), now - h(6), None);
    write_session(d.path(), &meta_at("s2", Some("Room 2"), now - h(4)), now - h(2), None);
    let (addr, st, stop) = start_with_state(Live::new(), d.path().to_path_buf()).await;
    for url in ["/api/compare?sessions=s1,s2", "/api/support-report?sessions=s1,s2&format=text"] {
        let busy = st.report_build.lock().await;
        let waiting = tokio::time::timeout(std::time::Duration::from_millis(400), get(addr, url)).await;
        assert!(waiting.is_err(), "{url} must wait while another report is being built");
        drop(busy);
        assert_eq!(get(addr, url).await.0, 200, "{url} runs when the permit is free");
    }
    let _ = stop.send(());
}

#[test]
fn session_events_from_a_long_session_are_the_newest_ones_and_the_cut_is_counted() {
    let d = tempfile::tempdir().unwrap();
    let mut lines: Vec<String> = (1..=10).map(|i| serde_json::to_string(&note_env(i, &format!("n{i}"))).unwrap()).collect();
    // Task 0328: a line of a newer format that renamed the fields of this one is named, and it
    // does not count as a kept line.
    lines.insert(5, format!(r#"{{"v":{},"seq":99,"time":"x"}}"#, crate::model::SCHEMA_VERSION + 1));
    let day = note_env(1, "x").ts.format("%Y%m%d").to_string();
    std::fs::write(d.path().join(format!("events-{day}.jsonl")), lines.join("\n") + "\n").unwrap();

    let r = super::super::sessions::recent_events(d.path(), 3, 5);
    let texts: Vec<String> = r.events.iter().map(|e| serde_json::to_value(&e.rec).unwrap()["text"].as_str().unwrap().to_string()).collect();
    assert_eq!(texts, ["n10", "n9", "n8"], "newest first, from the newest lines");
    assert_eq!((r.skipped_lines, r.newer_lines, r.cut_lines), (0, 1, 5));
    let r = super::super::sessions::recent_events(d.path(), 3, 10);
    assert_eq!((r.newer_lines, r.cut_lines), (1, 0));
}

#[tokio::test]
async fn the_support_dialog_says_what_standard_redaction_does_not_hide() {
    let d = tempfile::tempdir().unwrap();
    let (addr, stop) = start(Live::new(), d.path().to_path_buf(), None).await;
    let (_, page) = get(addr, "/").await;
    assert!(page.contains(r#"data-i18n="sup.red_note""#), "the dialog has the note next to the download buttons");
    for (file, must_say) in [("locale_en.js", "Only Strict also hides IP addresses"), ("locale_uk.js", "лише сувора")] {
        let (code, js) = get(addr, &format!("/js/{file}")).await;
        assert_eq!(code, 200, "{file}");
        let note = js.lines().find(|l| l.contains("sup.red_note")).unwrap_or_else(|| panic!("{file} has no sup.red_note"));
        assert!(note.contains(must_say) && note.contains("SSID"), "{file}: {note}");
    }
    let _ = stop.send(());
}

#[tokio::test]
async fn the_disk_permit_stays_with_the_read_when_the_client_disconnects() {
    // A blocking read cannot be cancelled. If its permit went away with the handler, more reads
    // than `MAX_DISK_READS` would run at the same time.
    let d = tempfile::tempdir().unwrap();
    let (_addr, st, stop) = start_with_state(Live::new(), d.path().to_path_buf()).await;
    let all = st.disk.available_permits();
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let handler_state = st.clone();
    let handler = tokio::spawn(async move {
        super::super::blocking(&handler_state, move || {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
        })
        .await
    });
    tokio::task::spawn_blocking(move || started_rx.recv().unwrap()).await.unwrap();
    handler.abort(); // the client is gone
    let _ = handler.await;
    assert_eq!(st.disk.available_permits(), all - 1, "the read still runs, so its permit is still taken");
    release_tx.send(()).unwrap();
    let freed = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while st.disk.available_permits() != all {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(freed.is_ok(), "the permit is free when the read ends");
    let _ = stop.send(());
}

/// Task 0337: the event timeline shows the gap of a restart that the report uses. A writer
/// before task 0331 counted `gap_s` from the last heartbeat (80 s); the last line of the run
/// before is a sample at 89 s, and a host line at 95 s (a stream that does not count) is the last
/// write. The `start` of run 2 at 100 s stored 20 s; the report and the timeline say 11 s.
#[test]
fn the_event_timeline_shows_the_restart_gap_of_the_report() {
    use crate::model::{IfaceRole, PathState, Sample};
    use crate::store::synth::{self, SynthSession};
    let d = tempfile::tempdir().unwrap();
    let t0 = chrono::DateTime::parse_from_rfc3339("2026-06-01T12:00:00Z").unwrap().to_utc();
    let at = |s: i64| t0 + chrono::TimeDelta::seconds(s);
    let sample = Record::Sample(Sample {
        iface: "eth0".into(),
        role: IfaceRole::Ethernet,
        link: Default::default(),
        state: PathState::Ok,
        ..base_sample()
    });
    let start = Record::Event(EventKind::Start { version: "x".into(), gap_s: Some(20.0), boot_id: "b".into(), prev_boot_id: None });
    let mut s = SynthSession::create(d.path(), &synth::meta("S", t0), t0).unwrap();
    s.write(at(0), vec![sample.clone()]);
    s.write(at(80), vec![Record::Heartbeat { uptime_s: 80.0 }]);
    s.write(at(89), vec![sample]);
    s.write(at(95), vec![Record::Host(Default::default())]);
    let (mut s, _) = s.restart("r2", "b", at(100)).unwrap();
    s.write(at(100), vec![start]);
    let r = super::super::sessions::recent_events(s.dir(), 10, 100);
    let gaps: Vec<_> = r.events.iter().filter_map(|e| serde_json::to_value(&e.rec).unwrap().get("gap_s").cloned()).collect();
    assert_eq!(gaps, [serde_json::json!(11.0)], "the timeline gap is the reader gap, not the stored 20 s");
    // Review 0337 r1 f4: the same gap as the one that a full load of the folder reports.
    let report = crate::session::load(s.dir(), &crate::session::LoadOpts::default()).unwrap().report;
    let named = format!("monitor was not running for {}s", gaps[0].as_f64().unwrap());
    assert!(report.monitor_gaps.iter().any(|g| g.ends_with(&named)), "{named:?} in {:?}", report.monitor_gaps);
}

/// What one path does in one tick of [`list_session`].
#[derive(Clone, Copy, PartialEq)]
enum Tick {
    Up,
    /// The router does not answer.
    Down,
    /// The router does not answer, while the host scans for Wi-Fi networks: a fault of the
    /// measuring host (an observer episode).
    ScanDown,
    /// No carrier and no address.
    NoLink,
}

fn list_sample(iface: &str, role: crate::model::IfaceRole, t: Tick) -> Record {
    use crate::model::{LinkState, MultiResult, PathState, ProbeResult, Sample};
    let (state, ok) = match t {
        Tick::Up => (PathState::Ok, true),
        Tick::Down | Tick::ScanDown => (PathState::LanDown, false),
        Tick::NoLink => (PathState::LinkDown, false),
    };
    Record::Sample(Sample {
        iface: iface.into(),
        role,
        link: Some(LinkState { present: true, up: true, carrier: t != Tick::NoLink, ..LinkState::default() }),
        gw: (t != Tick::NoLink).then(|| if ok { ProbeResult::ok(4.0) } else { ProbeResult::fail("timeout") }),
        net: MultiResult { ok: if ok { 3 } else { 0 }, of: 3, rtt_ms: ok.then_some(12.0), host_ms: None },
        state,
        scan_active: t == Tick::ScanDown,
        freq_mhz: (role == crate::model::IfaceRole::Wifi).then_some(5180),
        ..base_sample()
    })
}

/// What `wlo1` and `eth0` do in second `i` of run `run` (0 or 1); `None`: the path is not in the run.
type Plan = fn(usize, i64) -> [Option<Tick>; 2];

/// A closed session `id` of 600 s per run (one run, or two with a restart 100 s after the first),
/// with the `summary.json` that the live loop wrote: `live_pct` (its last run, observer ticks
/// counted, 0 when unmeasured, as before task 0261).
fn list_session(data: &std::path::Path, id: &str, runs: usize, plan: Plan, live_pct: f64) {
    list_session_gap(data, id, runs, plan, live_pct, 100);
}

/// [`list_session`] with a restart `gap_s` seconds after the end of the first run.
fn list_session_gap(data: &std::path::Path, id: &str, runs: usize, plan: Plan, live_pct: f64, gap_s: i64) {
    use crate::model::IfaceRole::{Ethernet, Wifi};
    use crate::store::synth::{self, SynthSession};
    let t0 = chrono::Utc::now() - chrono::TimeDelta::hours(3);
    let at = |run: usize, i: i64| t0 + chrono::TimeDelta::seconds((600 + gap_s) * run as i64 + i);
    let mut s = SynthSession::create(data, &synth::meta(id, t0), t0).unwrap();
    for run in 0..runs {
        if run > 0 {
            s = s.restart(&format!("r{run}"), "b", at(run, 0)).unwrap().0;
            let start = EventKind::Start { version: "x".into(), gap_s: Some(gap_s as f64), boot_id: "b".into(), prev_boot_id: None };
            s.write(at(run, 0), vec![Record::Event(start)]);
        }
        for i in 0..600 {
            let [w, e] = plan(run, i);
            let recs = [w.map(|t| list_sample("wlo1", Wifi, t)), e.map(|t| list_sample("eth0", Ethernet, t))];
            s.write(at(run, i), recs.into_iter().flatten().collect());
        }
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    let last = at(runs - 1, 599);
    std::fs::write(dir.join("heartbeat"), serde_json::json!({"ts": last, "boot_id": "b", "mono_ns": 0}).to_string()).unwrap();
    std::fs::write(dir.join("summary.json"), serde_json::json!({"availability_pct": live_pct, "verdict": "all_ok"}).to_string()).unwrap();
}

fn in_(i: i64, from: i64, to: i64) -> bool {
    (from..to).contains(&i)
}

/// `Down` in seconds `from..to`, else `Up`.
fn down_in(i: i64, from: i64, to: i64) -> Tick {
    if in_(i, from, to) { Tick::Down } else { Tick::Up }
}

/// Task 0261 (owner rule 2026-12-08): the session list reads the report when the web has built
/// one, so it gives the report's number; before that it falls back to `summary.json`.
#[tokio::test]
async fn the_session_list_gives_the_availability_of_the_report() {
    use Tick::{NoLink, ScanDown, Up};
    // (session, runs, plan, summary.json of the live loop, the report's number)
    let rows: [(&str, usize, Plan, f64, Option<f64>); 4] = [
        // (a) The host scanned during the Wi-Fi drop: the report leaves the 10 ticks out.
        ("host", 1, |_, i| [Some(if in_(i, 200, 210) { ScanDown } else { Up }), Some(Up)], 98.33, Some(100.0)),
        // (a) A host fault inside an outage of both paths: the outage stays network downtime.
        (
            "host-in-outage",
            1,
            |_, i| [Some(if in_(i, 210, 215) { ScanDown } else { down_in(i, 200, 230) }), Some(down_in(i, 200, 230))],
            95.0,
            Some(95.0),
        ),
        // (b) Restarted: the outage is in run 1, and wlo1 has no link in run 2; summary.json is run 2 only.
        (
            "restart",
            2,
            |run, i| [Some(if run == 1 { NoLink } else { Up }), Some(if run == 0 { down_in(i, 100, 130) } else { Up })],
            100.0,
            Some(97.5),
        ),
        // (d) No path had link: no number, never 0.00.
        ("unmeasured", 1, |_, _| [None, Some(NoLink)], 0.0, None),
    ];
    let d = tempfile::tempdir().unwrap();
    let data = d.path().to_path_buf();
    tokio::task::spawn_blocking(move || rows.iter().for_each(|&(id, runs, plan, live, _)| list_session(&data, id, runs, plan, live)))
        .await
        .unwrap();
    let (addr, stop) = start(Live::new(), d.path().to_path_buf(), None).await;
    let listed = |v: &serde_json::Value, id: &str| {
        v["sessions"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap_or_else(|| panic!("{id} not listed: {v}"))["availability_pct"]
            .clone()
    };
    let before = json(&get(addr, "/api/sessions").await.1);
    let (mut got, mut want) = (Vec::new(), Vec::new());
    for (id, _, _, live, report) in rows {
        assert_eq!(listed(&before, id), serde_json::json!(live), "{id}: no report yet: summary.json");
        let (code, body) = get(addr, &format!("/api/report?session={id}")).await;
        assert_eq!(code, 200, "{body}");
        // The report's number: the lowest path with measured ticks.
        let ifaces = json(&body)["ifaces"].as_array().unwrap().clone();
        let lowest =
            ifaces.iter().filter(|i| i["ticks"].as_u64() > Some(0)).filter_map(|i| i["availability_pct"].as_f64()).min_by(f64::total_cmp);
        let after = json(&get(addr, "/api/sessions").await.1);
        got.push((id, lowest.map(|v| format!("{v:.2}")), listed(&after, id).as_f64().map(|v| format!("{v:.2}"))));
        want.push((id, report.map(|v| format!("{v:.2}")), report.map(|v| format!("{v:.2}"))));
    }
    assert_eq!(got, want, "(session, report, list after the report)");
    let _ = stop.send(());
}

/// Task 0470 r1 f1: when the session list gives the availability of the report, it gives the
/// coverage of the same report beside it. summary.json covers the last run only, so it never sees
/// the 2 h between two runs.
#[tokio::test]
async fn the_session_list_gives_the_coverage_of_the_report_with_its_availability() {
    let d = tempfile::tempdir().unwrap();
    let data = d.path().to_path_buf();
    // Two fully measured runs of 600 s, 2 h apart: the summary.json of run 2 says 100 % measured.
    tokio::task::spawn_blocking(move || list_session_gap(&data, "gap", 2, |_, _| [Some(Tick::Up), Some(Tick::Up)], 100.0, 7200))
        .await
        .unwrap();
    let (addr, stop) = start(Live::new(), d.path().to_path_buf(), None).await;
    let (code, body) = get(addr, "/api/report?session=gap").await;
    assert_eq!(code, 200, "{body}");
    let first = json(&body)["ifaces"][0].clone();
    assert_eq!(first["coverage"]["no_data_s"], 7200, "the report: no data 2:00:00 {first}");
    let list = json(&get(addr, "/api/sessions").await.1);
    let entry = list["sessions"].as_array().unwrap().iter().find(|s| s["id"] == "gap").unwrap().clone();
    assert_eq!(entry["availability_pct"], 100.0, "the availability of the report");
    // 1200 measured of 8400 s: 14 %, the note of the report.
    assert_eq!(entry["measured_pct"], 14, "the coverage of the same report: {entry}");
    assert_eq!(entry["measured_pct"], first["coverage_note_pct"]);
    let _ = stop.send(());
}
