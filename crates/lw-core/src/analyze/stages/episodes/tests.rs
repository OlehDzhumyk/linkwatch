//! Tests of stage `episodes`.

use super::super::fixtures::t0;
use super::*;

fn tick(state: PathState) -> BadTick {
    BadTick {
        state,
        isp_known: true,
        hour: 3,
        router_answered: true,
        hop: HopTick::Silent,
        router: None,
        band: None,
        late_s: None,
        own: Default::default(),
        self_traffic: false,
        dns: None,
        tcp_ok: false,
        debounce_ticks: 0,
    }
}

/// An episode keeps how many of its bad ticks had a router answer (task 0300): 80 `wan_down`
/// ticks with the gateway answering and 20 `lan_down` ticks without proves no layer.
#[test]
fn a_closed_episode_counts_its_ticks_with_a_router_answer() {
    const { assert!(crate::classify::limits::GATEWAY_EVIDENCE_SHARE > 1.0 - NEAR_STATE_SHARE) };
    let mut o = OpenEp::default();
    for s in 0..100 {
        let lan = s < 20;
        let state = if lan { PathState::LanDown } else { PathState::WanDown };
        o.add_bad_tick(at(s), BadTick { router_answered: !lan, ..tick(state) });
    }
    let ep = o.close("wlo1", Some(IfaceRole::Wifi), Duration::seconds(1), 1.0).expect("episode");
    assert_eq!(ep.state, PathState::WanDown, "20 % lan_down is below the near-state share");
    let span = Some((at(0), at(99)));
    assert_eq!(ep.flags.gateway, GatewayEvidence { bad_ticks: 100, answered: 80, span, ..GatewayEvidence::NONE });
    assert!(!ep.flags.gateway.proves_router_reached());
}

fn at(s: i64) -> DateTime<Utc> {
    t0() + Duration::seconds(s)
}

#[test]
fn most_frequent_state_names_the_episode() {
    // 9 WAN ticks and 1 LAN tick: the LAN share (10 %) is below the near-state share.
    assert_eq!(dominant_state(&[(PathState::WanDown, 9), (PathState::LanDown, 1)]), PathState::WanDown);
}

#[test]
fn nearer_state_with_a_quarter_share_names_the_episode() {
    assert_eq!(dominant_state(&[(PathState::WanDown, 3), (PathState::LanDown, 1)]), PathState::LanDown);
    assert_eq!(dominant_state(&[(PathState::DnsDown, 5), (PathState::IspDown, 5)]), PathState::IspDown, "tie goes to the nearer failure");
    assert_eq!(dominant_state(&[]), PathState::Unknown);
}

#[test]
fn onset_state_is_the_first_bad_state_not_the_dominant_one() {
    let mut o = OpenEp::default();
    // The path starts as WAN down, then the router stops answering for most of the episode.
    for (s, st) in
        [(0, PathState::WanDown), (1, PathState::LanDown), (2, PathState::LanDown), (3, PathState::LanDown), (4, PathState::WanDown)]
    {
        o.add_bad_tick(at(s), tick(st));
    }
    let ep = o.close("eth0", Some(IfaceRole::Ethernet), Duration::seconds(1), 1.0).expect("episode");
    assert_eq!((ep.onset_state, ep.state), (PathState::WanDown, PathState::LanDown));
    // An episode that never changes starts as it ends.
    let mut o = OpenEp::default();
    o.add_bad_tick(at(0), tick(PathState::IspDown));
    o.add_bad_tick(at(1), tick(PathState::IspDown));
    let ep = o.close("eth0", None, Duration::seconds(1), 1.0).expect("episode");
    assert_eq!((ep.onset_state, ep.state), (PathState::IspDown, PathState::IspDown));
}

#[test]
fn onset_skips_a_one_tick_blip_of_another_state() {
    // 1 LanDown tick, then 80 WanDown ticks: the blip is noise for the onset as well.
    let states = [(PathState::LanDown, 1), (PathState::WanDown, 80)];
    assert_eq!((onset_state(&states), dominant_state(&states)), (PathState::WanDown, PathState::WanDown));
    // 40 LanDown ticks, then 41 WanDown ticks: the first state is a real part of the episode.
    let states = [(PathState::LanDown, 40), (PathState::WanDown, 41)];
    assert_eq!((onset_state(&states), dominant_state(&states)), (PathState::LanDown, PathState::LanDown));
    // A quarter of the ticks is enough to start the episode; a tenth is not.
    assert_eq!(onset_state(&[(PathState::WanDown, 3), (PathState::DnsDown, 9)]), PathState::WanDown);
    assert_eq!(onset_state(&[(PathState::WanDown, 1), (PathState::DnsDown, 9)]), PathState::DnsDown);
    assert_eq!(onset_state(&[]), PathState::Unknown);
}

#[test]
fn closed_episode_names_the_onset_by_the_share_rule() {
    let mut o = OpenEp::default();
    o.add_bad_tick(at(0), tick(PathState::LanDown));
    for s in 1..=80 {
        o.add_bad_tick(at(s), tick(PathState::WanDown));
    }
    let ep = o.close("wlo1", Some(IfaceRole::Wifi), Duration::seconds(1), 1.0).expect("episode");
    assert_eq!((ep.onset_state, ep.state), (PathState::WanDown, PathState::WanDown));
}

#[test]
fn an_isp_down_tick_counts_as_wan_down_while_the_hop_is_not_known() {
    // An old recording says `isp_down` for 300 ticks; the hop was known from tick `known`.
    // Per tick, as the live loop: (dominant state, the hop was known in its ticks).
    for (known, want) in [(50, (PathState::IspDown, true)), (250, (PathState::WanDown, false)), (0, (PathState::IspDown, true))] {
        let mut o = OpenEp::default();
        for s in 0..300 {
            o.add_bad_tick(at(s), BadTick { isp_known: s >= known, ..tick(PathState::IspDown) });
        }
        let ep = o.close("eth0", None, Duration::seconds(1), 1.0).expect("episode");
        assert_eq!((ep.state, ep.flags.isp_known), want, "known from tick {known}");
    }
}

#[test]
fn closed_episode_ends_one_tick_after_the_last_bad_tick() {
    let mut o = OpenEp::default();
    for s in [10, 11, 12] {
        o.add_bad_tick(at(s), tick(PathState::LanDown));
    }
    assert!(!o.is_stale(at(15), 5), "3 s after the last bad tick is inside the gap");
    assert!(o.is_stale(at(18), 5));
    let ep = o.close("eth0", Some(IfaceRole::Ethernet), Duration::seconds(1), 1.0).expect("episode");
    assert_eq!((ep.start, ep.end), (at(10), at(13)));
    assert!((ep.duration_s - 3.0).abs() < 1e-9);
    assert_eq!((ep.ticks, ep.state, ep.role), (3, PathState::LanDown, IfaceRole::Ethernet));
    assert_eq!(ep.flags.hour_ticks[3], 3);
    // The accumulator is empty again.
    assert!(o.close("eth0", None, Duration::seconds(1), 1.0).is_none());
    assert!(!o.is_stale(at(1000), 5));
}

#[test]
fn own_scan_and_speed_test_are_noted_in_the_episode() {
    let mut o = OpenEp::default();
    o.add_bad_tick(
        at(0),
        BadTick {
            own: crate::classify::OwnActivity { scan: true, speedtest: true, scan_tail: false },
            band: Some("5 GHz".into()),
            ..tick(PathState::WanDown)
        },
    );
    let ep = o.close("wlo1", Some(IfaceRole::Wifi), Duration::seconds(1), 1.0).expect("episode");
    let codes: Vec<&str> = ep.context.iter().map(|m| m.code.as_str()).collect();
    assert_eq!(codes, ["c_own_scan", "c_own_speed"]);
    assert_eq!(ep.flags.own, OwnTicks { scan: 1, speedtest: 1, ..Default::default() });
    assert_eq!(ep.band.as_deref(), Some("5 GHz"));
}

#[test]
fn open_episodes_are_closed_and_the_band_is_backfilled_from_the_wifi_stream() {
    let mut ifs: BTreeMap<String, IfAcc> = BTreeMap::new();
    let w = ifs.entry("wlo1".into()).or_default();
    w.link.role = Some(IfaceRole::Wifi);
    w.open.add_bad_tick(at(100), tick(PathState::WanDown));
    w.radio.wifi_freqs.push((at(90), 5180));
    w.radio.wifi_freqs.push((at(400), 2412)); // too far from the episode
    let e = ifs.entry("eth0".into()).or_default();
    e.link.role = Some(IfaceRole::Ethernet);
    e.open.add_bad_tick(at(50), tick(PathState::LanDown));
    // Two closed episodes start in the same second; the Wi-Fi one was closed first.
    use super::super::fixtures::closed;
    let done =
        vec![closed("wlo1", IfaceRole::Wifi, 10, 2, PathState::WanDown), closed("eth0", IfaceRole::Ethernet, 10, 2, PathState::LanDown)];
    let out = finalize(done, &ifs, Duration::seconds(1), 1.0);
    let order: Vec<(&str, i64)> = out.iter().map(|e| (e.iface.as_str(), (e.start - t0()).num_seconds())).collect();
    assert_eq!(order, [("eth0", 10), ("wlo1", 10), ("eth0", 50), ("wlo1", 100)], "sorted by start, then interface");
    assert_eq!(out[3].band.as_deref(), Some("5 GHz"));
    assert_eq!(out[2].band, None, "wired episodes get no band");
    assert!(
        ifs.get_mut("wlo1").expect("iface").open.close("wlo1", None, Duration::seconds(1), 1.0).is_some(),
        "the open episode stays open"
    );
}
