//! The bounded router state against the same rules over the whole list of polls.

use super::super::engine::pct;
use super::super::stages::telemetry::{router_events, router_report};
use super::super::stages::windows::touches_span;
use super::*;

type Poll = (DateTime<Utc>, RouterSample);

fn at(s: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
}

fn up(s: i64, uptime: i64) -> Poll {
    (at(s), RouterSample { uptime_s: Some(uptime as u64), ..Default::default() })
}

fn wan(s: i64, status: &str) -> Poll {
    (at(s), RouterSample { wan_status: Some(status.into()), ..Default::default() })
}

/// A poll with every field that the analysis reads; the rates are different in each poll.
fn full(s: i64, uptime: i64, down: bool) -> Poll {
    let rate = (s * 7919 % 3001) as f64 / 10.0;
    let mut p = up(s, uptime);
    p.1.phy_status = Some(if down { "Down" } else { "Up" }.into());
    (p.1.wan_rx_mbps, p.1.wan_rx_pps, p.1.wan_tx_pps) = (Some(rate), Some(rate * 90.0), Some(rate * 40.0));
    p
}

/// Reboots, WAN-down times and the report of the whole list, sorted by time: the rules with no bound.
fn whole(polls: &[Poll]) -> (Vec<DateTime<Utc>>, Vec<DateTime<Utc>>, RouterReport) {
    let mut v = polls.to_vec();
    v.sort_by_key(|p| p.0);
    let ups: Vec<_> = v.iter().filter_map(|(t, r)| Some((*t, r.uptime_s?))).collect();
    let back = ups.windows(2).filter(|w| w[1].1 + UPTIME_RESET_SLACK_S < w[0].1);
    let mut reboots: Vec<_> = back.map(|w| w[1].0 - Duration::seconds(w[1].1 as i64)).collect();
    reboots.sort();
    let down: Vec<_> = v.iter().filter(|(_, r)| r.wan_down()).map(|p| p.0).collect();
    let part =
        |f: fn(&RouterSample) -> Option<f64>, p| pct(&mut v.iter().filter_map(|(_, r)| f(r)).map(|x| x as f32).collect::<Vec<_>>(), p);
    let report = RouterReport {
        samples: v.len() as u64,
        model: v.iter().rev().find_map(|(_, r)| r.model.clone()),
        link_down_mbps: v.iter().rev().find_map(|(_, r)| r.link_down_mbps),
        uptime_resets: reboots.len() as u32,
        wan_down_samples: down.len() as u64,
        wan_rx_mbps_med: part(|r| r.wan_rx_mbps, 0.5),
        wan_rx_mbps_p95: part(|r| r.wan_rx_mbps, 0.95),
        wan_rx_pps_med: part(|r| r.wan_rx_pps, 0.5),
        wan_rx_pps_p95: part(|r| r.wan_rx_pps, 0.95),
        wan_tx_pps_med: part(|r| r.wan_tx_pps, 0.5),
        wan_tx_pps_p95: part(|r| r.wan_tx_pps, 0.95),
        bytes_saturated: v.iter().any(|(_, r)| r.bytes_saturated),
    };
    (reboots, down, report)
}

/// Checks the bounded state against [`whole`]; with `read_every`, reports are made between the polls.
fn check(name: &str, polls: &[Poll], read_every: usize) {
    let mut acc = RouterAcc::default();
    for (i, (t, r)) in polls.iter().enumerate() {
        acc.push(*t, r);
        if i % read_every == 0 {
            router_events(&acc);
            router_report(&mut acc);
        }
    }
    let (reboots, down, report) = whole(polls);
    let events = router_events(&acc);
    assert_eq!(events.reboots, reboots, "{name}: reboots");
    let got = router_report(&mut acc).expect("polls came");
    assert_eq!(serde_json::to_value(got).unwrap(), serde_json::to_value(report).unwrap(), "{name}: report");
    // Every window around a WAN-down poll, for an episode of one moment and one of 40 s.
    for t in &down {
        for (shift, episode_s) in (-200..=200).flat_map(|shift| [(shift, 0), (shift, 40)]) {
            let start = *t + Duration::seconds(shift);
            let lo = start - Duration::seconds(ROUTER_WAN_DOWN_WINDOW_S);
            let hi = start + Duration::seconds(episode_s + ROUTER_WAN_DOWN_WINDOW_S);
            let want = down.get(down.partition_point(|d| *d < lo)).is_some_and(|d| *d <= hi);
            assert_eq!(touches_span(&events.wan_down, lo, hi), want, "{name}: episode of {episode_s} s at {start}");
        }
    }
}

#[test]
fn the_bounded_state_gives_the_result_of_all_polls() {
    const DAY: i64 = 86_400;
    let model = |s, m: &str| (at(s), RouterSample { model: Some(m.into()), source: Some(m.into()), ..Default::default() });
    let link = |s, mbps| (at(s), RouterSample { link_down_mbps: Some(mbps), ..Default::default() });
    let saturated = (at(5), RouterSample { bytes_saturated: true, ..Default::default() });
    // Six days: a reboot each 100 000 s, no poll for 3 h on day 2, WAN down for 5 min each 7 h.
    let long: Vec<Poll> = (0..6 * DAY / 15)
        .map(|n| n * 15)
        .filter(|s| !(DAY..DAY + 10_800).contains(s))
        .map(|s| full(s, s % 100_000, s % 25_200 < 300))
        .collect();
    // The clock goes back `back` seconds at `from`, so the later polls come between earlier ones.
    let stepped = |from: i64, back: i64| -> Vec<Poll> {
        (0..4 * DAY / 60).map(|n| n * 60).map(|s| up(if s < from { s } else { s - back }, 1000 + s)).collect()
    };
    let rows: [(&str, Vec<Poll>); 13] = [
        ("reboot between two polls", vec![up(0, 5000), up(60, 5060), up(120, 20), up(180, 80)]),
        ("small step back", vec![up(0, 1000), up(10, 980), up(20, 970), up(30, 939)]),
        ("reboot with polls without an uptime between", vec![up(0, 5000), wan(15, "Connected"), wan(30, "Connected"), up(45, 5)]),
        ("reboot in a gap of days", vec![up(0, 5000), up(5 * DAY, 60), up(5 * DAY + 15, 75)]),
        ("out of order", vec![up(60, 5060), up(0, 5000), up(180, 80), up(120, 20), wan(90, "Disconnected"), wan(30, "Disconnected")]),
        ("equal times", vec![up(0, 5000), up(15, 10), up(15, 5015), model(20, "A"), model(20, "B")]),
        ("clock back 1 h", stepped(DAY, 3600)),
        ("clock back 47 h", stepped(3 * DAY, 47 * 3600)),
        ("WAN flaps", (0..40).map(|n| wan(n * 15, if n % 2 == 0 { "Connected" } else { "Connecting" })).collect()),
        ("WAN down, polls 60 s, 61 s and 300 s apart", [0, 60, 120, 181, 242, 542, 842].map(|s| wan(s, "Disconnected")).into()),
        ("WAN down, a late poll joins two spans", [0, 100, 200, 50].map(|s| wan(s, "Disconnected")).into()),
        (
            "another source, an older value comes late",
            vec![model(9, "A"), link(9, 100.0), model(30, "B"), model(20, "C"), link(3, 50.0), saturated],
        ),
        ("six days with all fields", long),
    ];
    for (name, polls) in rows {
        check(name, &polls, usize::MAX);
        check(name, &polls, 777);
    }
}

/// A value that the router never reports stays "not known", not 0; no poll gives no report.
#[test]
fn a_missing_value_is_not_known() {
    let mut acc = RouterAcc::default();
    assert!(router_report(&mut acc).is_none());
    acc.push(at(0), &RouterSample::default());
    let got = serde_json::to_value(router_report(&mut acc).unwrap()).unwrap();
    let want = serde_json::json!({ "samples": 1, "uptime_resets": 0, "wan_down_samples": 0, "bytes_saturated": false });
    assert_eq!(got, want);
}

/// A clock that was years ahead for one poll: the uptimes after it still show a reboot.
#[test]
fn a_poll_far_ahead_does_not_hide_a_later_reboot() {
    let polls = [up(0, 5000), up(400 * 86_400, 5015), up(30, 5030), up(45, 5), up(60, 20)];
    let mut acc = RouterAcc::default();
    polls.iter().for_each(|(t, r)| acc.push(*t, r));
    assert_eq!(acc.reboots(), whole(&polls).0);
    assert_eq!(acc.reboots(), [at(40)]);
}
