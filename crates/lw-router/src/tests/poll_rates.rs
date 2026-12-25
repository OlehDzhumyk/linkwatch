//! The rates of whole polls (task 0826): a router on loopback moves the fake clock of the host while it works.

use super::*;
use lw_model::NoRateCause;
use std::sync::{Arc, Mutex};

const NIGHT: u64 = 8 * 3600 * 1000;
const RX: &str = "TotalBytesReceived";
const TX: &str = "TotalBytesSent";
const RP: &str = "TotalPacketsReceived";
const TP: &str = "TotalPacketsSent";
const LINK: &str = "CommonLinkProperties";
const STATUS: &str = "StatusInfo";
/// Each request of the poll fails.
const ALL: &str = "*";
/// The router has no service of the totals.
const NO_SERVICE: &str = "no service";

/// What one request costs before the router reads its counter, in ms: awake and asleep.
type Cost = (&'static str, u64, u64);

struct World {
    now: Now,
    costs: Vec<Cost>,
    /// The request that gets an error, no answer at all when a `!` is before its name, or an
    /// answer without a value when a `?` is there.
    fails: Option<&'static str>,
    /// The four totals at a real time.
    totals: fn(Duration) -> [u64; 4],
}

impl World {
    fn pass(&mut self, awake_ms: u64, asleep_ms: u64) {
        self.now.real += Duration::from_millis(awake_ms + asleep_ms);
        self.now.awake += Duration::from_millis(awake_ms);
    }

    fn answer(&mut self, request: &str) -> String {
        const TOTALS: &str = "<service>\
            <serviceType>urn:schemas-upnp-org:service:WANCommonInterfaceConfig:1</serviceType><controlURL>/c</controlURL></service>";
        const LINE: &str = "<service>\
            <serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType><controlURL>/i</controlURL></service>";
        let asks = |name: &str| request.contains(&format!("#Get{name}\""));
        for (name, awake, asleep) in self.costs.clone() {
            if asks(name) {
                self.pass(awake, asleep);
            }
        }
        if self.fails.and_then(|name| name.strip_prefix('!')).is_some_and(asks) {
            return String::new();
        }
        if self.fails.and_then(|name| name.strip_prefix('?')).is_some_and(asks) {
            return "HTTP/1.1 200 OK\r\n\r\n<Response></Response>".into();
        }
        if self.fails.is_some_and(|name| name == ALL || asks(name)) {
            return "HTTP/1.1 500 Error\r\n\r\n".into();
        }
        let totals = [RX, TX, RP, TP].into_iter().zip((self.totals)(self.now.real));
        let body = match totals.into_iter().find(|(name, _)| asks(name)) {
            Some((name, total)) => format!("<New{name}>{total}</New{name}>"),
            None if request.starts_with("GET") && self.fails == Some(NO_SERVICE) => format!("<root>{LINE}</root>"),
            None if request.starts_with("GET") => format!("<root>{TOTALS}{LINE}</root>"),
            None => "<NewConnectionStatus>Connected</NewConnectionStatus>".into(),
        };
        format!("HTTP/1.1 200 OK\r\n\r\n{body}")
    }
}

/// One poll: the requests that cost time, and the request that fails.
#[derive(Default)]
struct Script {
    costs: Vec<Cost>,
    fails: Option<&'static str>,
}

fn slow(costs: &[Cost]) -> Script {
    Script { costs: costs.to_vec(), fails: None }
}

/// The samples of polls with a pause of 15 s after each one. A failed poll gives an empty sample.
async fn samples_of(totals: fn(Duration) -> [u64; 4], polls: Vec<Script>) -> Vec<RouterSample> {
    let start = Now { real: Duration::from_secs(1000), awake: Duration::ZERO };
    let world = Arc::new(Mutex::new(World { now: start, costs: Vec::new(), fails: None, totals }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cfg = RouterConfig { upnp_url: Some(format!("http://{}/desc.xml", l.local_addr().unwrap())), ..Default::default() };
    let router = world.clone();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = l.accept().await {
            let mut req = Vec::new();
            while !(req.starts_with(b"GET") && req.ends_with(b"\r\n\r\n")) && !req.ends_with(b"Envelope>") {
                let mut part = [0u8; 2048];
                match c.read(&mut part).await {
                    Ok(n) if n > 0 => req.extend(&part[..n]),
                    _ => break,
                }
            }
            let answer = router.lock().unwrap().answer(&String::from_utf8_lossy(&req));
            let _ = c.write_all(answer.as_bytes()).await;
        }
    });
    let clock = world.clone();
    let mut poller = Poller::with_clock(move || clock.lock().unwrap().now);
    let mut out = Vec::new();
    for Script { costs, fails } in polls {
        {
            let mut world = world.lock().unwrap();
            (world.costs, world.fails) = (costs, fails);
        }
        out.push(poller.poll(Ipv4Addr::LOCALHOST, &cfg).await.unwrap_or_default());
        world.lock().unwrap().pass(15_000, 0);
    }
    out
}

/// A constant true rate, another one for each counter: 8, 16, 24 and 32 for each ms.
fn constant(real: Duration) -> [u64; 4] {
    [8, 16, 24, 32].map(|rate| 5_000_000_000 + rate * real.as_millis() as u64)
}

const FULL: [Option<f64>; 4] = [Some(0.064), Some(0.128), Some(24_000.0), Some(32_000.0)];

/// Four rates of each sample, without the last digits of a float.
fn rates(samples: &[RouterSample]) -> Vec<[Option<f64>; 4]> {
    let round = |rate: Option<f64>| rate.map(|r| (r * 1e6).round() / 1e6);
    samples.iter().map(|s| [s.wan_rx_mbps, s.wan_tx_mbps, s.wan_rx_pps, s.wan_tx_pps].map(round)).collect()
}

/// Review 0824, f6: a poll of 14 s, then fast ones. The time from poll end to poll end gave up to 1.6 times
/// the true rate here.
#[tokio::test]
async fn a_slow_poll_does_not_change_a_constant_rate() {
    let long = [(LINK, 3000, 0), (RX, 2000, 0), (TX, 2000, 0), (RP, 2000, 0), (TP, 2000, 0), (STATUS, 3000, 0)];
    let got = samples_of(constant, vec![slow(&[]), slow(&long), slow(&[]), slow(&[])]).await;
    assert_eq!(rates(&got), [[None; 4], FULL, FULL, FULL]);
    // Polls that are all slow have the rate as before too.
    let got = samples_of(constant, vec![slow(&long), slow(&long), slow(&long)]).await;
    assert_eq!(rates(&got), [[None; 4], FULL, FULL]);
}

/// H1: one answer without a total. Its counter has no rate in this poll and in the next one.
#[tokio::test]
async fn one_failed_answer_takes_only_its_own_rate() {
    for (i, name) in [RX, TX, RP, TP].into_iter().enumerate() {
        let failed = Script { costs: vec![(name, 2000, 0)], fails: Some(name) };
        let got = samples_of(constant, vec![slow(&[]), failed, slow(&[]), slow(&[])]).await;
        let mut without = FULL;
        without[i] = None;
        assert_eq!(rates(&got), [[None; 4], without, without, FULL], "{name}");
    }
}

/// Review 0824, f1, H2: a sleep of 5 s in a poll. It is certain for a total whose own request has no sleep.
#[tokio::test]
async fn a_short_sleep_in_a_poll_takes_only_the_rate_of_its_request() {
    let polls = |name| vec![slow(&[]), slow(&[(name, 100, 5000)]), slow(&[]), slow(&[])];
    for other in [LINK, STATUS] {
        assert_eq!(rates(&samples_of(constant, polls(other)).await), [[None; 4], FULL, FULL, FULL], "{other}");
    }
    for (i, name) in [RX, TX, RP, TP].into_iter().enumerate() {
        let mut without = FULL;
        without[i] = None;
        assert_eq!(rates(&samples_of(constant, polls(name)).await), [[None; 4], without, without, FULL], "{name}");
    }
}

/// Review 0824, f2: the poll starts before its first request and ends after its last one. In a night the
/// packets can have an overflow, so the mark is not certain.
#[tokio::test]
async fn the_mark_has_the_time_of_the_whole_poll() {
    fn by_day(real: Duration) -> [u64; 4] {
        [0, 0, if real.as_secs() < 1014 { 2_000_000_000 } else { 900_000_000 }, 0]
    }
    fn by_night(real: Duration) -> [u64; 4] {
        [0, 0, if real.as_secs() < 1014 + NIGHT / 1000 { 2_000_000_000 } else { 900_000_000 }, 0]
    }
    let mark = |samples: Vec<RouterSample>| samples[1].counter_reset;
    assert_eq!(mark(samples_of(by_day, vec![slow(&[]), slow(&[])]).await), Some(true));
    assert_eq!(mark(samples_of(by_night, vec![slow(&[(LINK, 0, NIGHT)]), slow(&[])]).await), None, "the start of the first poll");
    assert_eq!(mark(samples_of(by_day, vec![slow(&[]), slow(&[(STATUS, 0, NIGHT)])]).await), None, "the end of the second poll");
}

/// H3: the example of task 0826 behind two failed polls. The next poll has rates again.
#[tokio::test]
async fn a_reset_behind_failed_polls_gives_no_rate() {
    fn cleared(real: Duration) -> [u64; 4] {
        if real.as_secs() < 1014 { [3_000_000_000, 7, 8, 9] } else { [real.as_millis() as u64, 8, 9, 10] }
    }
    let silent = || Script { costs: Vec::new(), fails: Some(ALL) };
    let got = samples_of(cleared, vec![slow(&[]), silent(), silent(), slow(&[]), slow(&[])]).await;
    assert_eq!(got[3].wan_rx_bytes, Some(1_045_000));
    assert_eq!(rates(&got), [[None; 4], [None; 4], [None; 4], [None; 4], [Some(0.008), Some(0.0), Some(0.0), Some(0.0)]]);
}

/// Two failed polls leave the totals before them. After three the poller looks for the router again, and
/// nobody knows if the new totals are of the same one.
#[tokio::test]
async fn three_failed_polls_in_sequence_give_no_rate() {
    let silent = || Script { costs: Vec::new(), fails: Some(ALL) };
    let got =
        samples_of(constant, vec![slow(&[]), silent(), silent(), slow(&[]), silent(), silent(), silent(), slow(&[]), slow(&[])]).await;
    let none = [None; 4];
    assert_eq!(rates(&got), [none, none, none, FULL, none, none, none, none, FULL]);
}

/// Task 0829, H4: a 0 at the second poll, and one or three failed polls after it.
#[tokio::test]
async fn a_0_and_a_failed_poll_after_it_give_no_rate() {
    fn one_zero(real: Duration) -> [u64; 4] {
        if (1014..1029).contains(&real.as_secs()) { [0; 4] } else { constant(real) }
    }
    let silent = || Script { costs: Vec::new(), fails: Some(ALL) };
    let none = [None; 4];
    let got = samples_of(one_zero, vec![slow(&[]), slow(&[]), silent(), slow(&[]), slow(&[])]).await;
    assert_eq!(got[1].wan_tx_bytes, Some(0), "the session keeps the answer of the router");
    assert_eq!(rates(&got), [none, none, none, none, FULL]);
    let got = samples_of(one_zero, vec![slow(&[]), slow(&[]), silent(), silent(), silent(), slow(&[]), slow(&[])]).await;
    assert_eq!(rates(&got), [none, none, none, none, none, none, FULL]);
    assert_eq!(got.iter().filter(|s| s.counter_reset == Some(true)).count(), 0);
}

/// The causes of the four absent rates of each sample. A failed poll has none.
fn causes(samples: &[RouterSample]) -> Vec<[Option<NoRateCause>; 4]> {
    samples.iter().map(|s| [s.no_rate.rx_mbps, s.no_rate.tx_mbps, s.no_rate.rx_pps, s.no_rate.tx_pps]).collect()
}

/// Task 0833, H1, H3: an error of the router for one total, no answer to one request, and a sleep in it.
#[tokio::test]
async fn a_total_that_did_not_come_has_its_cause() {
    use NoRateCause::*;
    let silent = ["!TotalBytesReceived", "!TotalBytesSent", "!TotalPacketsReceived", "!TotalPacketsSent"];
    let empty = ["?TotalBytesReceived", "?TotalBytesSent", "?TotalPacketsReceived", "?TotalPacketsSent"];
    for (i, ((name, silent), empty)) in [RX, TX, RP, TP].into_iter().zip(silent).zip(empty).enumerate() {
        let one = |cause| std::array::from_fn(|k| (k == i).then_some(cause));
        let rows = [
            ("an error", Script { costs: Vec::new(), fails: Some(name) }, NoTotal, NoTotalBefore),
            ("an answer without the total", Script { costs: Vec::new(), fails: Some(empty) }, NoTotal, NoTotalBefore),
            ("no answer", Script { costs: Vec::new(), fails: Some(silent) }, NoAnswer, NoTotalBefore),
            ("no answer in time", Script { costs: vec![(name, 3000, 0)], fails: Some(silent) }, NoAnswer, NoTotalBefore),
            ("no answer over a sleep", Script { costs: vec![(name, 100, 5000)], fails: Some(silent) }, HostSlept, HostSlept),
        ];
        for (case, script, now, next) in rows {
            let got = samples_of(constant, vec![slow(&[]), script, slow(&[]), slow(&[])]).await;
            assert_eq!(causes(&got), [[Some(FirstPoll); 4], one(now), one(next), [None; 4]], "{case}: {name}");
        }
    }
}

/// H3: a router without the service of the totals.
#[tokio::test]
async fn a_router_without_totals_says_so_in_each_poll() {
    use NoRateCause::*;
    let polls = (0..3).map(|_| Script { costs: Vec::new(), fails: Some(NO_SERVICE) }).collect();
    assert_eq!(causes(&samples_of(constant, polls).await), [[Some(FirstPoll); 4], [Some(NoTotal); 4], [Some(NoTotal); 4]]);
}

/// Two failed polls take no rate; three have their own cause, and a sleep of this host goes before it.
#[tokio::test]
async fn failed_polls_have_their_cause_in_the_next_poll() {
    use NoRateCause::*;
    let failed = |costs: &[Cost]| Script { costs: costs.to_vec(), fails: Some(ALL) };
    let none = [None; 4];
    let got = samples_of(constant, vec![slow(&[]), failed(&[]), failed(&[]), slow(&[]), slow(&[])]).await;
    assert_eq!(causes(&got), [[Some(FirstPoll); 4], none, none, none, none]);
    for (asleep, want) in [(0, FailedPolls), (NIGHT, HostSlept)] {
        let night = failed(&[(LINK, 0, asleep)]);
        let got = samples_of(constant, vec![slow(&[]), night, failed(&[]), failed(&[]), slow(&[]), slow(&[])]).await;
        assert_eq!(causes(&got), [[Some(FirstPoll); 4], none, none, none, [Some(want); 4], none], "{asleep} ms asleep");
    }
}

/// Review 0833, f4: after three failed polls nobody knows if the totals at the limit are of the same router.
#[tokio::test]
async fn totals_at_the_limit_are_not_marked_over_three_failed_polls() {
    fn at_limit(_: Duration) -> [u64; 4] {
        [u64::from(u32::MAX); 4]
    }
    let failed = || Script { costs: Vec::new(), fails: Some(ALL) };
    for (failures, want) in [(2, true), (3, false)] {
        let mut polls = vec![slow(&[])];
        polls.extend((0..failures).map(|_| failed()));
        polls.extend([slow(&[]), slow(&[])]);
        let marks: Vec<bool> = samples_of(at_limit, polls).await.iter().rev().take(2).map(|s| s.bytes_saturated).collect();
        assert_eq!(marks, [true, want], "{failures} failed polls, the last poll first");
    }
}
