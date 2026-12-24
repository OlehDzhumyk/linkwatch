//! Tests of the event `reader_state` (task 0667). The tracker runs on a time that the test gives.

use super::*;
use crate::config::Config;
use crate::fs_network_facts::{ctx_on, events_so_far};
use crate::model::{IfaceRole, ScanBss, SurveyEntry, WifiStation};
use crate::public_addr_task::{PathNet, PathPlan, public_addr_loop};
use crate::wifi_tasks::{WifiPoll, WifiRead, read_scan};
use anyhow::anyhow;
use lw_sense::wifi::netlink::{BadReply, NoAnswer};
use std::io;
use std::net::SocketAddrV4;

const R: ReaderName = ReaderName::RouterUpnp;
const NO_ANSWER: Read = Read::Bad(ReaderWhy::NoAnswer);

fn wall(s: u64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_770_000_000, 0).unwrap() + Duration::from_secs(s)
}

/// The host is awake: both clocks run.
fn at(s: u64) -> At {
    At { mono: Duration::from_secs(s), wall: wall(s) }
}

/// State, cause, count of hidden changes and the time of the change of each event, with the second of its read.
type Row = (u64, ReaderState, Option<ReaderWhy>, Option<u32>, Option<DateTime<Utc>>);

/// The event of one read, with a place in the session.
fn note(t: &mut Tracker, reader: ReaderName, iface: Option<&str>, read: Read, at: At) -> Option<ReaderStateEvent> {
    let mut told = None;
    t.note(reader, iface, read, at, |e, _| {
        told = Some(e);
        true
    });
    told
}

fn run(reads: impl IntoIterator<Item = (u64, Read)>) -> Vec<Row> {
    let mut t = Tracker::default();
    let events = reads.into_iter().filter_map(|(s, read)| Some((s, note(&mut t, R, None, read, at(s))?)));
    events.map(|(s, e)| (s, e.state, e.why, e.changes, e.since)).collect()
}

/// H1, H2 and H3.
#[test]
fn the_third_failed_read_in_sequence_is_failed_and_the_next_good_one_ends_it() {
    let failed = |s, since| (s, ReaderState::Failed, Some(ReaderWhy::NoAnswer), None, since);
    let on = |s, since| (s, ReaderState::On, None, None, since);
    // H1: one and two lost answers write nothing, and a good read starts the count again.
    let lost = [(0, Read::Good), (900, NO_ANSWER), (915, NO_ANSWER), (930, Read::Good), (945, NO_ANSWER), (960, NO_ANSWER)];
    assert_eq!(run(lost), [on(0, None)]);
    assert_eq!(run(lost.into_iter().chain([(975, NO_ANSWER), (990, NO_ANSWER)])), [on(0, None), failed(975, None)]);
    // H2: one event when it works again. H3: the first reads fail, so the first word is `failed`, never `on`.
    let first = [(0, NO_ANSWER), (15, NO_ANSWER), (30, NO_ANSWER), (45, NO_ANSWER), (700, Read::Good), (715, Read::Good)];
    assert_eq!(run(first), [failed(30, None), on(700, None)]);
    // A change inside the 10 minutes comes later, with its own time.
    let soon = [(0, NO_ANSWER), (15, NO_ANSWER), (30, NO_ANSWER), (45, Read::Good), (615, Read::Good), (630, Read::Good)];
    assert_eq!(run(soon), [failed(30, None), on(630, Some(wall(45)))]);
}

/// I2: a reader that changes at each read writes an event each 10 minutes, and the counts lose no change.
#[test]
fn a_reader_that_changes_all_day_writes_one_event_in_10_minutes() {
    let flap = |i: u64| if i.is_multiple_of(2) { Read::Good } else { Read::Off };
    // 1000 changes in one minute, then silence, then one more read.
    let mut t = Tracker::default();
    let burst = |i: u64| At { mono: Duration::from_millis(i * 60), wall: wall(0) };
    let early: Vec<_> = (0..1000).filter_map(|i| note(&mut t, R, None, flap(i), burst(i))).collect();
    assert_eq!(early.len(), 1);
    let late = note(&mut t, R, None, flap(999), at(600)).unwrap();
    assert_eq!((late.state, late.changes), (ReaderState::Off, Some(998)), "999 changes after the first one: this one and 998");

    let day = run((0..86_400).map(|s| (s, flap(s))));
    assert_eq!(day.len(), 144);
    let changes: u64 = day.iter().map(|e| 1 + u64::from(e.3.unwrap_or(0))).sum();
    assert_eq!(changes, day.last().unwrap().0 + 1, "each change up to the last event is an event or in a count");
}

#[test]
fn a_change_there_and_back_is_not_lost() {
    let reads = [(0, Read::Good), (10, Read::Off), (20, Read::Good), (600, Read::Good), (610, Read::Off)];
    let want = [(0, ReaderState::On, None, None, None), (600, ReaderState::On, None, Some(1), Some(wall(20)))];
    assert_eq!(run(reads), want);
    // A failed read is no moment to say "on": the held-back change waits for the next good read.
    let reads = [(0, Read::Good), (10, Read::Off), (20, Read::Good), (600, NO_ANSWER), (615, Read::Good)];
    let want = [(0, ReaderState::On, None, None, None), (615, ReaderState::On, None, Some(1), Some(wall(20)))];
    assert_eq!(run(reads), want);
}

/// H7: reads are counted, not time, so a night between two reads neither hides a failure nor makes one. The
/// bound uses the time awake.
#[test]
fn a_sleep_between_two_reads_makes_no_state_of_its_own() {
    const NIGHT: u64 = 8 * 3600;
    let after = |s: u64| At { mono: Duration::from_secs(s), wall: wall(s + NIGHT) };
    let mut t = Tracker::default();
    let mut note = |read, at| note(&mut t, R, None, read, at).map(|e| (e.state, e.since));
    assert_eq!(note(Read::Good, at(0)), Some((ReaderState::On, None)));
    assert_eq!(note(NO_ANSWER, at(590)), None);
    assert_eq!(note(NO_ANSWER, after(595)), None, "the second lost answer, 8 hours later");
    assert_eq!(note(NO_ANSWER, after(610)), Some((ReaderState::Failed, None)));
    // The Wi-Fi is back some seconds after the wake: held back, then with its time.
    assert_eq!(note(Read::Good, after(620)), None);
    assert_eq!(note(Read::Good, after(1210)), Some((ReaderState::On, Some(wall(620 + NIGHT)))));
}

#[test]
fn a_new_count_of_dns_servers_is_a_change_and_each_path_has_its_own_state() {
    let mut t = Tracker::default();
    let dns = |ipv6| Read::Dns(LeftOut { ipv6, other_port: 1 });
    let mut counts = |n, s| note(&mut t, ReaderName::DnsServers, None, dns(n), at(s)).map(|e| (e.state, e.left_out_ipv6, e.left_out_port));
    assert_eq!(counts(0, 0), Some((ReaderState::On, Some(0), Some(1))));
    assert_eq!(counts(0, 700), None);
    assert_eq!(counts(2, 760), Some((ReaderState::On, Some(2), Some(1))));
    let mut stun = |iface, read| note(&mut t, ReaderName::Stun, Some(iface), read, at(760)).map(|e| (e.iface, e.state));
    assert_eq!(stun("wlo1", Read::Good), Some((Some("wlo1".into()), ReaderState::On)));
    assert_eq!(stun("eth0", Read::Off), Some((Some("eth0".into()), ReaderState::Off)));
}

/// The reader events of `events`: reader, path, state, cause.
fn states(events: Vec<EventKind>) -> Vec<(ReaderName, Option<String>, ReaderState, Option<ReaderWhy>)> {
    let state = |e| if let EventKind::ReaderState(e) = e { Some((e.reader, e.iface, e.state, e.why)) } else { None };
    events.into_iter().filter_map(state).collect()
}

fn wifi_path(ctx: &Ctx) {
    ctx.ifaces.add_new(vec![("wlx9".into(), IfaceRole::Wifi)]);
}

/// H4 (off, not here) and H8: what is known without a read has its own state, and a path without a reader too.
#[tokio::test]
async fn off_by_config_and_not_on_this_host_are_two_states() {
    use ReaderName::{RouterUpnp, Stun, WifiNotices, WifiScan, WifiStation, WifiSurvey};
    use ReaderState::{NotHere, Off};
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::default();
    cfg.intervals.scan_s = 0;
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], cfg).await;
    let mut feed = ctx.live.feed.subscribe();
    let eth = || Some("eth0".to_string());
    let wlx = || Some("wlx9".to_string());

    // Twice: the task says it each minute, the session has it once.
    note_fixed_states(&ctx, true);
    note_fixed_states(&ctx, true);
    let no_wifi = |why| [WifiStation, WifiSurvey, WifiScan, WifiNotices].map(|r| (r, None, NotHere, Some(why)));
    let mut want = vec![(RouterUpnp, None, Off, None), (Stun, eth(), Off, None)];
    want.extend(no_wifi(ReaderWhy::NoSource));
    assert_eq!(states(events_so_far(&ctx, &mut feed).await), want);

    // A Wi-Fi path joins: only the scan is off by config; the others wait for their first read.
    wifi_path(&ctx);
    note_fixed_states(&ctx, true);
    assert_eq!(states(events_so_far(&ctx, &mut feed).await), [(Stun, wlx(), Off, None), (WifiScan, wlx(), Off, None)]);

    // Task 0650: without the host period the counters task does not run.
    let dir2 = tempfile::tempdir().unwrap();
    let mut cfg = Config::default();
    cfg.intervals.host_s = 0;
    let (ctx, _stop) = ctx_on(dir2.path(), &["eth0"], cfg).await;
    let mut feed = ctx.live.feed.subscribe();
    note_fixed_states(&ctx, true);
    assert!(states(events_so_far(&ctx, &mut feed).await).contains(&(ReaderName::TxWatchdog, eth(), Off, None)));

    // H8: a system without nl80211.
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &[], Config::default()).await;
    let mut feed = ctx.live.feed.subscribe();
    note_fixed_states(&ctx, false);
    let mut want = vec![(RouterUpnp, None, Off, None)];
    want.extend(no_wifi(ReaderWhy::NotBuilt));
    assert_eq!(states(events_so_far(&ctx, &mut feed).await), want);
    wifi_path(&ctx);
    note_fixed_states(&ctx, false);
    let got = states(events_so_far(&ctx, &mut feed).await);
    assert_eq!(got[1..], [WifiStation, WifiSurvey, WifiScan, WifiNotices].map(|r| (r, wlx(), NotHere, Some(ReaderWhy::NotBuilt))));
}

/// H5: a restarted task keeps the tracker of its session; a new session has a new one.
#[tokio::test]
async fn a_new_session_says_failed_again_and_a_restarted_task_does_not() {
    let failed = [(R, None, ReaderState::Failed, Some(ReaderWhy::NoAnswer))];
    for session in ["first", "second"] {
        let dir = tempfile::tempdir().unwrap();
        let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
        let mut feed = ctx.live.feed.subscribe();
        // Two starts of one task: each gets a clone of the `Ctx`.
        for _ in 0..2 {
            let task = ctx.clone();
            (0..3).for_each(|_| task.note_read(R, None, NO_ANSWER));
        }
        assert_eq!(states(events_so_far(&ctx, &mut feed).await), failed, "{session}");
    }
}

/// A radio that refuses the station read, has no survey, and gives the scan results.
struct Radio;

impl WifiRead for Radio {
    fn station(&mut self, _: &str) -> anyhow::Result<WifiStation> {
        Err(anyhow!(io::Error::from(io::ErrorKind::PermissionDenied)).context("GET_STATION"))
    }
    fn survey(&mut self, _: &str) -> anyhow::Result<Vec<SurveyEntry>> {
        Err(io::Error::from(io::ErrorKind::Unsupported).into())
    }
    fn scan_results(&mut self, _: &str) -> anyhow::Result<Vec<ScanBss>> {
        Ok(vec![ScanBss::default()])
    }
}

/// H4 (without permission) and A11: the three Wi-Fi readers, each with its own state.
#[tokio::test]
async fn a_refused_wifi_read_is_failed_with_the_cause_permission() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    wifi_path(&ctx);
    let mut feed = ctx.live.feed.subscribe();
    let mut poll = WifiPoll::new(&crate::config::Intervals { wifi_s: 1, survey_s: 1, ..Default::default() });
    for _ in 0..2 {
        poll.round(&ctx, &mut Radio);
    }
    assert_eq!(states(events_so_far(&ctx, &mut feed).await), []);
    poll.round(&ctx, &mut Radio);
    read_scan(&ctx, &mut Radio, "wlx9", false, None);
    let bad = |reader, state, why| {
        let (state, why) = if WIFI_BUILT { (state, why) } else { (ReaderState::NotHere, ReaderWhy::NotBuilt) };
        (reader, Some("wlx9".to_string()), state, Some(why))
    };
    let want = [
        bad(ReaderName::WifiStation, ReaderState::Failed, ReaderWhy::Permission),
        bad(ReaderName::WifiSurvey, ReaderState::NotHere, ReaderWhy::NoSource),
        (ReaderName::WifiScan, Some("wlx9".into()), ReaderState::On, None),
    ];
    assert_eq!(states(events_so_far(&ctx, &mut feed).await), want);
}

/// An answer without a value is no read. After an own scan, an empty list is one: no network is in range.
#[tokio::test]
async fn an_empty_answer_of_the_radio_is_not_on() {
    struct Empty;
    impl WifiRead for Empty {
        fn station(&mut self, _: &str) -> anyhow::Result<WifiStation> {
            Ok(WifiStation::default())
        }
        fn survey(&mut self, _: &str) -> anyhow::Result<Vec<SurveyEntry>> {
            Ok(Vec::new())
        }
        fn scan_results(&mut self, _: &str) -> anyhow::Result<Vec<ScanBss>> {
            Ok(Vec::new())
        }
    }
    let wlx = || Some("wlx9".to_string());
    for (fresh, scan) in [(false, (ReaderState::Failed, Some(ReaderWhy::Other))), (true, (ReaderState::On, None))] {
        let dir = tempfile::tempdir().unwrap();
        let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
        wifi_path(&ctx);
        let mut feed = ctx.live.feed.subscribe();
        let mut poll = WifiPoll::new(&crate::config::Intervals { wifi_s: 1, survey_s: 1, ..Default::default() });
        for _ in 0..3 {
            poll.round(&ctx, &mut Empty);
        }
        (0..3).for_each(|_| read_scan(&ctx, &mut Empty, "wlx9", fresh, None));
        let want = [
            (ReaderName::WifiStation, wlx(), ReaderState::On, None),
            (ReaderName::WifiSurvey, wlx(), ReaderState::NotHere, Some(ReaderWhy::NoSource)),
            (ReaderName::WifiScan, wlx(), scan.0, scan.1),
        ];
        assert_eq!(states(events_so_far(&ctx, &mut feed).await), want, "fresh: {fresh}");
    }
}

/// The store queue is full: the event has no place, so a later read of the same state says it.
#[tokio::test]
async fn a_state_without_a_place_in_the_queue_is_said_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::default();
    cfg.storage.queue = 1;
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], cfg).await;
    let mut feed = ctx.live.feed.subscribe();
    // The writer runs only at an `await`, so this note holds the one place.
    ctx.emit(EventKind::Note { text: "first".into() });
    ctx.note_read(R, None, Read::Good);
    while !matches!(&feed.recv().await.unwrap().rec, Record::Event(EventKind::Note { .. })) {}
    ctx.note_read(R, None, Read::Good);
    let said = async {
        loop {
            if let Record::Event(EventKind::ReaderState(e)) = &feed.recv().await.unwrap().rec {
                break e.clone();
            }
        }
    };
    let e = tokio::time::timeout(Duration::from_secs(20), said).await.expect("the state is in the session");
    assert_eq!((e.reader, e.state, e.changes, e.since.is_some()), (R, ReaderState::On, None, true));
}

/// The tries of one state are one lost record; another state is another one.
#[tokio::test]
async fn a_state_that_is_refused_many_times_counts_as_one_lost_record() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::default();
    cfg.storage.queue = 1;
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], cfg).await;
    let mut feed = ctx.live.feed.subscribe();
    ctx.emit(EventKind::Note { text: "first".into() });
    (0..50).for_each(|_| ctx.note_read(R, None, Read::Good));
    (0..50).for_each(|_| ctx.note_read(R, None, Read::Off));
    let lost = async {
        loop {
            if let Record::Event(EventKind::DroppedRecords { count }) = &feed.recv().await.unwrap().rec {
                break *count;
            }
        }
    };
    assert_eq!(tokio::time::timeout(Duration::from_secs(20), lost).await.expect("the lost records"), 2);
}

#[test]
fn each_error_has_the_class_of_its_cause() {
    let io = |k: io::ErrorKind| anyhow!(io::Error::from(k)).context("a text around it");
    let wifi = |e: &anyhow::Error| wifi_why(true, "lw-none0", e);
    // Only on Linux linkwatch can see that an interface is gone.
    let gone = if WIFI_BUILT { ReaderWhy::NoSource } else { ReaderWhy::Unreadable };
    let cut_reply = anyhow!(BadReply("cut".into())).context(NoAnswer).context("GET_STATION");
    assert!(wifi::scan_may_run(&cut_reply), "the kernel can have started the scan");
    let rows = [
        (wifi(&anyhow!(io::Error::from_raw_os_error(19))), ReaderWhy::NoSource),
        (wifi(&anyhow!("interface lw-none0 not found")), gone),
        (wifi(&io(io::ErrorKind::PermissionDenied)), ReaderWhy::Permission),
        (wifi(&io(io::ErrorKind::WouldBlock)), ReaderWhy::NoAnswer),
        (wifi(&io(io::ErrorKind::Other)), ReaderWhy::Other),
        // Review 0667 f13: a cut reply is an answer, also with the mark of a request without one.
        (wifi(&cut_reply), ReaderWhy::Unreadable),
        (wifi(&anyhow!("netlink reply timed out").context(NoAnswer).context("GET_STATION")), ReaderWhy::NoAnswer),
        (router_why(&anyhow!("no UPnP IGD SSDP response")), ReaderWhy::NoAnswer),
        (router_why(&io(io::ErrorKind::ConnectionRefused)), ReaderWhy::NoAnswer),
        (router_why(&io(io::ErrorKind::PermissionDenied)), ReaderWhy::Permission),
        (router_why(&io(io::ErrorKind::Other)), ReaderWhy::Other),
        (router_why(&anyhow!("reset").context(router::BadAnswer("cut off".into()))), ReaderWhy::Unreadable),
        (stun_why("timeout"), ReaderWhy::NoAnswer),
        (stun_why("permission"), ReaderWhy::Permission),
        (stun_why("no_device"), ReaderWhy::NoSource),
        (stun_why("socket_failed"), ReaderWhy::Other),
    ];
    for (i, (got, want)) in rows.into_iter().enumerate() {
        assert_eq!(got, want, "row {i}");
    }
    let dns = |k: io::ErrorKind| dns_read(Err(k.into()));
    assert_eq!(dns(io::ErrorKind::PermissionDenied), Read::Bad(ReaderWhy::Permission));
    assert_eq!(dns(io::ErrorKind::InvalidData), Read::Bad(ReaderWhy::Unreadable));
    assert_eq!(wifi_why(false, "lw-none0", &io(io::ErrorKind::PermissionDenied)), ReaderWhy::NotBuilt);
}

/// Runs a task until `virtual_s` seconds of its pauses are over, which take no real time.
async fn run_for(virtual_s: u64, task: impl Future<Output = anyhow::Result<()>>) {
    tokio::time::pause();
    let _ = tokio::time::timeout(Duration::from_secs(virtual_s), task).await;
    tokio::time::resume();
}

/// A10: the router task itself. Nothing listens on the port, or the path has no gateway.
#[tokio::test]
async fn a_router_that_does_not_answer_is_failed_after_three_polls() {
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    for gateway in [Some("127.0.0.1".parse().unwrap()), None] {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.targets.gateway = gateway;
        cfg.router = crate::config::Router {
            enabled: true,
            upnp_url: Some(format!("http://127.0.0.1:{port}/d.xml")),
            interval_s: 5,
            ..Default::default()
        };
        let (ctx, _stop) = ctx_on(dir.path(), &["lw-none0"], cfg).await;
        let mut feed = ctx.live.feed.subscribe();
        run_for(30, router_loop(ctx.clone())).await;
        let want = [(R, None, ReaderState::Failed, Some(ReaderWhy::NoAnswer))];
        assert_eq!(states(events_so_far(&ctx, &mut feed).await), want, "gateway {gateway:?}");
    }
}

/// A9: the STUN task itself. A path that is down sends no request: this is not "on", and not silence. A path
/// that is good is asked; the host has no such interface, so the request fails.
#[tokio::test]
async fn a_path_that_sends_no_stun_request_is_failed_after_three_periods() {
    // Only Linux can name the missing interface.
    let gone = if WIFI_BUILT { (ReaderState::NotHere, ReaderWhy::NoSource) } else { (ReaderState::Failed, ReaderWhy::Other) };
    let down = (ReaderState::Failed, ReaderWhy::NoAnswer);
    let rows = [(PathState::LinkDown, 890, None), (PathState::LinkDown, 920, Some(down)), (PathState::Ok, 620, Some(gone))];
    for (path, seconds, want) in rows {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.targets.stun = vec!["127.0.0.1:9".parse().unwrap()];
        let (ctx, _stop) = ctx_on(dir.path(), &["lw-none0"], cfg).await;
        let meta = std::fs::read(dir.path().join("facts").join("meta.json")).unwrap();
        ctx.live.update(|s| {
            s.session = Some(serde_json::from_slice(&meta).unwrap());
            s.ifaces.insert("lw-none0".into(), crate::live::IfaceLive { state: Some(path), ..Default::default() });
        });
        let mut feed = ctx.live.feed.subscribe();
        run_for(seconds, public_addr_loop(ctx.clone())).await;
        let want: Vec<_> = want.map(|(state, why)| (ReaderName::Stun, Some("lw-none0".into()), state, Some(why))).into_iter().collect();
        assert_eq!(states(events_so_far(&ctx, &mut feed).await), want, "{path:?} for {seconds} s");
    }
}

/// The session starts the task `readers`: only it says that the config turns the router off.
#[tokio::test]
async fn a_session_starts_the_task_that_says_the_fixed_states() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::default();
    (cfg.intervals.host_s, cfg.intervals.lan_s, cfg.targets.isp_hop_auto) = (0, 0, false);
    let (ctx, stop) = ctx_on(dir.path(), &["lw-none0"], cfg).await;
    let mut feed = ctx.live.feed.subscribe();
    let mut tasks = tokio::task::JoinSet::new();
    crate::session_run::spawn_tasks(&ctx, &Default::default(), &mut tasks);
    let off = async {
        loop {
            if let Record::Event(EventKind::ReaderState(e)) = &feed.recv().await.unwrap().rec {
                break (e.reader, e.state);
            }
        }
    };
    let first = tokio::time::timeout(Duration::from_secs(20), off).await.expect("a reader state");
    stop.send(true).unwrap();
    assert_eq!(first, (R, ReaderState::Off));
}

/// A server with the last octet 1 is silent, every other one answers.
struct Net;

impl PathNet for Net {
    fn now(&self) -> Duration {
        Duration::ZERO
    }
    async fn ask(&self, server: SocketAddrV4) -> Result<SocketAddrV4, &'static str> {
        if server.ip().octets()[3] == 1 { Err("timeout") } else { Ok(server) }
    }
    async fn find_hop(&self) -> Option<Ipv4Addr> {
        None
    }
}

/// A9: a round fails when no server answered, and when no request is left: a server is then not the cause.
#[tokio::test]
async fn a_stun_round_is_a_failed_read_only_when_no_server_answered() {
    let server = |n| SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, n), 3478);
    let mut p = PathPlan::new("wlo1", [7; 16]);
    p.round(&[server(1)], &Net).await;
    assert_eq!(p.heard, NO_ANSWER);
    p.round(&[server(1), server(2)], &Net).await;
    assert_eq!(p.heard, Read::Good);
    for _ in 0..10 {
        p.round(&[server(1)], &Net).await;
    }
    p.round(&[server(1)], &Net).await;
    assert_eq!(p.heard, Read::Bad(ReaderWhy::Other), "12 requests in this hour: nothing was asked");
}

/// I4: a radio that hangs in a read holds nothing that another reader needs.
#[tokio::test]
async fn a_reader_that_hangs_does_not_stop_another_one() {
    struct Hangs(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>);
    impl WifiRead for Hangs {
        fn station(&mut self, _: &str) -> anyhow::Result<WifiStation> {
            self.0.send(()).unwrap();
            let _ = self.1.recv(); // until the test ends
            Err(anyhow!("stopped"))
        }
        fn survey(&mut self, _: &str) -> anyhow::Result<Vec<SurveyEntry>> {
            Ok(Vec::new())
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    wifi_path(&ctx);
    let mut feed = ctx.live.feed.subscribe();
    let (in_read, is_in_read) = std::sync::mpsc::channel();
    let (release, wait) = std::sync::mpsc::channel();
    let c = ctx.clone();
    let radio = std::thread::spawn(move || WifiPoll::new(&c.cfg.intervals).round(&c, &mut Hangs(in_read, wait)));
    is_in_read.recv().unwrap();
    assert!(ctx.readers.try_lock().is_ok(), "the lock is free while a read runs");
    ctx.note_read(R, None, Read::Good);
    assert_eq!(states(events_so_far(&ctx, &mut feed).await), [(R, None, ReaderState::On, None)]);
    drop(release);
    radio.join().unwrap();
}
