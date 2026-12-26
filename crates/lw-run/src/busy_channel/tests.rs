//! Task 0558: the busy sequence of one path (start, rate limit, back to calm), then the same
//! through the Wi-Fi poll with a fake radio and a virtual clock.

use super::limits::*;
use super::*;
use crate::fs_network_facts::ctx_on;
use crate::model::{ReaderName, ReaderState};
use crate::scan_watch::{ScanSource, ScanWatch, listen_once};
use crate::wifi_tasks::WifiPoll;
use lw_sense::wifi::{ScanEdge, ScanEvent};
use std::cell::Cell;
use std::rc::Rc;

const GAP_S: u64 = EXTRA_SCAN_GAP.as_secs();
const FAST_S: u64 = FAST_MAX.as_secs();
const DAY_S: u64 = 24 * 3600;
/// The default survey period.
const EVERY_S: u64 = 10;

fn s(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn on(freq_mhz: u32, busy_pct: f64) -> Reading {
    Reading { freq_mhz, busy_pct, own: false }
}

/// Feeds a reading every `EVERY_S` from `from` to before `to`; each allowed scan starts. Returns
/// the times of the scans and of the readings that left the path in the fast mode.
fn feed(w: &mut BusyWatch, from: u64, to: u64, reading: impl Fn(u64) -> Reading) -> (Vec<u64>, Vec<u64>) {
    let (mut scans, mut fast) = (Vec::new(), Vec::new());
    for t in (from..to).step_by(EVERY_S as usize) {
        if w.reading(s(t), s(EVERY_S), reading(t)) {
            w.scan_tried(s(t));
            scans.push(t);
        }
        if w.fast(s(t)) {
            fast.push(t);
        }
    }
    (scans, fast)
}

/// A path that was calm on 5180 MHz until `GAP_S`, so its first extra scan is allowed.
fn calm_path() -> BusyWatch {
    let mut w = BusyWatch::new(s(0));
    assert_eq!(feed(&mut w, 0, GAP_S, |_| on(5180, 0.4)), (vec![], vec![]));
    w
}

#[test]
fn a_busy_time_starts_one_scan_and_ends_when_the_channel_is_calm() {
    let mut w = calm_path();
    // Busy from `GAP_S`, calm again after 120 s.
    let (scans, fast) = feed(&mut w, GAP_S, GAP_S + 300, |t| on(5180, if t < GAP_S + 120 { 40.0 } else { 0.4 }));
    assert_eq!(scans, [GAP_S + 10], "one scan, at the second busy reading");
    assert_eq!((fast.first(), fast.last()), (Some(&(GAP_S + 10)), Some(&(GAP_S + 120))), "fast until the second calm reading");
    // Busy again before the gap is over: fast, and the scan waits for the end of the gap.
    let (scans, fast) = feed(&mut w, GAP_S + 300, 2 * GAP_S + 100, |_| on(5180, 40.0));
    assert_eq!(fast.first(), Some(&(GAP_S + 310)));
    assert_eq!(scans, [2 * GAP_S + 10], "the next scan of the path: one gap after the last one");
}

#[test]
fn a_burst_starts_nothing_and_a_load_around_the_limit_does_not_switch_the_mode() {
    let rows: [(&str, [f64; 6], [bool; 6]); 6] = [
        ("one burst", [62.0, 0.4, 0.4, 62.0, 0.4, 0.4], [false; 6]),
        ("just below the limit", [19.9; 6], [false; 6]),
        ("at the limit", [20.0; 6], [false, true, true, true, true, true]),
        ("between the limits: the busy time goes on", [25.0, 15.0, 25.0, 15.0, 15.0, 15.0], [false, false, true, true, true, true]),
        ("one calm reading", [25.0, 25.0, 5.0, 25.0, 5.0, 25.0], [false, true, true, true, true, true]),
        ("calm, with one reading between the limits", [25.0, 25.0, 5.0, 15.0, 5.0, 5.0], [false, true, true, true, false, false]),
    ];
    for (case, pct, want) in rows {
        let mut w = calm_path();
        let got: Vec<bool> = (0..6)
            .map(|i| {
                let t = s(GAP_S + i as u64 * EVERY_S);
                w.reading(t, s(EVERY_S), on(5180, pct[i]));
                w.fast(t)
            })
            .collect();
        assert_eq!(got, want, "{case}");
    }
}

/// The invariant: whatever the channel does for a day, the extra scans are a gap apart.
#[test]
fn no_channel_makes_a_scan_loop() {
    type Air = fn(u64) -> Reading;
    let rows: [(&str, Air, usize); 5] = [
        ("always busy: one scan until it is calm once", |_| on(5180, 90.0), 1),
        ("busy for a minute, calm for a minute", |t| on(5180, if t % 120 < 60 { 90.0 } else { 0.4 }), 89),
        ("around the limit", |t| on(5180, if t % 20 < 10 { 21.0 } else { 19.0 }), 1),
        ("a new channel every minute, all busy", |t| on(5180 + (t / 60 % 2) as u32 * 20, 90.0), 95),
        ("a new channel at each reading", |t| on(5180 + (t / 10 % 2) as u32 * 20, 90.0), 0),
    ];
    for (case, air, want) in rows {
        let mut w = BusyWatch::new(s(0));
        let (scans, _) = feed(&mut w, 0, DAY_S, air);
        assert!(scans.first().is_none_or(|t| *t >= GAP_S), "{case}: a scan before one gap from the start: {scans:?}");
        assert!(scans.windows(2).all(|p| p[1] - p[0] >= GAP_S), "{case}: {scans:?}");
        assert_eq!(scans.len(), want, "{case}");
    }
}

#[test]
fn the_fast_mode_ends_at_its_limit_and_starts_again_only_after_a_calm_time() {
    let mut w = calm_path();
    let (scans, fast) = feed(&mut w, GAP_S, GAP_S + 3 * FAST_S, |_| on(5180, 90.0));
    assert_eq!((scans.len(), fast.len() as u64), (1, FAST_S / EVERY_S), "one fast mode and one scan in 90 min of load");
    let t = GAP_S + 3 * FAST_S;
    feed(&mut w, t, t + 20, |_| on(5180, 0.4));
    let (scans, fast) = feed(&mut w, t + 20, t + 60, |_| on(5180, 90.0));
    assert_eq!((scans, fast.first()), (vec![t + 30], Some(&(t + 30))), "calm once: the next busy time starts again");

    // No more readings (the driver lost its survey, or the link went away): the limit still holds.
    assert!(w.fast(s(t + 30 + FAST_S - 1)));
    assert!(!w.fast(s(t + 30 + FAST_S)));
}

/// Review 0558 r1: one busy reading proves nothing about a reading long after it.
#[test]
fn an_old_busy_reading_does_not_start_a_busy_time() {
    let between = |t: u64| on(5180, if t == GAP_S { 25.0 } else { 15.0 });
    for (case, readings_until) in
        [("an hour between the limits", GAP_S + 3600), ("no reading for an hour (suspend, no survey)", GAP_S + 10)]
    {
        let mut w = calm_path();
        assert_eq!(feed(&mut w, GAP_S, readings_until, between), (vec![], vec![]), "{case}");
        let t = GAP_S + 3600;
        assert_eq!(
            feed(&mut w, t, t + 20, |_| on(5180, 25.0)),
            (vec![t + 10], vec![t + 10]),
            "{case}: only the second new reading starts it"
        );
    }
}

#[test]
fn a_new_channel_starts_at_calm() {
    let mut w = calm_path();
    // Busy on 5180 MHz while the gap is not over, so its scan is still due.
    let mut early = BusyWatch::new(s(0));
    assert!(feed(&mut early, 0, 60, |_| on(5180, 90.0)).0.is_empty());
    assert!(early.fast(s(60)));
    assert!(!early.reading(s(GAP_S), s(EVERY_S), on(2412, 90.0)), "the scan that was due for the old channel is gone");
    assert!(!early.fast(s(GAP_S)));
    // The busy time of the old channel does not count for the new one.
    assert!(!w.reading(s(GAP_S), s(EVERY_S), on(5180, 90.0)));
    assert!(!w.reading(s(GAP_S + 10), s(EVERY_S), on(2412, 90.0)));
    assert!(!w.fast(s(GAP_S + 10)));
    assert!(w.reading(s(GAP_S + 20), s(EVERY_S), on(2412, 90.0)), "the second busy reading of the new channel");
}

#[test]
fn our_own_load_is_no_busy_channel() {
    let mut w = calm_path();
    let own = |t: u64| Reading { own: t <= GAP_S + 40, ..on(5180, if t <= GAP_S + 40 { 95.0 } else { 0.4 }) };
    assert_eq!(feed(&mut w, GAP_S, GAP_S + 100, own), (vec![], vec![]));
    // In a busy time our own load changes nothing: no early end, no new start.
    let mut w = calm_path();
    feed(&mut w, GAP_S, GAP_S + 20, |_| on(5180, 90.0));
    let (_, fast) = feed(&mut w, GAP_S + 20, GAP_S + 60, |_| Reading { own: true, ..on(5180, 0.4) });
    assert_eq!(fast.len(), 4);
}

/// The virtual time of the poll and of its radio, in seconds.
#[derive(Clone, Default)]
struct Time(Rc<Cell<u64>>);

impl Time {
    fn now(&self) -> Now {
        Now { boot: s(self.0.get()), mono: s(self.0.get()) }
    }
}

/// The kernel's event of a scan of `WLX`, for the scan listener.
struct Edge(ScanEdge);

impl ScanSource for Edge {
    fn next_events(&mut self) -> anyhow::Result<Vec<ScanEvent>> {
        Ok(vec![ScanEvent { ifindex: WLX_IDX, edge: self.0 }])
    }
}

/// A radio on a channel that is busy at `air(t)` percent in second `t`.
struct Radio {
    time: Time,
    air: fn(u64) -> u64,
    /// The channel in use; an error: the driver gives no survey.
    channel: fn(u64) -> anyhow::Result<Option<u32>>,
    connected: fn(u64) -> bool,
    refuses_scan: bool,
    loses_results: bool,
    /// The scan listener of the run gets the events of our scans.
    watch: ScanWatch,
    surveys: Vec<u64>,
    scans: Vec<u64>,
    results: Vec<u64>,
}

impl WifiRead for Radio {
    fn station(&mut self, iface: &str) -> anyhow::Result<WifiStation> {
        Ok(WifiStation { iface: iface.into(), connected: (self.connected)(self.time.0.get()), ..Default::default() })
    }
    fn survey(&mut self, _: &str) -> anyhow::Result<Vec<SurveyEntry>> {
        let now = self.time.0.get();
        self.surveys.push(now);
        let busy_ms = (0..now).map(|t| (self.air)(t) * 10).sum();
        let used = (self.channel)(now)?.map(|freq_mhz| SurveyEntry {
            freq_mhz,
            in_use: true,
            active_ms: Some(now * 1000),
            busy_ms: Some(busy_ms),
            ..Default::default()
        });
        Ok([SurveyEntry { freq_mhz: 2437, ..Default::default() }].into_iter().chain(used).collect())
    }
    fn trigger_scan(&mut self, _: &str) -> anyhow::Result<()> {
        self.scans.push(self.time.0.get());
        anyhow::ensure!(!self.refuses_scan, "scan refused");
        listen_once(&self.watch, &mut Edge(ScanEdge::Start), || self.time.now().mono)
    }
    fn scan_results(&mut self, _: &str) -> anyhow::Result<Vec<ScanBss>> {
        self.results.push(self.time.0.get());
        listen_once(&self.watch, &mut Edge(ScanEdge::End), || self.time.now().mono)?;
        anyhow::ensure!(!self.loses_results, "no scan results");
        Ok(vec![ScanBss { bssid: "02:00:00:00:00:01".into(), freq_mhz: 5180, ..Default::default() }])
    }
}

/// What happens on the host in a run of the poll.
struct Host {
    /// The second in which the Wi-Fi path joins. `None`: a host with only a cable.
    wifi_from: Option<u64>,
    /// A speed test on this interface from the start to this second.
    test: Option<(&'static str, u64)>,
    /// The second of a scan of the normal period.
    periodic_scan: Option<u64>,
    /// The second of the stop request.
    stop: u64,
}

const HOST: Host = Host { wifi_from: Some(0), test: None, periodic_scan: None, stop: BUSY_AT + 120 };

/// What a run of the poll left.
struct Ran {
    radio: Radio,
    /// The seconds in which the Wi-Fi path had the mark of our scan.
    marked: Vec<u64>,
    records: Vec<Record>,
    /// The start of our last scan that the live state holds at the end.
    own_start: Option<Duration>,
}

impl Ran {
    /// The seconds after `BUSY_AT` of the surveys between two normal ones.
    fn fast(&self) -> Vec<u64> {
        self.radio.surveys.iter().filter(|t| **t > BUSY_AT && *t % EVERY_S != 0).map(|t| t - BUSY_AT).collect()
    }

    fn scan_records(&self) -> Vec<&ScanReport> {
        self.records.iter().filter_map(|r| if let Record::Scan(s) = r { Some(s) } else { None }).collect()
    }
}

/// Busy from second `BUSY_AT` for 60 s: a round of the poll is at this second.
const BUSY_AT: u64 = GAP_S + 100;
const WLX: &str = "wlx9";
const WLX_IDX: u32 = 9;

fn busy_minute(t: u64) -> u64 {
    if (BUSY_AT..BUSY_AT + 60).contains(&t) { 60 } else { 0 }
}

/// Runs the poll with the default intervals in virtual time until the stop of `host`.
async fn run_poll(set: impl FnOnce(&mut Config, &mut Radio), host: Host) -> Ran {
    let d = tempfile::tempdir().unwrap();
    let time = Time::default();
    let mut radio = Radio {
        time: time.clone(),
        air: busy_minute,
        channel: |_| Ok(Some(5180)),
        connected: |_| true,
        refuses_scan: false,
        loses_results: false,
        watch: ScanWatch::default(),
        surveys: vec![],
        scans: vec![],
        results: vec![],
    };
    let mut cfg = Config::default();
    set(&mut cfg, &mut radio);
    let (ctx, _stop) = ctx_on(d.path(), &["eth0"], cfg).await;
    ctx.scans.reindex(HashMap::from([(WLX_IDX, WLX.to_string())]));
    ctx.scans.set_up(true);
    radio.watch = ctx.scans.clone();
    let mut test = host.test.map(|(iface, until)| (ctx.speedtest.enter(iface), until));
    let mut feed = ctx.live.feed.subscribe();
    let clock = time.clone();
    let mut poll = WifiPoll::with_clock(&ctx.intervals(), Box::new(move || clock.now()));
    let mut marked = Vec::new();
    let mut second = |t: u64| {
        if host.wifi_from == Some(t) {
            ctx.ifaces.add_new(vec![(WLX.into(), IfaceRole::Wifi)]);
        }
        test.take_if(|(_, until)| *until == t);
        if host.periodic_scan == Some(t) {
            assert!(begin_own_scan(&ctx, WLX, s(t), OWN_SCANS_APART).is_some());
            note_own_start(&ctx, WLX, s(t));
        }
        if ctx.scanning_ifaces.lock().unwrap().contains(WLX) {
            marked.push(t);
        }
        t >= host.stop
    };
    second(0);
    let mut sleep = |d: Duration| {
        (0..d.as_secs()).any(|_| {
            time.0.set(time.0.get() + 1);
            second(time.0.get())
        })
    };
    while !poll.cycle(&ctx, &mut radio, &mut sleep) {}
    ctx.store.send(Record::Heartbeat { uptime_s: 1.0 });
    let all = async {
        let mut records = Vec::new();
        loop {
            match feed.recv().await.expect("the live feed").rec.clone() {
                Record::Heartbeat { .. } => return records,
                rec => records.push(rec),
            }
        }
    };
    let records = tokio::time::timeout(s(20), all).await.expect("no end of the records");
    let own_start = ctx.live.read(|s| s.scan_log.get(WLX).and_then(|l| l.own_start()));
    Ran { radio, marked, records, own_start }
}

#[tokio::test]
async fn the_poll_reads_a_busy_channel_every_second_and_scans_once() {
    let ran = run_poll(|_, _| {}, HOST).await;
    // The second busy reading is at +20 s; the second calm one at +80 s.
    let (from, to) = (BUSY_AT + 20, BUSY_AT + 80);
    let fast: Vec<u64> = ran.radio.surveys.iter().copied().filter(|t| (from..=to).contains(t)).collect();
    assert_eq!(fast, (from..=to).collect::<Vec<_>>(), "a survey every second");
    let slow = ran.radio.surveys.iter().filter(|t| !(from..=to).contains(*t));
    assert!(slow.clone().count() > 90 && slow.clone().all(|t| t % 10 == 0), "the normal period before and after");

    assert_eq!((&ran.radio.scans, &ran.radio.results), (&vec![from], &vec![from + 6]), "one scan and its results");
    // The mark is there from the trigger until the results.
    assert_eq!(ran.marked, (from + 1..=from + 6).collect::<Vec<_>>(), "the ticks of the scan have its mark");
    let of = |a: u64, b: u64| ran.radio.watch.of_tick(s(a), s(b)).of(WLX);
    assert_eq!(of(from, from + 1), Some(Some(false)), "the listener knows the scan as ours, not as one of another program");

    let scans = ran.scan_records();
    assert_eq!(scans.len(), 1);
    assert_eq!((scans[0].fresh, scans[0].bss.len(), scans[0].reason.as_deref()), (true, 1, Some("busy_channel")), "why the scan ran");
    // Review 0667 f14: the extra scan says that the scan reader works, as the periodic one does.
    let scan_state = |r: &Record| match r {
        Record::Event(EventKind::ReaderState(e)) if e.reader == ReaderName::WifiScan => Some((e.iface.clone(), e.state)),
        _ => None,
    };
    assert_eq!(ran.records.iter().filter_map(scan_state).collect::<Vec<_>>(), [(Some(WLX.to_string()), ReaderState::On)]);
    // The analyzer takes medians over these records: a busy time has no more of them.
    let loads: Vec<u64> =
        ran.records.iter().filter_map(|r| if let Record::ChannelLoad(c) = r { Some(c.interval_ms) } else { None }).collect();
    assert!(loads.len() > 90 && loads.iter().all(|ms| *ms == 10_000), "{loads:?}");
    let raw = ran.records.iter().filter(|r| matches!(r, Record::Survey { entries, .. } if entries.len() == 1)).count();
    assert_eq!(raw, 60, "each fast reading is stored");
}

#[tokio::test]
async fn an_extra_scan_runs_only_where_and_when_it_may() {
    // (case, set up, host, seconds of the scan attempts after `BUSY_AT`, scan records, fast readings)
    type Set = fn(&mut Config, &mut Radio);
    type Row = (&'static str, Set, Host, &'static [u64], usize, bool);
    let two_minutes: Set = |_, r| r.air = |t| if (BUSY_AT..BUSY_AT + 110).contains(&t) { 60 } else { 0 };
    let rows: [Row; 12] = [
        ("the driver refuses the scan: one attempt", |_, r| r.refuses_scan = true, HOST, &[20], 0, true),
        ("the results are lost: no record, so no reason", |_, r| r.loses_results = true, HOST, &[20], 0, true),
        ("a stop in the scan: no record", |_, _| {}, Host { stop: BUSY_AT + 23, ..HOST }, &[20], 0, true),
        ("scan_s = 0", |c, _| c.intervals.scan_s = 0, HOST, &[], 0, true),
        ("a speed test on the cable: the scan waits", |_, _| {}, Host { test: Some(("eth0", u64::MAX)), ..HOST }, &[], 0, true),
        ("the test on the cable ends", |_, _| {}, Host { test: Some(("eth0", BUSY_AT + 35)), ..HOST }, &[40], 1, true),
        ("a speed test on the Wi-Fi path: our own load", |_, _| {}, Host { test: Some((WLX, u64::MAX)), ..HOST }, &[], 0, false),
        (
            "the test on the Wi-Fi path ends: its last load is ours too",
            |_, _| {},
            Host { test: Some((WLX, BUSY_AT + 25)), ..HOST },
            &[50],
            1,
            true,
        ),
        ("a scan of the normal period just ran", two_minutes, Host { periodic_scan: Some(BUSY_AT + 12), ..HOST }, &[80], 1, true),
        ("the path joined less than one gap ago", |_, _| {}, Host { wifi_from: Some(BUSY_AT - 200), ..HOST }, &[], 0, true),
        ("no survey from the driver", |_, r| r.channel = |_| anyhow::bail!("not supported"), HOST, &[], 0, false),
        ("a host with only a cable", |_, _| {}, Host { wifi_from: None, ..HOST }, &[], 0, false),
    ];
    for (case, set, host, scans, records, fast) in rows {
        let ran = run_poll(set, host).await;
        assert_eq!(ran.radio.scans, scans.iter().map(|t| BUSY_AT + t).collect::<Vec<_>>(), "{case}");
        let reasons: Vec<_> = ran.scan_records().iter().map(|r| r.reason.clone()).collect();
        assert_eq!(reasons, vec![Some(ScanReport::BUSY_CHANNEL.to_string()); records], "{case}");
        assert_eq!(!ran.fast().is_empty(), fast, "{case}: {:?}", ran.fast());
    }
}

/// Review 0558 r1: with no channel in use there is no load, so no reading would end the fast mode.
#[tokio::test]
async fn the_fast_mode_ends_when_the_path_leaves_its_channel() {
    // `GONE` is after the extra scan, which ends at +26 s.
    const GONE: u64 = BUSY_AT + 33;
    type Row = (&'static str, fn(&mut Radio), u64);
    let rows: [Row; 4] = [
        ("no channel in use", |r| r.channel = |t| Ok((t < GONE).then_some(5180)), 33),
        ("another channel", |r| r.channel = |t| Ok(Some(if t < GONE { 5180 } else { 2412 })), 33),
        ("the interface is gone", |r| r.channel = |t| if t < GONE { Ok(Some(5180)) } else { Err(anyhow::anyhow!("no such device")) }, 33),
        ("no link, the driver still names the channel", |r| r.connected = |t| t < GONE, 39),
    ];
    for (case, set, last) in rows {
        let fast = run_poll(|_, r| set(r), HOST).await.fast();
        assert!(fast.contains(&32), "{case}: {fast:?}");
        // From +60 s the new channel can start its own busy time.
        assert!(!fast.iter().any(|t| (last + 1..60).contains(t)), "{case}: {fast:?}");
    }
    // In our own scan the radio is on other channels: the busy time goes on.
    let away = |_: &mut Config, r: &mut Radio| r.channel = |t| Ok((!(BUSY_AT + 22..BUSY_AT + 25).contains(&t)).then_some(5180));
    let fast = run_poll(away, HOST).await.fast();
    assert_eq!(fast, (21..80).filter(|t| t % EVERY_S != 0).collect::<Vec<_>>());
}

/// The periodic and the extra scan share the mark and the time between two scans.
#[tokio::test]
async fn two_scans_of_a_path_never_overlap_and_are_apart() {
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), &["eth0"], Config::default()).await;
    let begin = |w: &str, t: u64| begin_own_scan(&ctx, w, s(t), OWN_SCANS_APART);
    let marked = || ctx.scanning_ifaces.lock().unwrap().contains(WLX);
    let first = begin(WLX, 100).expect("the first scan");
    assert!(begin(WLX, 500).is_none() && marked(), "the second one gets no mark and does not remove the first one");
    assert!(begin("wlx8", 101).is_some(), "another path has its own time");
    note_own_start(&ctx, WLX, s(100));
    drop(first);
    assert!(!marked());
    assert!(begin(WLX, 159).is_none() && !marked(), "too early, and no mark stays");
    assert!(begin(WLX, 160).is_some());
}

/// Review 0558 r1: the load of a reading is ours when our work was anywhere in its time.
#[tokio::test]
async fn a_scan_or_a_test_between_two_readings_makes_the_load_ours() {
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), &["eth0"], Config::default()).await;
    ctx.scans.reindex(HashMap::from([(WLX_IDX, WLX.to_string())]));
    let mut busy = BusyChannels::default();
    let mut own = |t: u64| busy.own_load(&ctx, WLX, Now { boot: s(t), mono: s(t) });
    assert!(!own(100) && !own(110), "nothing of ours");

    // Without the listener: our own scan from 112 to 118.
    drop(begin_own_scan(&ctx, WLX, s(112), OWN_SCANS_APART));
    note_own_start(&ctx, WLX, s(112));
    assert_eq!((own(120), own(130)), (true, false), "our own scan");

    ctx.scans.set_up(true);
    listen_once(&ctx.scans, &mut Edge(ScanEdge::Start), || s(132)).unwrap();
    listen_once(&ctx.scans, &mut Edge(ScanEdge::End), || s(135)).unwrap();
    assert_eq!((own(140), own(150)), (true, false), "a scan of another program");

    let finished = |iface: &str, ago_s: i64| {
        let r = SpeedResult { iface: iface.into(), ..Default::default() };
        ctx.live.update(|l| l.speed.push_back((chrono::Utc::now() - chrono::Duration::seconds(ago_s), r)));
    };
    finished(WLX, 3600);
    finished("eth0", 1);
    assert!(!own(160), "an old test, and a test on the cable");
    finished(WLX, 1);
    assert!(own(170), "a test that started and ended between the two readings");
}

/// Review 0558 r2: a trigger that fails is no scan of ours. Its start is not noted, so a channel
/// loss or a survey reading after it is not called our own scan, and the next scan may start at once.
#[tokio::test]
async fn a_refused_trigger_leaves_no_start_and_the_next_scan_may_follow() {
    let refused = run_poll(|_, r| r.refuses_scan = true, HOST).await;
    assert_eq!(refused.radio.scans, vec![BUSY_AT + 20], "the driver saw one trigger");
    assert_eq!(refused.own_start, None, "a refused trigger leaves no mark of a scan");
    assert!(refused.marked.is_empty(), "no mark of the scan stays: {:?}", refused.marked);
    let taken = run_poll(|_, _| {}, HOST).await;
    assert_eq!(taken.own_start, Some(s(BUSY_AT + 20)), "a trigger that the kernel took is noted");

    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), &["eth0"], Config::default()).await;
    drop(begin_own_scan(&ctx, WLX, s(100), OWN_SCANS_APART)); // the trigger failed: no note
    assert!(!scan_between(&ctx, WLX, s(100), s(110)), "no scan of ours was there");
    assert!(begin_own_scan(&ctx, WLX, s(101), OWN_SCANS_APART).is_some(), "no distance to a scan that did not run");
}

/// Task 0841: just after the listener opened, a scan of ours that runs longer than 6 s is a scan to its end.
#[tokio::test]
async fn our_long_scan_just_after_an_open_is_a_scan_to_its_end() {
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), &["eth0"], Config::default()).await;
    ctx.scans.reindex(HashMap::from([(WLX_IDX, WLX.to_string())]));
    ctx.scans.opened(s(100));
    ctx.scans.own_trigger(WLX, s(102));
    note_own_start(&ctx, WLX, s(102));
    listen_once(&ctx.scans, &mut Edge(ScanEdge::Start), || s(102)).unwrap();
    listen_once(&ctx.scans, &mut Edge(ScanEdge::End), || s(111)).unwrap();
    assert!(scan_between(&ctx, WLX, s(110), s(112)), "8 s after its start");
    assert!(!scan_between(&ctx, WLX, s(112), s(113)), "after its end");
}
