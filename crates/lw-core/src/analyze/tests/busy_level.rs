//! Task 0636: a channel that is much busier than usual is named as a likely reason, and it hides the
//! router and the line. One row for each state of the table in the task file, from the records to
//! the report. ADR 0025.

use super::*;
use crate::analyze::attribution::{Attribution, Confidence, Finding, NetworkCause};

/// What the measuring host itself does in the busy minutes.
#[derive(Clone, Copy, PartialEq)]
enum Own {
    Quiet,
    /// Own traffic in Mbit/s, less than the heavy limit of the analyzer.
    Traffic(u64),
    /// Nobody read the traffic counters.
    Unread,
    /// The same as `null` bytes, and the link is `null` in the good ticks (task 0628).
    Null,
    SpeedTest,
    Scan,
}

/// The second path.
#[derive(Clone, Copy, PartialEq)]
enum Other {
    None,
    CableOk,
    CableFails,
    /// Nobody can read the cable in the busy minutes, and nothing answers there (task 0628).
    CableBlind,
    /// A second Wi-Fi path that fails too, on a channel with this busy share in the busy minutes.
    WifiFails(f64),
    /// A second Wi-Fi path without a failure that runs our speed test in the busy minutes.
    WifiSpeedTest,
}

/// A recorded session of one Wi-Fi path: 1 s ticks, a survey each 10 s, 90 minutes.
#[derive(Clone)]
struct Scene {
    /// The busy share of the channel by minute.
    busy: fn(i64) -> f64,
    /// The busy minutes, for `own` and `other`.
    event: std::ops::Range<i64>,
    /// The outages: start (s) and length (s).
    outages: Vec<(i64, i64)>,
    /// The state of `wlo1` by second of an outage. In `wan_down` the router answers.
    state: fn(i64) -> PathState,
    /// The same for a second path that fails.
    other_state: fn(i64) -> PathState,
    /// The link ended with a timeout at the start of each outage: no message of the access point.
    timed_out: bool,
    /// The driver gives a survey of the channel.
    survey: bool,
    own: Own,
    other: Other,
    minutes: i64,
    /// The channel by minute.
    freq: fn(i64) -> u32,
    /// Minutes in which the monitor did not run.
    hole: std::ops::Range<i64>,
    /// Seconds between two surveys in the busy minutes.
    event_survey_s: i64,
    /// Seconds with an answer after 900 ms.
    stalls: Vec<i64>,
    /// The signal (dBm) by minute.
    signal: fn(i64) -> i32,
    /// The minutes in which each tick of `wlo1` is blind (task 0628). Its bytes were read.
    blind: std::ops::Range<i64>,
}

/// 0.1 % on a usual minute, 22 % for 30 minutes.
fn half_hour(m: i64) -> f64 {
    if (35..65).contains(&m) { 22.0 } else { 0.1 }
}
fn calm(_: i64) -> f64 {
    0.1
}
fn lan_down(_: i64) -> PathState {
    PathState::LanDown
}
fn wan_down(_: i64) -> PathState {
    PathState::WanDown
}

/// The session of the task: three outages of 10 s with a silent router in the busy half hour.
fn reject() -> Scene {
    Scene {
        busy: half_hour,
        event: 35..65,
        outages: vec![(40 * 60, 10), (45 * 60, 10), (50 * 60, 10)],
        state: lan_down,
        other_state: lan_down,
        timed_out: false,
        survey: true,
        own: Own::Quiet,
        other: Other::None,
        minutes: 90,
        freq: |_| 5180,
        hole: 0..0,
        event_survey_s: 10,
        stalls: vec![],
        signal: |_| -60,
        blind: 0..0,
    }
}

fn t0() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

fn load(iface: &str, freq_mhz: u32, busy_pct: f64, every_s: i64) -> Record {
    Record::ChannelLoad(ChannelLoad {
        iface: iface.into(),
        freq_mhz,
        noise_dbm: None,
        busy_pct,
        // Some drivers count frames of other networks here: more than `busy_pct`.
        rx_pct: Some(busy_pct + 3.0),
        tx_pct: Some(0.1),
        interval_ms: every_s as u64 * 1000,
        ..Default::default()
    })
}

fn tick(iface: &str, role: IfaceRole, bad: Option<PathState>, own: Own) -> Record {
    let Record::Sample(mut s) = samp(iface, role, bad.unwrap_or(PathState::Ok), 3.0) else { unreachable!() };
    if bad == Some(PathState::WanDown) {
        s.gw = Some(ProbeResult::ok(20.0));
    }
    match own {
        Own::Quiet => s.rx_delta = Some(1_000),
        Own::Traffic(mbps) => s.rx_delta = Some(mbps * 125_000),
        Own::Unread => s.link.as_mut().expect("a read link").carrier = true,
        Own::Null => {
            (s.rx_delta, s.tx_delta) = (None, None);
            s.link = s.link.filter(|_| bad.is_some());
        }
        Own::SpeedTest => s.speedtest_active = true,
        Own::Scan => s.scan_active = true,
    }
    Record::Sample(s)
}

/// A blind tick of `r`: nobody read the link, and nothing answers.
fn blind(r: Record) -> Record {
    let Record::Sample(mut s) = r else { unreachable!() };
    (s.link, s.gw, s.isp, s.state) = (None, Some(ProbeResult::fail("timeout")), None, PathState::Unknown);
    s.net = MultiResult { ok: 0, of: 3, rtt_ms: None, host_ms: None };
    Record::Sample(s)
}

/// The end of the link of `wlo1`.
fn link_end(by_ap: Option<bool>, timed_out: bool) -> Record {
    Record::Event(EventKind::WifiDisconnect { iface: "wlo1".into(), bssid: None, reason_code: None, reason: None, by_ap, timed_out })
}

impl Scene {
    fn report(&self) -> Report {
        let mut a = Analyzer::new(Opts::default());
        for i in 0..self.minutes * 60 {
            let (t, m) = (t0() + Duration::seconds(i), i / 60);
            if self.hole.contains(&m) {
                continue;
            }
            let event = self.event.contains(&m);
            let second = self.outages.iter().find(|(s, len)| (*s..s + len).contains(&i)).map(|(s, _)| i - s);
            let (bad, other_bad) = (second.map(self.state), second.map(self.other_state));
            if self.timed_out && second == Some(0) {
                a.push(&env(t, link_end(None, true)));
            }
            let Record::Sample(mut s) = tick("wlo1", IfaceRole::Wifi, bad, if event { self.own } else { Own::Quiet }) else {
                unreachable!()
            };
            if self.stalls.contains(&i) {
                s.net.rtt_ms = Some(900.0);
            }
            let rec = Record::Sample(s);
            a.push(&env(t, if self.blind.contains(&m) { blind(rec) } else { rec }));
            let every = if event { self.event_survey_s } else { 10 };
            if i % every == 0 && i > 0 {
                if self.survey {
                    a.push(&env(t, load("wlo1", (self.freq)(m), (self.busy)(m), every)));
                }
                let (signal_dbm, freq_mhz) = (Some((self.signal)(m)), Some((self.freq)(m)));
                a.push(&env(
                    t,
                    Record::Wifi(WifiStation { iface: "wlo1".into(), connected: true, signal_dbm, freq_mhz, ..Default::default() }),
                ));
            }
            match self.other {
                Other::None => {}
                Other::CableOk => a.push(&env(t, tick("eth0", IfaceRole::Ethernet, None, Own::Quiet))),
                Other::CableFails => a.push(&env(t, tick("eth0", IfaceRole::Ethernet, other_bad, Own::Quiet))),
                Other::CableBlind => {
                    let cable = tick("eth0", IfaceRole::Ethernet, None, Own::Quiet);
                    a.push(&env(t, if event { blind(cable) } else { cable }));
                }
                Other::WifiFails(busy) => {
                    a.push(&env(t, tick("wlan1", IfaceRole::Wifi, other_bad, Own::Quiet)));
                    if i % 10 == 0 && i > 0 {
                        a.push(&env(t, load("wlan1", 2437, if event { busy } else { 1.0 }, 10)));
                    }
                }
                Other::WifiSpeedTest => {
                    let own = if event { Own::SpeedTest } else { Own::Quiet };
                    a.push(&env(t, tick("wlan1", IfaceRole::Wifi, None, own)));
                }
            }
        }
        a.finish(&[])
    }

    /// The same session on a channel that is calm all the time: no busy rule says anything about it.
    fn before(&self) -> Report {
        Scene { busy: calm, ..self.clone() }.report()
    }
}

/// The findings of the outages of `wlo1`.
fn wlo1(r: &Report) -> Vec<&Episode> {
    r.episodes.iter().filter(|e| e.iface == "wlo1").collect()
}

fn has(f: &Finding, code: &str) -> bool {
    f.evidence.iter().map(|e| &e.msg).chain(f.blinded.iter().map(|b| &b.msg)).any(|m| m.code == code)
}

fn busy_findings(r: &Report) -> Vec<&Msg> {
    r.findings_msg.iter().filter(|m| m.code.starts_with("f_busy_raised")).collect()
}

/// The reject of the task: master says "network, low" and does not name the channel.
#[test]
fn an_outage_on_a_channel_much_busier_than_usual_names_it_and_judges_no_router() {
    let r = reject().report();
    let eps = wlo1(&r);
    assert_eq!(eps.len(), 3);
    for e in &eps {
        let f = &e.finding;
        assert_eq!((f.attribution, f.confidence), (Attribution::Inconclusive, Confidence::Low), "{f:#?}");
        assert_eq!(f.network_causes, [NetworkCause::BusyChannel]);
        let args = |code: &str| {
            let m = f.evidence.iter().map(|e| &e.msg).chain(f.blinded.iter().map(|b| &b.msg)).find(|m| m.code == code).unwrap();
            (m.args["pct"].clone(), m.args["usual"].clone())
        };
        assert_eq!(args("a_busy_raised"), ("22".to_string(), "0.1".to_string()), "both numbers in the cause");
        assert_eq!(args("b_busy_raised"), ("22".to_string(), "0.1".to_string()), "both numbers in the blind");
        assert_eq!(f.blinded.len(), 2, "the router and the line: {f:#?}");
        assert!(e.context.iter().any(|c| c == "channel busy 22% (usual 0.1%)"), "{:?}", e.context);
    }
    assert_eq!((r.network_incidents, r.inconclusive_incidents), (0, 3));

    // The first sentence and the file for a person say the same.
    assert_eq!(crate::verdict::headline(&r, None).code, "inconclusive");
    let md = to_markdown(&r);
    let row = "| inconclusive (low); busy_channel | channel busy 22% (usual 0.1%) |";
    assert_eq!(md.matches(row).count(), 3, "{md}");
    assert!(md.contains("22% of the time, 0.1% is usual"), "{md}");
}

/// Rows of the state table: (name, scene, the busy channel is the cause, the blind of the router and
/// the line, or "").
/// A row without a cause has the finding of the same session on a calm channel.
#[test]
fn each_state_of_the_table_gives_its_cause_and_its_blind() {
    let s = reject;
    let rows: Vec<(&str, Scene, bool, &str)> = vec![
        ("2: a healthy cable", Scene { other: Other::CableOk, ..s() }, true, ""),
        ("2b: a cable that nobody can read is no witness", Scene { other: Other::CableBlind, ..s() }, true, "b_busy_raised"),
        ("3: the cable failed too", Scene { other: Other::CableFails, ..s() }, false, ""),
        ("3b: a Wi-Fi path on a calm channel failed too", Scene { other: Other::WifiFails(1.0), ..s() }, true, ""),
        ("4: a Wi-Fi path in its own busy time failed too", Scene { other: Other::WifiFails(30.0), ..s() }, true, "b_busy_raised"),
        ("5: the router answered", Scene { state: wan_down, ..s() }, false, ""),
        ("6: a peak of 3 minutes", Scene { busy: |m| if (44..47).contains(&m) { 22.0 } else { 0.1 }, ..s() }, false, ""),
        ("7: our own traffic of 2 Mbit/s", Scene { own: Own::Traffic(2), ..s() }, false, "b_busy_own"),
        ("7: our own traffic of 5 Mbit/s", Scene { own: Own::Traffic(5), ..s() }, false, "b_busy_own"),
        ("7: our own traffic, and the router answered", Scene { own: Own::Traffic(5), state: wan_down, ..s() }, false, ""),
        ("7: our own traffic, and a healthy cable", Scene { own: Own::Traffic(5), other: Other::CableOk, ..s() }, false, ""),
        ("7: our own traffic on a calm channel", Scene { own: Own::Traffic(5), busy: calm, ..s() }, false, ""),
        ("7: nobody read the traffic counters then", Scene { own: Own::Unread, ..s() }, false, "b_busy_own"),
        ("7: nobody ever read the traffic counters", Scene { own: Own::Unread, event: 0..90, ..s() }, false, "b_busy_own"),
        ("7: null link and null bytes then", Scene { own: Own::Null, ..s() }, false, "b_busy_own"),
        ("8: our own speed test", Scene { own: Own::SpeedTest, ..s() }, false, ""),
        ("8: our own scan", Scene { own: Own::Scan, ..s() }, false, ""),
        ("8: the speed test of our other Wi-Fi path", Scene { other: Other::WifiSpeedTest, ..s() }, false, ""),
        ("9: a small rise, 0.1 % to 9 %", Scene { busy: |m| half_hour(m).min(9.0), ..s() }, false, ""),
        ("9: 25 % where 15 % is usual", Scene { busy: |m| if (35..65).contains(&m) { 25.0 } else { 15.0 }, ..s() }, false, ""),
        ("1: 35 % where 15 % is usual", Scene { busy: |m| if (35..65).contains(&m) { 35.0 } else { 15.0 }, ..s() }, true, "b_busy_raised"),
        (
            "12: a session of 29 minutes",
            Scene { busy: |m| half_hour(m + 20), event: 15..29, outages: vec![(1200, 10)], minutes: 29, ..s() },
            false,
            "",
        ),
        ("12: 25 minutes on another channel", Scene { freq: |m| if (35..60).contains(&m) { 5500 } else { 5180 }, ..s() }, false, ""),
        ("9: the busy time is most of the session", Scene { busy: |m| if m < 60 { 22.0 } else { 0.1 }, ..s() }, false, ""),
        ("1: a survey each second in the busy time", Scene { event_survey_s: 1, ..s() }, true, "b_busy_raised"),
        (
            "1: the outages are in minutes under the floor",
            Scene { busy: |m| if m % 5 == 0 || m % 5 == 4 { half_hour(m).min(17.0) } else { half_hour(m) }, ..s() },
            true,
            "b_busy_raised",
        ),
        ("9: an outage of 10 minutes from the last busy minute", Scene { outages: vec![(64 * 60, 600)], ..s() }, false, ""),
        ("1: a hole in the busy time", Scene { hole: 52..58, ..s() }, true, "b_busy_raised"),
        ("9: only 3 busy minutes before a hole", Scene { outages: vec![(36 * 60, 10)], hole: 38..58, ..s() }, false, ""),
    ];
    for (name, scene, cause, blind) in rows {
        let r = scene.report();
        let eps = wlo1(&r);
        assert_eq!(eps.len(), scene.outages.len(), "{name}");
        for e in &eps {
            let f = &e.finding;
            assert_eq!(has(f, "a_busy_raised"), cause, "{name}: {f:#?}");
            assert_eq!(f.network_causes.contains(&NetworkCause::BusyChannel), cause, "{name}: {f:#?}");
            for code in ["b_busy_raised", "b_busy_own"] {
                assert_eq!(has(f, code), blind == code, "{name}: {f:#?}");
            }
            if let Some(b) = f.blinded.iter().find(|b| b.msg.code == "b_busy_own") {
                let args = ["pct", "usual"].map(|k| b.msg.args.get(k).map(String::as_str));
                assert_eq!(args, [Some("22"), Some("0.1")], "{name}: both numbers, not only \"full\"");
                assert!(b.msg.text.contains("whether the router or the line failed"), "{name}: {}", b.msg.text);
            }
            if !blind.is_empty() {
                assert_eq!((f.attribution, f.confidence), (Attribution::Inconclusive, Confidence::Low), "{name}");
            }
        }
        if !blind.is_empty() {
            continue;
        }
        let before = scene.before();
        for (e, o) in eps.iter().zip(wlo1(&before)) {
            let (f, o) = (&e.finding, &o.finding);
            assert_eq!((f.attribution, f.confidence), (o.attribution, o.confidence), "{name}: as before");
            if !cause {
                assert_eq!(serde_json::to_value(f).unwrap(), serde_json::to_value(o).unwrap(), "{name}: as before");
            }
        }
    }
}

/// The session finding: the time, both busy shares, and the failed share in and out of the time. It
/// says "likely" and names no source of the load.
#[test]
fn a_harmful_busy_time_is_a_session_finding() {
    let r = reject().report();
    let f = busy_findings(&r);
    assert_eq!(f.len(), 1, "{:?}", r.findings);
    let want = [("from", "01-15 08:35"), ("to", "01-15 09:05"), ("busy", "22"), ("usual", "0.1"), ("fail", "1.7"), ("fail_other", "0")];
    for (k, v) in want {
        assert_eq!(f[0].args.get(k).map(String::as_str), Some(v), "{k}: {:?}", f[0]);
    }
    assert!(f[0].text.contains("likely"), "{}", f[0].text);
    assert!(!f[0].text.contains("device") && !f[0].text.contains("neighbo"), "no source: {}", f[0].text);

    // 13 of the 30 minutes are blind: 30 of 1020 measured ticks failed. A blind tick is no good one and
    // no bad one.
    let r = Scene { blind: 51..64, ..reject() }.report();
    let f = busy_findings(&r);
    assert_eq!(f.iter().map(|m| (m.args["to"].as_str(), m.args["fail"].as_str())).collect::<Vec<_>>(), [("01-15 09:05", "2.9")]);

    let silent: Vec<(&str, Scene)> = vec![
        ("no failure in it", Scene { outages: vec![], ..reject() }),
        ("two outages can be chance", Scene { outages: vec![(2400, 10), (2700, 10)], ..reject() }),
        ("as many failures in the other time", Scene { outages: (5..85).step_by(5).map(|m| (m * 60, 10)).collect(), ..reject() }),
        ("our own traffic", Scene { own: Own::Traffic(2), ..reject() }),
        ("null link and null bytes", Scene { own: Own::Null, ..reject() }),
        ("a calm channel", Scene { busy: calm, ..reject() }),
        ("the router answered each time: the fault is beyond it", Scene { state: wan_down, ..reject() }),
        ("a cable failed each time: the air is not the reason", Scene { other: Other::CableFails, ..reject() }),
        ("the same, over the fixed limit", Scene { busy: |m| half_hour(m) * 4.0, other: Other::CableFails, ..reject() }),
        ("the router answered each time, over the fixed limit", Scene { busy: |m| half_hour(m) * 4.0, state: wan_down, ..reject() }),
        ("two very late answers can be chance", Scene { outages: vec![], stalls: vec![2400, 2700], ..reject() }),
        ("late answers with our own traffic", Scene { outages: vec![], stalls: vec![2400, 2700, 3000], own: Own::Traffic(2), ..reject() }),
    ];
    for (name, scene) in silent {
        assert!(busy_findings(&scene.report()).is_empty(), "{name}");
    }
}

/// Very late answers alone are harm too, and the finding counts them.
#[test]
fn very_late_answers_on_a_busier_channel_are_a_session_finding() {
    let r = Scene { outages: vec![], stalls: vec![2400, 2700, 3000], ..reject() }.report();
    let f = busy_findings(&r);
    assert_eq!(f.len(), 1, "{:?}", r.findings);
    assert_eq!((f[0].args["stalls"].as_str(), f[0].args["fail"].as_str()), ("3", "0"));
}

/// A weaker signal in the same time is named beside the busy channel, and neither is called the cause.
#[test]
fn a_weaker_signal_in_the_busy_time_is_named_too() {
    let weaker = |m: i64| if (35..65).contains(&m) { -67 } else { -60 };
    let r = Scene { signal: weaker, ..reject() }.report();
    let f = busy_findings(&r);
    assert_eq!(f.iter().map(|m| m.code.as_str()).collect::<Vec<_>>(), ["f_busy_raised", "f_busy_raised_signal"]);
    assert_eq!((f[1].args["dbm"].as_str(), f[1].args["usual"].as_str()), ("-67", "-60"));
    assert!(f[1].text.contains("cannot say which"), "{}", f[1].text);

    let as_usual = |m: i64| if (35..65).contains(&m) { -62 } else { -60 };
    let r = Scene { signal: as_usual, ..reject() }.report();
    assert_eq!(busy_findings(&r).len(), 1, "2 dB is no weaker signal");
}

/// A session with many busy times stays readable: the three worst ones, and the number of the others.
#[test]
fn many_busy_times_give_three_lines_and_a_number() {
    let busy = |m: i64| if m % 40 >= 32 { 30.0 } else { 0.5 };
    // Three outages in each of the five busy times; the last ones are the longest.
    let outages = (0..5).flat_map(|k| [33, 35, 37].map(|m| ((k * 40 + m) * 60, 8 + 2 * k))).collect();
    let r = Scene { busy, event: 0..0, outages, minutes: 200, ..reject() }.report();
    let f = busy_findings(&r);
    assert_eq!(
        f.iter().map(|m| m.code.as_str()).collect::<Vec<_>>(),
        ["f_busy_raised", "f_busy_raised", "f_busy_raised", "f_busy_raised_more"]
    );
    assert_eq!(f[3].args["n"], "2");
    assert_eq!(f[0].args["to"], "01-15 11:20", "the worst one first");
}

/// Two Wi-Fi paths on busy air fail together for one reason, also when one of them is only at the
/// fixed limit: the second path is no proof against the router or the line.
#[test]
fn a_second_wifi_path_on_busy_air_is_no_second_witness() {
    let r = Scene { busy: |_| 80.0, other: Other::WifiFails(30.0), ..reject() }.report();
    assert_eq!(r.episodes.len(), 6);
    for e in &r.episodes {
        let f = &e.finding;
        assert_eq!((f.attribution, f.confidence), (Attribution::Inconclusive, Confidence::Low), "{}: {f:#?}", e.iface);
        assert_eq!(has(f, "a_busy_channel"), e.iface == "wlo1", "80 % is usual there: the fixed limit names it");
    }
}

/// The router answered one of two Wi-Fi paths on busy air: that path is a witness, so nothing is hidden,
/// also when the answers are too few for a proof (ADR 0010).
#[test]
fn a_wifi_path_that_the_router_answered_is_a_witness_on_busy_air_too() {
    type State = fn(i64) -> PathState;
    // 54 of 60 ticks with a router answer: 90 %, under the limit of the proof.
    let most: State = |s| if s % 10 == 9 { PathState::LanDown } else { PathState::WanDown };
    use Confidence::{High, Low, Medium};
    // Row 1 has a witness but no layer: the router or beyond it (ADR 0027), so medium confidence.
    let rows: [(&str, State, State, Attribution, Confidence); 4] = [
        ("4b: the router answered both in 90 % of the ticks", most, most, Attribution::Network, Medium),
        ("4b: it answered the other path", lan_down, wan_down, Attribution::Network, High),
        ("4b: it answered the other path in 90 %", lan_down, most, Attribution::Network, High),
        ("4: it answered nobody", lan_down, lan_down, Attribution::Inconclusive, Low),
    ];
    for (name, state, other_state, want, confidence) in rows {
        let r = Scene { state, other_state, outages: vec![(45 * 60, 60)], other: Other::WifiFails(30.0), ..reject() }.report();
        let f = &wlo1(&r)[0].finding;
        assert_eq!(
            (f.attribution, f.confidence, f.blinded.len()),
            (want, confidence, if want == Attribution::Network { 0 } else { 2 }),
            "{name}: {f:#?}"
        );
    }
}

/// A timeout is no witness only on busy air. A weak signal without a busy channel has the result that it
/// had before the busy rules, also in a session without a survey.
#[test]
fn a_timeout_with_a_weak_signal_is_judged_as_before_when_the_channel_is_not_busy() {
    let s = || Scene { signal: |_| -80, outages: vec![(45 * 60, 20)], timed_out: true, ..reject() };
    let rows = [
        ("no survey", Scene { survey: false, ..s() }, Attribution::Network, Confidence::High),
        ("a calm channel", Scene { busy: calm, ..s() }, Attribution::Network, Confidence::High),
        ("a busy time", s(), Attribution::Inconclusive, Confidence::Low),
        ("over the fixed limit", Scene { busy: |_| 80.0, ..s() }, Attribution::Inconclusive, Confidence::Low),
    ];
    for (name, scene, attribution, confidence) in rows {
        let r = scene.report();
        let f = &wlo1(&r)[0].finding;
        assert_eq!((f.attribution, f.confidence), (attribution, confidence), "{name}: {f:#?}");
        assert!(has(f, "a_ap_disconnect") && has(f, "a_weak_signal"), "{name}: {f:#?}");
    }
}

/// A Wi-Fi path without cable on a full channel lost its link for 4 minutes, and another program scanned
/// all the time. An end of the link that is only a timeout is no act of the access point.
fn lost_link(by_ap: Option<bool>, timed_out: bool) -> Finding {
    let mut a = Analyzer::new(Opts::default());
    let gone = 45 * 60..49 * 60;
    for i in 0..90 * 60 {
        let (t, lost) = (t0() + Duration::seconds(i), gone.contains(&i));
        a.push(&env(t, tick("wlo1", IfaceRole::Wifi, lost.then_some(PathState::LinkDown), if lost { Own::Scan } else { Own::Quiet })));
        if i % 10 == 0 && i > 0 {
            a.push(&env(t, load("wlo1", 5180, half_hour(i / 60), 10)));
        }
    }
    a.push(&env(t0() + Duration::seconds(gone.start), link_end(by_ap, timed_out)));
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 1);
    r.episodes[0].finding.clone()
}

#[test]
fn a_lost_link_on_a_full_channel_blames_the_network_only_when_the_access_point_ended_it() {
    let f = lost_link(None, true);
    assert_eq!((f.attribution, f.confidence), (Attribution::Inconclusive, Confidence::Low), "{f:#?}");
    assert!(has(&f, "b_busy_own") && has(&f, "a_ap_disconnect"), "{f:#?}");
    let f = lost_link(Some(true), false);
    assert_eq!((f.attribution, f.confidence), (Attribution::NetworkDespiteHost, Confidence::High), "{f:#?}");
    assert!(f.blinded.is_empty(), "{f:#?}");
}
