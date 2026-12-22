//! Task 0508: the memory of the service after many whole-session web builds. Run on purpose, one
//! test at a time (VmRSS is per process; Linux only):
//! `cargo test --release -p lw-web build_rss -- --ignored --nocapture --test-threads=1`
//!
//! glibc keeps one malloc arena per thread that allocated. When every build ran on another thread
//! of the blocking pool, the service kept one analysis worth of memory per such thread.

use crate::limits::BUILD_RSS_BOUND_KB;
use crate::live::Live;
use crate::model::*;
use crate::store::synth::{self, SynthSession};
use crate::test_util::start_with_state;
use chrono::{DateTime, Duration as TimeDelta, Utc};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Days of the synthetic session: the length of the lab session of task 0244.
const DAYS: i64 = 5;
/// Support packs in the test (after one report), as in the measurement of task 0508.
const BUILDS: usize = 24;
/// The support packs of one round: every audience and language, as the support dialog offers.
const PAIRS: [(&str, &str); 6] = [("isp", "en"), ("isp", "uk"), ("landlord", "en"), ("landlord", "uk"), ("admin", "en"), ("admin", "uk")];

/// Threads of the blocking pool that other work keeps busy at the same time. The service has such
/// work all the time (history reads, file reads of the live loop), so its pool has many threads.
const OTHER_BLOCKING: usize = 8;

/// Makes the blocking pool hold [`OTHER_BLOCKING`] threads: as many tasks wait for each other.
async fn busy_pool() {
    let all = std::sync::Arc::new(std::sync::Barrier::new(OTHER_BLOCKING));
    let tasks = (0..OTHER_BLOCKING).map(|_| {
        let all = all.clone();
        tokio::task::spawn_blocking(move || {
            all.wait();
        })
    });
    for t in futures::future::join_all(tasks).await {
        t.unwrap();
    }
}

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()))
        .unwrap_or(0)
}

fn sample(iface: &str, role: IfaceRole, state: PathState, gw_rtt: f64) -> Record {
    let bad = matches!(state, PathState::LanDown | PathState::IspDown);
    Record::Sample(Sample {
        v6: Default::default(),
        iface: iface.into(),
        role,
        link: Some(LinkState::default()),
        gw: Some(if bad { ProbeResult::fail("timeout") } else { ProbeResult::ok(gw_rtt) }),
        isp: None,
        net: MultiResult { ok: if bad { 0 } else { 3 }, of: 3, rtt_ms: Some(15.0), host_ms: None },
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
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    })
}

/// The records of second `i`: the shape of the `Gen` of `lw-session` perf_tests (two paths, an
/// 8 s Wi-Fi outage per 3024 s, every 4th also on Ethernet; Wi-Fi, channel and host records every
/// 10 s; roams), with the counters and heartbeats of its `collector_lines`.
fn tick(i: i64) -> Vec<Record> {
    const STEP: i64 = 7 * 86_400 / 200;
    let (k, off) = (i / STEP, i % STEP);
    let bad_w = (1000..1008).contains(&off);
    let line = k % 4 == 0;
    let mut out = Vec::with_capacity(8);
    if off == 1000 || off == 1008 {
        let (from, to) = if bad_w { (PathState::Ok, PathState::LanDown) } else { (PathState::LanDown, PathState::Ok) };
        out.push(Record::Event(EventKind::StateChange { iface: "wlo1".into(), from, to, prev_duration_s: 1000.0 }));
    }
    let w = match (bad_w, line) {
        (true, true) => PathState::IspDown,
        (true, false) => PathState::LanDown,
        _ => PathState::Ok,
    };
    out.push(sample("wlo1", IfaceRole::Wifi, w, 3.0 + (i % 7) as f64));
    out.push(sample("eth0", IfaceRole::Ethernet, if bad_w && line { PathState::IspDown } else { PathState::Ok }, 1.0));
    if i % 10 == 0 {
        out.extend(ten_second_records(i));
    }
    if i % 1200 == 600 {
        let (from_bssid, to_bssid) = (Some("02:00:00:00:00:01".into()), Some("02:00:00:00:00:02".into()));
        out.push(Record::Event(EventKind::Roam { iface: "wlo1".into(), from_bssid, to_bssid, not_before: None }));
    }
    if i % 5 == 0 {
        let link = |iface: &str| LinkCounters {
            iface: iface.into(),
            rx_dropped: Some((i / 600) as u64),
            speed_mbps: Some(1000),
            ..Default::default()
        };
        out.push(Record::Counters(RunCounters { secs: Some(5.0), links: vec![link("wlo1"), link("eth0")], ..Default::default() }));
    }
    out
}

fn ten_second_records(i: i64) -> [Record; 4] {
    let host = HostSample { cpu_pct: Some(10.0 + (i % 13) as f64), mem_used_pct: Some(40.0), temp_c: Some(55.0), ..Default::default() };
    let station = WifiStation {
        iface: "wlo1".into(),
        connected: true,
        bssid: Some("02:00:00:00:00:01".into()),
        freq_mhz: Some(5180),
        channel: Some(36),
        signal_dbm: Some(-55 - (i % 9) as i32),
        tx_retries: Some((i / 10) as u32),
        ..Default::default()
    };
    let load = ChannelLoad {
        iface: "wlo1".into(),
        freq_mhz: 5180,
        busy_pct: 20.0 + (i % 11) as f64,
        rx_pct: Some(10.0),
        tx_pct: Some(1.0),
        interval_ms: 10_000,
        ..Default::default()
    };
    [Record::Host(host), Record::Wifi(station), Record::ChannelLoad(load), Record::Heartbeat { uptime_s: i as f64 }]
}

/// Writes the session `S` of [`DAYS`] days into `data`; the writer is gone when this returns.
fn write_session(data: &std::path::Path, t0: DateTime<Utc>) {
    let mut s = SynthSession::create(data, &synth::meta("S", t0), t0).unwrap();
    for i in 0..DAYS * 86_400 {
        s.write(t0 + TimeDelta::seconds(i), tick(i));
    }
    s.wait_compressions();
    s.finish().unwrap();
}

/// GET with a long timeout: one support pack of a 5-day session takes seconds.
async fn get_slow(addr: SocketAddr, path: &str) -> u16 {
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    tokio::time::timeout(Duration::from_secs(300), s.read_to_end(&mut buf)).await.unwrap().unwrap();
    let head = String::from_utf8_lossy(&buf[..buf.len().min(64)]).into_owned();
    head.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0)
}

/// The reproduction of task 0508: the report of a session that is not running, then support packs
/// (6 per round, sent at the same time, as the six downloads of the support dialog), 24 packs.
/// Before each round other work holds [`OTHER_BLOCKING`] pool threads, as in the service. VmRSS
/// after the last build stays within [`BUILD_RSS_BOUND_KB`], and it does not grow with the number
/// of builds (after round 4 at most 25 % above round 1).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "perf measurement; run explicitly (release build, Linux)"]
async fn build_rss_after_24_whole_session_builds_stays_under_the_bound() {
    let d = tempfile::tempdir_in(std::env::var_os("LINKWATCH_PERF_DIR").unwrap_or_else(|| std::env::temp_dir().into())).unwrap();
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let data = d.path().to_path_buf();
    tokio::task::spawn_blocking(move || write_session(&data, t0)).await.unwrap();
    let (addr, _st, stop) = start_with_state(Live::new(), d.path().to_path_buf()).await;
    let rss0 = rss_kb();
    assert_eq!(get_slow(addr, "/api/report?session=S").await, 200, "the report of a session that is not running");
    println!("build-rss: before {rss0} kB; after the report {} kB", rss_kb());
    let mut after_round = Vec::new();
    for round in 1..=BUILDS / PAIRS.len() {
        busy_pool().await;
        let reqs = PAIRS.iter().map(|(aud, lang)| format!("/api/support-report?sessions=S&format=json&audience={aud}&lang={lang}"));
        let codes = futures::future::join_all(reqs.map(|url| async move { get_slow(addr, &url).await })).await;
        assert!(codes.iter().all(|c| *c == 200), "round {round}: {codes:?}");
        after_round.push(rss_kb());
        println!("build-rss: after round {round} ({} builds) {} kB", 1 + round * PAIRS.len(), rss_kb());
    }
    let end = rss_kb();
    println!("build-rss: at the end {end} kB; bound {BUILD_RSS_BOUND_KB} kB");
    let _ = stop.send(());
    assert!(end > 0, "no /proc/self/status: run on Linux");
    assert!(end <= BUILD_RSS_BOUND_KB, "VmRSS {end} kB after {BUILDS} builds; the bound is {BUILD_RSS_BOUND_KB} kB");
    let (first, last) = (after_round[0], *after_round.last().unwrap());
    assert!(last <= first + first / 4, "VmRSS grows with the builds: {after_round:?} kB after each round");
}

/// A build that panics gives 500 and frees the build permit; the next build runs and gives its
/// result (the build thread caught the panic and goes on).
#[tokio::test]
async fn a_build_that_panics_gives_500_and_the_next_build_runs() {
    let d = tempfile::tempdir().unwrap();
    let (_addr, st, stop) = start_with_state(Live::new(), d.path().to_path_buf()).await;
    let Ok(permit) = super::build_permit(&st).await else { panic!("the build permit is free") };
    let r: Result<u32, _> = super::blocking_build(&st, permit, || panic!("test: a build panics")).await;
    assert_eq!(r.err().map(|e| e.0), Some(axum::http::StatusCode::INTERNAL_SERVER_ERROR));
    let Ok(Ok(permit)) = tokio::time::timeout(Duration::from_secs(5), super::build_permit(&st)).await else {
        panic!("the permit is free after the panic")
    };
    let r = tokio::time::timeout(Duration::from_secs(5), super::blocking_build(&st, permit, || 7)).await;
    assert_eq!(r.expect("the next build runs").ok(), Some(7));
    let _ = stop.send(());
}

/// A blocking read that is not a build (`blocking`) does not wait for a running build.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_history_read_runs_while_a_build_runs() {
    let d = tempfile::tempdir().unwrap();
    let (_addr, st, stop) = start_with_state(Live::new(), d.path().to_path_buf()).await;
    let (started_tx, started_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let Ok(permit) = super::build_permit(&st).await else { panic!("the build permit is free") };
    let st2 = st.clone();
    let build = tokio::spawn(async move {
        super::blocking_build(&st2, permit, move || {
            let _ = started_tx.send(());
            release_rx.recv_timeout(Duration::from_secs(30)).is_ok()
        })
        .await
    });
    started_rx.await.unwrap();
    let read = tokio::time::timeout(Duration::from_secs(5), super::blocking(&st, || 1)).await;
    assert_eq!(read.expect("the read must not wait for the build").ok(), Some(1));
    release_tx.send(()).unwrap();
    assert_eq!(build.await.unwrap().ok(), Some(true), "the build ends when it is let go");
    let _ = stop.send(());
}
