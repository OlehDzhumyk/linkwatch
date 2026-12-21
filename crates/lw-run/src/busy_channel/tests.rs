//! Task 0558: the busy sequence of one path (start, rate limit, back to calm), then the same
//! through the Wi-Fi poll with a fake radio and a virtual clock.

use super::limits::*;
use super::*;
use crate::fs_network_facts::ctx_on;
use crate::wifi_tasks::WifiPoll;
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
        if w.reading(s(t), reading(t)) {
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
                w.reading(t, on(5180, pct[i]));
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
        ("busy for a minute, calm for a minute", |t| on(5180, if t % 120 < 60 { 90.0 } else { 0.4 }), 95),
        ("around the limit", |t| on(5180, if t % 20 < 10 { 21.0 } else { 19.0 }), 1),
        ("a new channel every minute, all busy", |t| on(5180 + (t / 60 % 2) as u32 * 20, 90.0), 95),
        ("a new channel at each reading", |t| on(5180 + (t / 10 % 2) as u32 * 20, 90.0), 0),
    ];
    for (case, air, at_least) in rows {
        let mut w = BusyWatch::new(s(0));
        let (scans, _) = feed(&mut w, 0, DAY_S, air);
        assert!(scans.first().is_none_or(|t| *t >= GAP_S), "{case}: a scan before one gap from the start: {scans:?}");
        assert!(scans.windows(2).all(|p| p[1] - p[0] >= GAP_S), "{case}: {scans:?}");
        assert!(scans.len() >= at_least.min(80) && (at_least > 1 || scans.len() == at_least), "{case}: {} scans", scans.len());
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

#[test]
fn a_new_channel_starts_at_calm() {
    let mut w = calm_path();
    // Busy on 5180 MHz while the gap is not over, so its scan is still due.
    let mut early = BusyWatch::new(s(0));
    assert!(feed(&mut early, 0, 60, |_| on(5180, 90.0)).0.is_empty());
    assert!(early.fast(s(60)));
    assert!(!early.reading(s(GAP_S), on(2412, 90.0)), "the scan that was due for the old channel is gone");
    assert!(!early.fast(s(GAP_S)));
    // The busy time of the old channel does not count for the new one.
    assert!(!w.reading(s(GAP_S), on(5180, 90.0)));
    assert!(!w.reading(s(GAP_S + 10), on(2412, 90.0)));
    assert!(!w.fast(s(GAP_S + 10)));
    assert!(w.reading(s(GAP_S + 20), on(2412, 90.0)), "the second busy reading of the new channel");
}

#[test]
fn our_own_load_is_no_busy_channel() {
    let mut w = calm_path();
    // Our speed test for 40 s; the reading after it still holds a part of it.
    let own = |t: u64| Reading { own: t < GAP_S + 40, ..on(5180, if t <= GAP_S + 40 { 95.0 } else { 0.4 }) };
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

/// A radio on a channel that is busy at `air(t)` percent in second `t`.
struct Radio {
    time: Time,
    air: fn(u64) -> u64,
    has_survey: bool,
    refuses_scan: bool,
    surveys: Vec<u64>,
    scans: Vec<u64>,
    results: Vec<u64>,
}

impl WifiRead for Radio {
    fn station(&mut self, iface: &str) -> anyhow::Result<WifiStation> {
        Ok(WifiStation { iface: iface.into(), connected: true, ..Default::default() })
    }
    fn survey(&mut self, _: &str) -> anyhow::Result<Vec<SurveyEntry>> {
        anyhow::ensure!(self.has_survey, "survey not supported");
        let now = self.time.0.get();
        self.surveys.push(now);
        let busy_ms = (0..now).map(|t| (self.air)(t) * 10).sum();
        let used = SurveyEntry { freq_mhz: 5180, in_use: true, active_ms: Some(now * 1000), busy_ms: Some(busy_ms), ..Default::default() };
        Ok(vec![SurveyEntry { freq_mhz: 2412, ..Default::default() }, used])
    }
    fn trigger_scan(&mut self, _: &str) -> anyhow::Result<()> {
        self.scans.push(self.time.0.get());
        anyhow::ensure!(!self.refuses_scan, "scan refused");
        Ok(())
    }
    fn scan_results(&mut self, _: &str) -> anyhow::Result<Vec<ScanBss>> {
        self.results.push(self.time.0.get());
        Ok(vec![ScanBss { bssid: "02:00:00:00:00:01".into(), freq_mhz: 5180, ..Default::default() }])
    }
}

/// What a run of the poll left.
struct Ran {
    radio: Radio,
    /// The seconds in which the Wi-Fi path had the mark of our scan.
    marked: Vec<u64>,
    records: Vec<Record>,
}

/// Busy from second `BUSY_AT` for 60 s: a round of the poll is at this second.
const BUSY_AT: u64 = GAP_S + 100;
const WLX: &str = "wlx9";

fn busy_minute(t: u64) -> u64 {
    if (BUSY_AT..BUSY_AT + 60).contains(&t) { 60 } else { 0 }
}

/// Runs the poll with the default intervals for `BUSY_AT` + 120 s of virtual time.
async fn run_poll(set: impl FnOnce(&mut Config, &mut Radio), wifi: bool, speed_test_on: Option<&str>) -> Ran {
    let d = tempfile::tempdir().unwrap();
    let time = Time::default();
    let mut radio = Radio {
        time: time.clone(),
        air: busy_minute,
        has_survey: true,
        refuses_scan: false,
        surveys: vec![],
        scans: vec![],
        results: vec![],
    };
    let mut cfg = Config::default();
    set(&mut cfg, &mut radio);
    let (ctx, _stop) = ctx_on(d.path(), &["eth0"], cfg).await;
    if wifi {
        ctx.ifaces.add_new(vec![(WLX.into(), IfaceRole::Wifi)]);
    }
    let _test = speed_test_on.map(|i| ctx.speedtest.enter(i));
    let mut feed = ctx.live.feed.subscribe();
    let clock = time.clone();
    let mut poll = WifiPoll::with_clock(&ctx.intervals(), Box::new(move || s(clock.0.get())));
    let mut marked = Vec::new();
    while time.0.get() < BUSY_AT + 120 {
        let stopped = poll.cycle(&ctx, &mut radio, |d| {
            for _ in 0..d.as_secs() {
                if ctx.scanning_ifaces.lock().unwrap().contains(WLX) {
                    marked.push(time.0.get());
                }
                time.0.set(time.0.get() + 1);
            }
            false
        });
        assert!(!stopped);
    }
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
    Ran { radio, marked, records }
}

#[tokio::test]
async fn the_poll_reads_a_busy_channel_every_second_and_scans_once() {
    let ran = run_poll(|_, _| {}, true, None).await;
    // The second busy reading is at +20 s; the second calm one at +80 s.
    let (from, to) = (BUSY_AT + 20, BUSY_AT + 80);
    let fast: Vec<u64> = ran.radio.surveys.iter().copied().filter(|t| (from..=to).contains(t)).collect();
    assert_eq!(fast, (from..=to).collect::<Vec<_>>(), "a survey every second");
    let slow = ran.radio.surveys.iter().filter(|t| !(from..=to).contains(*t));
    assert!(slow.clone().count() > 90 && slow.clone().all(|t| t % 10 == 0), "the normal period before and after");

    assert_eq!((&ran.radio.scans, &ran.radio.results), (&vec![from], &vec![from + 6]), "one scan and its results");
    assert_eq!(ran.marked, (from..from + 6).collect::<Vec<_>>(), "the ticks of the scan have its mark");

    let reasons: Vec<(u64, &str)> = ran
        .records
        .iter()
        .filter_map(|r| if let Record::Survey { entries, .. } = r { Some(entries) } else { None })
        .flatten()
        .filter_map(|e| Some((e.active_ms? / 1000, e.extra_scan.as_deref()?)))
        .collect();
    assert_eq!(reasons, [(from, "busy_channel")], "the record says why the scan ran");
    assert_eq!(ran.records.iter().filter(|r| matches!(r, Record::Scan(s) if s.fresh && s.bss.len() == 1)).count(), 1);
    // The analyzer takes medians over these records: a busy time has no more of them.
    let loads: Vec<u64> =
        ran.records.iter().filter_map(|r| if let Record::ChannelLoad(c) = r { Some(c.interval_ms) } else { None }).collect();
    assert!(loads.len() > 90 && loads.iter().all(|ms| *ms == 10_000), "{loads:?}");
    let raw = ran.records.iter().filter(|r| matches!(r, Record::Survey { entries, .. } if entries.len() == 1)).count();
    assert_eq!(raw, 60, "each fast reading is stored");
}

#[tokio::test]
async fn the_poll_starts_no_extra_scan_where_none_may_run() {
    // (case, set up, a Wi-Fi path, a speed test on, scan attempts, fast readings)
    type Set = fn(&mut Config, &mut Radio);
    type Row = (&'static str, Set, bool, Option<&'static str>, usize, bool);
    let rows: [Row; 6] = [
        ("the driver refuses the scan: one attempt", |_, r| r.refuses_scan = true, true, None, 1, true),
        ("scan_s = 0", |c, _| c.intervals.scan_s = 0, true, None, 0, true),
        ("a speed test on the cable: the scan waits", |_, _| {}, true, Some("eth0"), 0, true),
        ("a speed test on the Wi-Fi path: our own load", |_, _| {}, true, Some(WLX), 0, false),
        ("no survey from the driver", |_, r| r.has_survey = false, true, None, 0, false),
        ("a host with only a cable", |_, _| {}, false, None, 0, false),
    ];
    for (case, set, wifi, speed_test, scans, fast) in rows {
        let ran = run_poll(set, wifi, speed_test).await;
        assert_eq!(ran.radio.scans.len(), scans, "{case}");
        assert_eq!(ran.radio.surveys.iter().any(|t| t % 10 != 0), fast, "{case}");
        assert!(ran.marked.is_empty(), "{case}: {:?}", ran.marked);
        let reason = |r: &Record| matches!(r, Record::Survey { entries, .. } if entries.iter().any(|e| e.extra_scan.is_some()));
        assert!(!ran.records.iter().any(|r| reason(r) || matches!(r, Record::Scan(_))), "{case}: no scan ran");
    }
}
