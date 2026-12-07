//! Tests of the sessions tab (`api/sessions.rs`): the list, the history and the support report.

use crate::demo::{demo_summary, write_session};
use crate::live::Live;
use crate::model::{EventKind, Record, SessionMeta};
use crate::test_util::*;
use crate::{WebRouterOpts, serve_on_with_opts};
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
    };
    let (h, _) = crate::store::open(d.path(), meta, &lw_config::Storage::default(), Live::new()).await.unwrap();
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
    assert_eq!(get(addr, "/api/support-report?sessions=s1&lang=ru").await.0, 400);

    // JSON pack + unauthenticated open_view clamps redact=none down to standard.
    let (c, jbody) = get(addr, "/api/support-report?sessions=s1&audience=landlord&lang=uk&redact=none&format=json").await;
    assert_eq!(c, 200, "{jbody}");
    let v = json(&jbody);
    assert_eq!(v["redaction"], "standard");
    assert_eq!(v["lang"], "uk");

    // With token, redact=none is honoured.
    let (c, jbody_auth) = get_auth(addr, "/api/support-report?sessions=s1&redact=none&format=json").await;
    assert_eq!(c, 200, "{jbody_auth}");
    assert_eq!(json(&jbody_auth)["redaction"], "none");

    // Plain text capped <= 2000 chars.
    let (c, txt) = get(addr, "/api/support-report?sessions=s1&format=text").await;
    assert_eq!(c, 200, "{txt}");
    assert!(txt.chars().count() <= 2000);

    // Markdown & printable HTML return attachments without scripts.
    let raw_md =
        raw(addr, &format!("GET /api/support-report?sessions=s1&format=md HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n")).await;
    assert!(raw_md.starts_with("HTTP/1.1 200"), "{raw_md}");
    assert!(raw_md.contains("filename=\"support-report-s1.md\""), "{raw_md}");

    let raw_html =
        raw(addr, &format!("GET /api/support-report?sessions=s1&format=html HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n")).await;
    assert!(raw_html.starts_with("HTTP/1.1 200"), "{raw_html}");
    assert!(raw_html.contains("filename=\"support-report-s1.html\""), "{raw_html}");
    assert!(!raw_html.contains("<script"), "{raw_html}");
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
    use crate::model::{Envelope, IfaceRole, PathState, Sample, Stream};
    let d = tempfile::tempdir().unwrap();
    let t0 = chrono::DateTime::parse_from_rfc3339("2026-06-01T12:00:00Z").unwrap().to_utc();
    let line = |run: &str, seq: u64, s: i64, rec: Record| Envelope {
        v: 1,
        run: run.into(),
        seq,
        ts: t0 + chrono::TimeDelta::seconds(s),
        mono_ns: 0,
        rec,
    };
    let sample = Record::Sample(Sample {
        iface: "eth0".into(),
        role: IfaceRole::Ethernet,
        link: Default::default(),
        gw: None,
        isp: None,
        net: Default::default(),
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state: PathState::Ok,
        speedtest_active: false,
        scan_active: false,
        overrun: false,
        t: None,
        freq_mhz: None,
        pkt_delta: None,
    });
    let start = Record::Event(EventKind::Start { version: "x".into(), gap_s: Some(20.0), boot_id: "b".into(), prev_boot_id: None });
    let files: [(Stream, Vec<Envelope>); 3] = [
        (Stream::Samples, vec![line("r1", 1, 0, sample.clone()), line("r1", 3, 89, sample)]),
        (Stream::Events, vec![line("r1", 2, 80, Record::Heartbeat { uptime_s: 80.0 }), line("r2", 5, 100, start)]),
        (Stream::Host, vec![line("r1", 4, 95, Record::Host(Default::default()))]),
    ];
    for (stream, envs) in files {
        let body: String = envs.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
        std::fs::write(d.path().join(format!("{}-20260601.jsonl", stream.name())), body).unwrap();
    }
    let r = super::super::sessions::recent_events(d.path(), 10, 100);
    let gaps: Vec<_> = r.events.iter().filter_map(|e| serde_json::to_value(&e.rec).unwrap().get("gap_s").cloned()).collect();
    assert_eq!(gaps, [serde_json::json!(11.0)], "the timeline gap is the reader gap, not the stored 20 s");
    // Review 0337 r1 f4: the same gap as the one that a full load of the folder reports.
    let report = crate::session::load(d.path(), &crate::session::LoadOpts::default()).unwrap().report;
    let named = format!("monitor was not running for {}s", gaps[0].as_f64().unwrap());
    assert!(report.monitor_gaps.iter().any(|g| g.ends_with(&named)), "{named:?} in {:?}", report.monitor_gaps);
}
