use super::super::stages::fixtures::{episode, t0};
use super::*;

fn at(s: i64) -> DateTime<Utc> {
    t0() + Duration::seconds(s)
}

/// A Wi-Fi path with one reading of 10 s for each `(minute, busy %)`, on one channel.
fn path(minutes: impl IntoIterator<Item = (i64, f64)>) -> IfAcc {
    let mut a = IfAcc::default();
    for (m, busy_pct) in minutes {
        let c = ChannelLoad {
            iface: "wlo1".into(),
            freq_mhz: 5180,
            noise_dbm: None,
            busy_pct,
            rx_pct: None,
            tx_pct: None,
            interval_ms: 10_000,
            ..Default::default()
        };
        record_load(&mut a.radio, at(60 * m + 30), &c);
    }
    a
}

/// The busy times of `a`: (first minute, end minute).
fn times(a: IfAcc) -> Vec<(i64, i64)> {
    let mut ifs = BTreeMap::from([("wlo1".to_string(), a)]);
    seal(&mut ifs);
    let minute = |t: DateTime<Utc>| (t - t0()).num_minutes();
    ifs["wlo1"].radio.channel.times.iter().map(|t| (minute(t.span.0), minute(t.span.1))).collect()
}

/// Where a busy time starts and ends: the start limit is 20 % (or twice the usual level), the limit
/// to go on is the middle between the usual level and the start limit.
#[test]
fn a_busy_time_starts_at_the_floor_and_ends_when_the_channel_is_calm() {
    // (name, usual %, the minutes from 40 on, busy times)
    type Row = (&'static str, f64, Vec<f64>, Vec<(i64, i64)>);
    let rows: Vec<Row> = vec![
        ("5 minutes at the floor", 1.0, vec![20.0; 5], vec![(40, 45)]),
        ("4 minutes", 1.0, vec![40.0; 4], vec![]),
        ("just under the floor", 1.0, vec![19.9; 20], vec![]),
        ("a minute above the middle does not end it", 1.0, vec![25.0, 25.0, 11.0, 25.0, 25.0], vec![(40, 45)]),
        ("a calm minute ends it", 1.0, vec![25.0, 25.0, 10.0, 25.0, 25.0, 25.0, 25.0, 25.0], vec![(43, 48)]),
        ("a slow way back is not in it", 1.0, [vec![25.0; 5], vec![15.0; 9]].concat(), vec![(40, 45)]),
        ("under twice the usual level", 15.0, vec![29.0; 20], vec![]),
        ("at twice the usual level", 15.0, vec![30.0; 20], vec![(40, 60)]),
    ];
    for (name, usual, rise, want) in rows {
        let level = |m: i64| usize::try_from(m - 40).ok().and_then(|i| rise.get(i)).copied().unwrap_or(usual);
        assert_eq!(times(path((0..120).map(|m| (m, level(m))))), want, "{name}");
    }
}

/// One minute without a reading does not end a busy time, two do. The usual level needs 30 minutes.
#[test]
fn holes_and_short_sessions() {
    let busy = |m: i64| (m, if (40..60).contains(&m) { 25.0 } else { 1.0 });
    assert_eq!(times(path((0..90).filter(|m| *m != 50).map(busy))), [(40, 60)]);
    assert_eq!(times(path((0..90).filter(|m| !(50..52).contains(m)).map(busy))), [(40, 50), (52, 60)]);
    let short = |n: i64| times(path((0..n).map(|m| (m, if (10..16).contains(&m) { 25.0 } else { 1.0 }))));
    assert_eq!((short(29), short(30)), (vec![], vec![(10, 16)]));
}

/// A survey each 3 minutes gives a busy time too: the longest hole of a fast survey is shorter.
#[test]
fn a_slow_survey_is_no_hole() {
    let mut a = path((0..60).map(|i| (3 * i, if (20..30).contains(&i) { 25.0 } else { 1.0 })));
    for on in &mut a.radio.channel.on {
        on.2 = 180_000;
    }
    assert_eq!(times(a), [(60, 88)]);
}

/// The own load of a bucket is its mean: 1.25 MB in 10 s are 1 Mbit/s. A reading counts as ours when
/// one loud bucket touches it.
#[test]
fn a_reading_in_the_time_of_our_own_load_does_not_count() {
    // (name, ticks as (second, bytes, own test), end of a 10 s reading, ours)
    type Row = (&'static str, Vec<(i64, u64, bool)>, i64, bool);
    let rows: [Row; 7] = [
        ("one burst of 1 MB", vec![(0, 1_000_000, false)], 10, false),
        ("1.25 MB in the bucket", vec![(0, 1_000_000, false), (9, 250_000, false)], 10, true),
        ("1 MB in each of two buckets", vec![(9, 1_000_000, false), (10, 1_000_000, false)], 15, false),
        ("the bucket before the reading", vec![(9, 9_000_000, false)], 20, false),
        ("the bucket after the reading", vec![(10, 9_000_000, false)], 10, false),
        ("our own test without traffic", vec![(5, 0, true)], 10, true),
        ("no tick", vec![], 10, false),
    ];
    for (name, ticks, end, ours) in rows {
        let mut own = own_load::OwnLoad::default();
        for (s, bytes, test) in ticks {
            own.feed(at(s), &tick(bytes, Some(9)), 1.0, test);
        }
        let loud: Vec<i64> = own.loud().collect();
        assert_eq!(own_load::covers(&loud, at(end), 10_000), ours, "{name}");
    }
}

/// A tick of a path with link, with its traffic counters.
fn tick(rx_delta: u64, pkt_delta: Option<u64>) -> Sample {
    let Record::Sample(mut s) = crate::analyze::tests::samp("wlo1", IfaceRole::Wifi, PathState::Ok, 3.0) else { unreachable!() };
    s.link = Some(LinkState { carrier: true, ..s.link.unwrap_or_default() });
    (s.rx_delta, s.pkt_delta) = (Some(rx_delta), pkt_delta);
    s
}

/// "Not read" is not "no traffic": 0 bytes without a packet count, while the path has link, or no byte
/// count (`null`, task 0628), while nobody knows that the path has no link.
#[test]
fn a_time_without_traffic_counters_is_unknown() {
    let no_link = || Sample { link: Some(LinkState::default()), ..tick(0, None) };
    let null = |s: Sample| Sample { rx_delta: None, tx_delta: None, ..s };
    let rows = [
        ("read, and no traffic", tick(0, Some(0)), false),
        ("an old session without a packet count", tick(500, None), false),
        ("not read", tick(0, None), true),
        ("no link: nothing to send", no_link(), false),
        ("null bytes", null(tick(0, None)), true),
        ("null bytes in one direction", Sample { tx_delta: None, ..tick(500, None) }, true),
        ("null bytes, but the packets were counted", null(tick(0, Some(9))), true),
        ("null bytes, null link", Sample { link: None, ..null(tick(0, None)) }, true),
        ("null bytes, no link", null(no_link()), false),
    ];
    for (name, s, unknown) in rows {
        let mut own = own_load::OwnLoad::default();
        own.feed(at(3), &tick(500, Some(9)), 1.0, false);
        own.feed(at(4), &s, 1.0, false);
        own.feed(at(10), &tick(500, Some(9)), 1.0, false);
        assert_eq!((own.unknown().count(), own.loud().count()), (usize::from(unknown), 0), "{name}");
    }
}

#[test]
fn airtime_congestion_needs_an_idle_link_and_a_busy_channel() {
    let mut a = IfAcc {
        radio: RadioAcc { busy: vec![(at(100), 60.0)], ..Default::default() },
        stall: StallAcc {
            stall_events: vec![(at(110), Some(1_000)), (at(110), Some(500_000)), (at(110), None), (at(300), Some(1_000))],
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(congestion_stalls(&a, 1.0), 1, "heavy or unread local traffic and a far-away stall do not count");
    a.radio.busy = vec![(at(100), 54.0)];
    assert_eq!(congestion_stalls(&a, 1.0), 0);
}

#[test]
fn a_small_share_is_not_shown_as_zero() {
    let shown = [22.4, 9.96, 9.94, 3.0, 0.18, 0.096, 0.044, 0.001, 0.0].map(shown_pct);
    assert_eq!(shown, ["22", "10", "9.9", "3", "0.2", "0.1", "0.04", "<0.01", "0"]);
}

/// The one usual level: over the whole session, per channel, each minute once, and absent (never 0)
/// with less than half an hour on a channel.
#[test]
fn the_usual_level_is_the_median_of_the_minutes_of_the_session() {
    let reading = |s: i64, freq_mhz: u32, pct: f64| BusyReading { ts: at(s), freq_mhz, interval_ms: 1000, pct };
    let minute = |m: i64| if m < 40 { 2.0 } else { 6.0 };
    // 40 minutes at 2 %, 30 minutes at 6 % with a reading each second, then 29 minutes on another channel.
    let mut all: Vec<BusyReading> =
        (0..70 * 60).filter(|s| s / 60 >= 40 || s % 30 == 0).map(|s| reading(s, 5180, minute(s / 60))).collect();
    all.extend((70..99).map(|m| reading(m * 60, 2437, 50.0)));
    assert_eq!(usual_busy_levels(&all), BTreeMap::from([(5180, 2.0)]));
    all.push(reading(99 * 60, 2437, 50.0));
    assert_eq!(usual_busy_levels(&all), BTreeMap::from([(2437, 50.0), (5180, 2.0)]));
}

/// The host changes the channel in the middle of a minute and both channels are busy: the minute is
/// in both busy times, and the other time does not lose its failed ticks twice.
#[test]
fn a_minute_with_two_busy_channels_leaves_the_other_time_right() {
    let mut a = path((0..100).map(|m| (m, if (40..60).contains(&m) { 25.0 } else { 1.0 })));
    let on = |m: i64| if (50..90).contains(&m) { 2437 } else { 5180 };
    let c = ChannelLoad {
        iface: "wlo1".into(),
        freq_mhz: 2437,
        noise_dbm: None,
        busy_pct: 25.0,
        rx_pct: None,
        tx_pct: None,
        interval_ms: 10_000,
        ..Default::default()
    };
    for (i, o) in a.radio.channel.on.iter_mut().enumerate() {
        o.1 = on(i as i64);
    }
    // Minute 49 is on 5180 MHz first and then on 2437 MHz.
    record_load(&mut a.radio, at(60 * 49 + 50), &c);
    for s in 0..100 * 60 {
        a.radio.channel.ticks.feed(at(s), s / 60 == 49);
    }
    // Four late answers in the shared minute, one on a calm channel.
    a.stall.stall_events = [49 * 60 + 5, 49 * 60 + 15, 49 * 60 + 25, 49 * 60 + 35, 5 * 60].map(|s| (at(s), Some(0))).to_vec();
    let mut ifs = BTreeMap::from([("wlo1".to_string(), a)]);
    seal(&mut ifs);
    let a = &ifs["wlo1"];
    a.radio.channel.times.iter().for_each(|t| assert!((t.span.0..t.span.1).contains(&at(60 * 49))));
    // Busy: 40..50 on one channel, 49..60 on the other one. The other 80 minutes have no failed tick.
    let counted = |ticks: u64, bad, stalls| finding::Counted { ticks: ticks * 60, bad, stalls };
    let found: Vec<_> = finding::harmful(a, &[], 1.0).iter().map(|t| (t.during, t.other)).collect();
    assert_eq!(found, [(counted(10, 60, 4), counted(80, 0, 1)), (counted(11, 60, 4), counted(80, 0, 1))]);

    // Three outages in the shared minute, and no late answer: each belongs to one busy time only.
    let outage = |s: i64| {
        let mut e = episode("wlo1", IfaceRole::Wifi, 49 * 60 + s, 10, PathState::LanDown);
        let msg = Msg { code: "a_busy_raised".into(), ..Default::default() };
        e.finding.evidence.push(crate::analyze::attribution::Evidence { suspect: None, explains_s: 0.0, host: false, msg });
        e
    };
    let eps = [outage(0), outage(20), outage(40)];
    let a = IfAcc { radio: std::mem::take(&mut ifs.get_mut("wlo1").unwrap().radio), ..Default::default() };
    let found: Vec<_> = finding::harmful(&a, &eps.each_ref(), 1.0).iter().map(|t| (t.during, t.other)).collect();
    assert_eq!(found, [(counted(10, 60, 0), counted(80, 0, 0))]);
}

/// A slow survey without a reading near the outage: the air was full, and the share is the one of the
/// busy time.
#[test]
fn full_air_between_two_readings_has_the_share_of_the_busy_time() {
    let mut a = path((0..60).map(|i| (3 * i, if (20..30).contains(&i) { 25.0 } else { 1.0 })));
    for on in &mut a.radio.channel.on {
        on.2 = 180_000;
    }
    let mut ifs = BTreeMap::from([("wlo1".to_string(), a)]);
    seal(&mut ifs);
    let of = |s: i64| ifs["wlo1"].radio.air_full(at(s), at(s + 10));
    assert_eq!((of(64 * 60 + 50), of(100 * 60)), (Some(BusyRaised { pct: 25.0, usual: 1.0 }), None));
}
