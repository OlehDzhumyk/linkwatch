//! Tests of the `mlme` listener (task 0649): the notices about the radio link and the state of their source.

use super::*;
use crate::config::Config;
use crate::fs_network_facts::{ctx_on, events_so_far};
use crate::model::{RadioNoticeSupport, ReaderState, radio_notice_support};
use anyhow::anyhow;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

const S: u64 = 1_000_000_000;

/// A group that gives one step for each receive, then nothing.
#[derive(Default)]
struct Script {
    steps: VecDeque<anyhow::Result<Vec<MlmeEvent>>>,
    /// Counts the opens of the group after the first one.
    reopened: u32,
    refuses_open: bool,
}

impl GroupSource for Script {
    type Event = MlmeEvent;
    fn next_events(&mut self) -> anyhow::Result<Option<Vec<MlmeEvent>>> {
        self.steps.pop_front().transpose()
    }
    fn reopen(&mut self) -> anyhow::Result<()> {
        self.reopened += 1;
        if self.refuses_open { Err(anyhow!(std::io::Error::from(std::io::ErrorKind::PermissionDenied))) } else { Ok(()) }
    }
}

fn script(steps: impl IntoIterator<Item = Vec<MlmeEvent>>) -> Script {
    Script { steps: steps.into_iter().map(Ok).collect(), ..Script::default() }
}

/// A listener as after a first open that worked.
fn opened<I: Fn(&str) -> IfaceIndex>(ctx: &Ctx, index: I) -> Listener<I> {
    start(ctx, index, || Ok(()), |_| true).expect("the open works").0
}

fn beacon(ifindex: u32) -> MlmeEvent {
    MlmeEvent::Notice { ifindex, notice: RadioNotice::BeaconLoss, packets: None }
}

fn lost_packets(ifindex: u32, packets: Option<u32>) -> MlmeEvent {
    MlmeEvent::Notice { ifindex, notice: RadioNotice::PacketLoss, packets }
}

/// Kind, path, packets, `of` and `lost` of each notice.
type Row = (RadioNotice, Option<String>, Option<u32>, Option<RadioNotice>, Option<u64>);

fn notices(events: &[EventKind]) -> Vec<Row> {
    let row =
        |e: &EventKind| if let EventKind::RadioNotice(n) = e { Some((n.notice, n.iface.clone(), n.packets, n.of, n.lost)) } else { None };
    events.iter().filter_map(row).collect()
}

fn states(events: &[EventKind]) -> Vec<(Option<String>, ReaderState, Option<ReaderWhy>)> {
    let state = |e: &EventKind| match e {
        EventKind::ReaderState(e) if e.reader == ReaderName::WifiNotices => Some((e.iface.clone(), e.state, e.why)),
        _ => None,
    };
    events.iter().filter_map(state).collect()
}

fn some(name: &str) -> Option<String> {
    Some(name.to_string())
}

const GAP: Row = (RadioNotice::Gap, None, None, None, None);

fn gone(ifindex: u32) -> MlmeEvent {
    MlmeEvent::Disconnect { ifindex, bssid: None, reason_code: Some(3), by_ap: Some(false), timed_out: false }
}

/// The path of each disconnect.
fn disconnected(events: &[EventKind]) -> Vec<String> {
    let path = |e: &EventKind| if let EventKind::WifiDisconnect { iface, .. } = e { Some(iface.clone()) } else { None };
    events.iter().filter_map(path).collect()
}

fn add_wifi(ctx: &Ctx, names: &[&str]) {
    ctx.ifaces.add_new(names.iter().map(|n| (n.to_string(), IfaceRole::Wifi)).collect());
}

/// I2: an open source with a quiet driver is `on`, and "does the driver send it" stays not known.
#[tokio::test]
async fn a_quiet_driver_has_an_open_source_and_no_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlo1"]);
    let mut feed = ctx.live.feed.subscribe();
    let mut l = opened(&ctx, |_: &str| IfaceIndex::Known(3));
    for at in 0..100 {
        l.round(&ctx, &mut script([]), || at * S).unwrap();
    }
    let events = events_so_far(&ctx, &mut feed).await;
    assert_eq!(states(&events), [(some("wlo1"), ReaderState::On, None)], "one time, and not for the cable");
    assert_eq!(notices(&events), []);
    assert_eq!(radio_notice_support(&events, RadioNotice::BeaconLoss, "wlo1"), RadioNoticeSupport::NotKnown);
}

/// H3, H4: two paths, an interface that is not measured, and an adapter that comes back with a new index.
#[tokio::test]
async fn each_notice_goes_to_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlo1", "wlx9"]);
    let mut feed = ctx.live.feed.subscribe();
    let stick = Cell::new(IfaceIndex::Known(4));
    let mut l = opened(&ctx, |name: &str| if name == "wlx9" { stick.get() } else { IfaceIndex::Known(3) });
    let first = vec![beacon(3), lost_packets(4, Some(50)), beacon(7), lost_packets(3, None)];
    l.round(&ctx, &mut script([first]), || S).unwrap();
    stick.set(IfaceIndex::Gone);
    l.round(&ctx, &mut script([]), || 12 * S).unwrap();
    stick.set(IfaceIndex::Known(9));
    l.round(&ctx, &mut script([vec![lost_packets(9, Some(60)), beacon(4)]]), || 13 * S).unwrap();
    let want = [
        (RadioNotice::BeaconLoss, some("wlo1"), None, None, None),
        (RadioNotice::PacketLoss, some("wlx9"), Some(50), None, None),
        (RadioNotice::PacketLoss, some("wlo1"), None, None, None),
        (RadioNotice::PacketLoss, some("wlx9"), Some(60), None, None),
        // A late message about the adapter before.
        (RadioNotice::BeaconLoss, some("wlx9"), None, None, None),
    ];
    assert_eq!(notices(&events_so_far(&ctx, &mut feed).await), want);
}

/// H4: an adapter that stays away has no open source.
#[tokio::test]
async fn an_adapter_that_is_away_is_not_on() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlx9"]);
    let mut feed = ctx.live.feed.subscribe();
    let index = Cell::new(IfaceIndex::Gone);
    let mut l = opened(&ctx, |_: &str| index.get());
    let mut listen = |from: u64, to: u64| (from..to).for_each(|at| l.round(&ctx, &mut script([]), || at * S).unwrap());
    listen(0, 15);
    assert_eq!(states(&events_so_far(&ctx, &mut feed).await), [], "away for a moment: neither on nor away");
    listen(15, 30);
    assert_eq!(states(&events_so_far(&ctx, &mut feed).await), [(some("wlx9"), ReaderState::NotHere, Some(ReaderWhy::NoSource))]);
}

/// H1, H2: a burst has a bound and a count, and messages that the kernel dropped are a gap.
#[tokio::test]
async fn a_burst_and_an_overrun_are_in_the_session() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlo1"]);
    let mut feed = ctx.live.feed.subscribe();
    let mut l = opened(&ctx, |_: &str| IfaceIndex::Known(3));
    let burst = std::iter::repeat_n(beacon(3), 25).chain([MlmeEvent::Lost]).collect();
    l.round(&ctx, &mut script([burst]), || S).unwrap();
    let events = events_so_far(&ctx, &mut feed).await;
    let got = notices(&events);
    assert_eq!(got.len(), 11);
    assert!(got[..10].iter().all(|n| n.0 == RadioNotice::BeaconLoss), "{got:?}");
    assert_eq!(got[10], GAP, "how many the kernel dropped is not known");
    // A minute later the count comes, also when no notice comes.
    l.round(&ctx, &mut script([]), || 62 * S).unwrap();
    let count = |n| (RadioNotice::Gap, some("wlo1"), None, Some(RadioNotice::BeaconLoss), Some(n));
    assert_eq!(notices(&events_so_far(&ctx, &mut feed).await), [count(15)]);
    // The listener ends before the count is due.
    l.round(&ctx, &mut script([std::iter::repeat_n(beacon(3), 12).collect()]), || 63 * S).unwrap();
    l.finish(&ctx);
    assert_eq!(notices(&events_so_far(&ctx, &mut feed).await).last(), Some(&count(6)), "6 places came back in 62 s");
}

/// An error of the socket: a gap, and `failed` only after three of them; never `on` without a receive that worked.
#[tokio::test]
async fn a_receive_that_fails_is_a_gap_and_never_on() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlx9"]);
    let mut feed = ctx.live.feed.subscribe();
    let want = if cfg!(target_os = "linux") {
        (some("wlx9"), ReaderState::Failed, Some(ReaderWhy::Permission))
    } else {
        (some("wlx9"), ReaderState::NotHere, Some(ReaderWhy::NotBuilt))
    };
    for states_now in [vec![], vec![], vec![want]] {
        // The supervisor starts the task again: a new listener each time.
        let mut src =
            Script { steps: [Err(anyhow!(std::io::Error::from(std::io::ErrorKind::PermissionDenied)))].into(), ..Script::default() };
        assert!(opened(&ctx, |_: &str| IfaceIndex::Known(3)).round(&ctx, &mut src, || S).is_err());
        let events = events_so_far(&ctx, &mut feed).await;
        assert_eq!((notices(&events), states(&events)), (vec![GAP], states_now));
    }
}

/// A group that does not open is tried again, and the session says so after three tries.
#[tokio::test]
async fn a_group_that_does_not_open_is_not_on_and_is_tried_again() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlx9"]);
    let mut feed = ctx.live.feed.subscribe();
    let tries = Cell::new(0);
    let slept = RefCell::new(Vec::new());
    let open = || {
        tries.set(tries.get() + 1);
        if tries.get() < 4 { Err(anyhow!(std::io::Error::from(std::io::ErrorKind::NotFound))) } else { Ok(tries.get()) }
    };
    let sleep = |d| {
        slept.borrow_mut().push(d);
        false
    };
    assert_eq!(group::open_source(&ctx, RULE, open, sleep), Some(4));
    assert_eq!(*slept.borrow(), [group::limits::RETRY_OPEN; 3]);
    let why = if cfg!(target_os = "linux") { ReaderWhy::NoSource } else { ReaderWhy::NotBuilt };
    assert_eq!(states(&events_so_far(&ctx, &mut feed).await), [(some("wlx9"), ReaderState::NotHere, Some(why))]);
    // The stop request ends the wait.
    assert_eq!(group::open_source(&ctx, RULE, || Err::<(), _>(anyhow!("closed")), |_| true), None);
}

/// Review 0649 f1: the kernel says the disconnect after the files of the adapter are gone.
#[tokio::test]
async fn the_last_disconnect_of_an_adapter_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlx9"]);
    let mut feed = ctx.live.feed.subscribe();
    let index = Cell::new(IfaceIndex::Known(4));
    let mut l = opened(&ctx, |_: &str| index.get());
    index.set(IfaceIndex::Gone);
    l.round(&ctx, &mut script([vec![gone(4), gone(7)]]), || S).unwrap();
    // An index that a look learned, and the one before it.
    index.set(IfaceIndex::Known(5));
    l.round(&ctx, &mut script([]), || 12 * S).unwrap();
    index.set(IfaceIndex::Gone);
    l.round(&ctx, &mut script([vec![gone(5), gone(4)]]), || 13 * S).unwrap();
    let paths = disconnected(&events_so_far(&ctx, &mut feed).await);
    assert_eq!(paths, ["wlx9"; 3], "one before the first look, two after it, and none of an interface that is not measured");
}

/// Review 0649 r2 f1: an index belongs to the name of now, also when the old name stays a path. The wrong name
/// is the first or the last one in the map.
#[tokio::test]
async fn a_message_goes_to_the_name_that_has_the_index_now() {
    let dir = tempfile::tempdir().unwrap();
    let (k, away) = (IfaceIndex::Known, IfaceIndex::Gone);
    // (case, the index of wlan0 and wlx9 at the open, then in each second; the paths of messages 3 and 4)
    type Row<'a> = (&'a str, [IfaceIndex; 2], &'a [[IfaceIndex; 2]], [&'a str; 2]);
    let rows: [Row; 6] = [
        ("wlan0 gets the name wlx9", [k(4), away], &[[away, k(4)]], ["-", "wlx9"]),
        ("wlx9 gets the name wlan0", [away, k(4)], &[[k(4), away]], ["-", "wlan0"]),
        ("the two exchange their names", [k(3), k(4)], &[[k(4), k(3)]], ["wlx9", "wlan0"]),
        ("the old name has a new adapter", [k(4), away], &[[k(3), k(4)]], ["wlan0", "wlx9"]),
        ("the previous index of wlan0", [k(4), away], &[[k(3), away], [k(3), k(4)]], ["wlan0", "wlx9"]),
        ("the previous index of wlx9", [away, k(4)], &[[away, k(3)], [k(4), k(3)]], ["wlx9", "wlan0"]),
    ];
    for (case, at_open, then, want) in rows {
        let (ctx, _stop) = ctx_on(&dir.path().join(case), &["eth0"], Config::default()).await;
        add_wifi(&ctx, &["wlan0", "wlx9"]);
        let mut feed = ctx.live.feed.subscribe();
        let index = Cell::new(at_open);
        let mut l = opened(&ctx, |name: &str| index.get()[usize::from(name == "wlx9")]);
        let mut at = 0;
        let mut round = |events| {
            at += S;
            l.round(&ctx, &mut script([events]), || at).unwrap();
        };
        round(vec![]);
        for now in then {
            // The names are read at this message, and not again before message 3: that one must read them itself.
            round(vec![gone(77)]);
            index.set(*now);
        }
        for (ifindex, want) in [3, 4].into_iter().zip(want) {
            round(vec![gone(ifindex)]);
            let got = disconnected(&events_so_far(&ctx, &mut feed).await);
            assert_eq!(got.first().map_or("-", String::as_str), want, "{case}: index {ifindex}");
        }
    }
}

/// Review 0649 r2 f4: a path that joins between two looks does not wait for the next one.
#[tokio::test]
async fn a_path_that_joins_is_looked_at_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlo1"]);
    let mut l = opened(&ctx, |name: &str| IfaceIndex::Known(if name == "wlo1" { 3 } else { 4 }));
    let mut src = script([]);
    l.round(&ctx, &mut src, || S).unwrap();
    add_wifi(&ctx, &["wlx9"]);
    l.round(&ctx, &mut src, || 2 * S).unwrap();
    assert_eq!(src.reopened, 1);
}

/// Review 0649 f3: the content and the order of the events that are no notice.
#[tokio::test]
async fn a_disconnect_and_an_association_keep_their_content_and_order() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlo1"]);
    let ap = |n: u8| Some(format!("02:00:00:00:00:{n:02x}"));
    let station =
        crate::model::WifiStation { iface: "wlo1".into(), connected: true, bssid: ap(1), freq_mhz: Some(5180), ..Default::default() };
    ctx.live.update(|s| s.ifaces.entry("wlo1".into()).or_default().wifi = Some(station));
    let mut feed = ctx.live.feed.subscribe();
    let mut l = opened(&ctx, |_: &str| IfaceIndex::Known(3));
    let first = vec![
        MlmeEvent::ChannelSwitch { ifindex: 3, freq_mhz: 5500 },
        MlmeEvent::Associated { ifindex: 3, bssid: ap(2), roam: true },
        MlmeEvent::Associated { ifindex: 7, bssid: ap(3), roam: true },
    ];
    let second = vec![
        MlmeEvent::Disconnect { ifindex: 3, bssid: ap(2), reason_code: Some(4), by_ap: Some(true), timed_out: false },
        MlmeEvent::Disconnect { ifindex: 3, bssid: None, reason_code: None, by_ap: None, timed_out: true },
    ];
    let mut src = script([first, second]);
    for at in 0..3 {
        l.round(&ctx, &mut src, || at * S).unwrap();
    }
    let mut got = events_so_far(&ctx, &mut feed).await;
    got.retain(|e| !matches!(e, EventKind::ReaderState(_)));
    let reason = Some(wifi::nl80211::reason_name(4).to_string());
    let want = [
        EventKind::ChannelChange { iface: "wlo1".into(), from_mhz: Some(5180), to_mhz: Some(5500), not_before: None },
        EventKind::Roam { iface: "wlo1".into(), from_bssid: ap(1), to_bssid: ap(2), not_before: None },
        EventKind::WifiDisconnect { iface: "wlo1".into(), bssid: ap(2), reason_code: Some(4), reason, by_ap: Some(true), timed_out: false },
        EventKind::WifiDisconnect { iface: "wlo1".into(), bssid: None, reason_code: None, reason: None, by_ap: None, timed_out: true },
    ];
    assert_eq!(serde_json::to_value(&got).unwrap(), serde_json::to_value(want).unwrap());
}

/// Review 0649 f2: a new index can mean that cfg80211 was loaded again, and then the old socket is in no group.
#[tokio::test]
async fn a_new_index_opens_the_group_again_before_on() {
    let dir = tempfile::tempdir().unwrap();
    let on = |name| (some(name), ReaderState::On, None);
    let away = |name| (some(name), ReaderState::NotHere, Some(ReaderWhy::NoSource));
    // (case, index of wlo1 and wlx9 at the open, then for 30 s, then at the end; the states in this order)
    let (k, gone) = (IfaceIndex::Known, IfaceIndex::Gone);
    let rows = [
        ("one adapter away and back", [k(3), k(4)], [k(3), gone], [k(3), k(9)], 1, vec![on("wlo1"), away("wlx9")]),
        ("a reload, one of two is back", [k(3), k(4)], [gone, gone], [k(8), gone], 1, vec![away("wlo1"), away("wlx9")]),
        ("a reload with no adapter there", [gone, gone], [gone, gone], [k(8), k(9)], 1, vec![away("wlo1"), away("wlx9")]),
        ("a reload between two looks", [k(3), k(4)], [k(8), k(9)], [k(8), k(9)], 1, vec![on("wlo1"), on("wlx9")]),
        ("no change", [k(3), k(4)], [k(3), k(4)], [k(3), k(4)], 0, vec![on("wlo1"), on("wlx9")]),
        (
            "unreadable is no new index",
            [k(3), k(4)],
            [k(3), IfaceIndex::Unreadable],
            [k(3), k(4)],
            0,
            vec![on("wlo1"), (some("wlx9"), ReaderState::Failed, Some(ReaderWhy::Unreadable))],
        ),
    ];
    for (case, at_open, then, end, opens, want) in rows {
        let (ctx, _stop) = ctx_on(&dir.path().join(case), &["eth0"], Config::default()).await;
        add_wifi(&ctx, &["wlo1", "wlx9"]);
        let mut feed = ctx.live.feed.subscribe();
        let index = Cell::new(at_open);
        let mut l = opened(&ctx, |name: &str| index.get()[usize::from(name == "wlx9")]);
        let mut src = script([]);
        index.set(then);
        (0..35).for_each(|at| l.round(&ctx, &mut src, || at * S).unwrap());
        index.set(end);
        (35..60).for_each(|at| l.round(&ctx, &mut src, || at * S).unwrap());
        let events = events_so_far(&ctx, &mut feed).await;
        assert_eq!((src.reopened, notices(&events)), (opens, vec![GAP; opens as usize]), "{case}");
        assert_eq!(states(&events), want, "{case}");
        if case == "a reload between two looks" {
            assert_eq!(notices(&events[..1]), [GAP], "the gap comes before the first `on`");
        }
    }
}

/// Review 0649 f2: a reload between the read of the index and the open.
#[tokio::test]
async fn a_new_index_in_the_time_of_the_open_is_seen() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlx9"]);
    let index = Cell::new(IfaceIndex::Known(4));
    let open = || {
        index.set(IfaceIndex::Known(9));
        Ok(script([]))
    };
    let (mut l, mut src) = start(&ctx, |_: &str| index.get(), open, |_| true).unwrap();
    let mut feed = ctx.live.feed.subscribe();
    l.round(&ctx, &mut src, || S).unwrap();
    assert_eq!((src.reopened, states(&events_so_far(&ctx, &mut feed).await)), (1, vec![]));
    // The next receive proves the new socket. A reload during this open would also show here, not 10 s later.
    l.round(&ctx, &mut src, || S + S / 2).unwrap();
    let on = (some("wlx9"), ReaderState::On, None);
    assert_eq!((src.reopened, states(&events_so_far(&ctx, &mut feed).await)), (1, vec![on]));
}

/// Review 0649 f2: the open is refused, and what waits in a socket that still works is read first.
#[tokio::test]
async fn a_new_index_is_never_on_before_the_open() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlx9"]);
    let mut feed = ctx.live.feed.subscribe();
    let index = Cell::new(IfaceIndex::Known(4));
    let mut l = opened(&ctx, |_: &str| index.get());
    index.set(IfaceIndex::Known(9));
    let mut src = Script { refuses_open: true, ..script([vec![beacon(9)], vec![lost_packets(9, Some(50))]]) };
    l.round(&ctx, &mut src, || S).unwrap();
    l.round(&ctx, &mut src, || S).unwrap();
    assert_eq!(src.reopened, 0, "the socket still gives messages");
    assert!(l.round(&ctx, &mut src, || S).is_err());
    let events = events_so_far(&ctx, &mut feed).await;
    let of = |notice, packets| (notice, some("wlx9"), packets, None, None);
    assert_eq!(notices(&events), [of(RadioNotice::BeaconLoss, None), of(RadioNotice::PacketLoss, Some(50)), GAP]);
    assert_eq!(states(&events), [], "not on, and not failed after one try");
}

/// Review 0649 r2 f3 (task 0825): messages come with no pause, and one adapter is new since the open. The states still
/// come, after the open, and what was read before the open is kept.
#[tokio::test]
async fn a_flow_of_messages_does_not_delay_the_states() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlo1", "wlx9"]);
    let mut feed = ctx.live.feed.subscribe();
    let (stick, reads) = (Cell::new(4), Cell::new(0));
    let mut l = opened(&ctx, |name: &str| {
        reads.set(reads.get() + u32::from(name == "wlo1"));
        IfaceIndex::Known(if name == "wlx9" { stick.get() } else { 3 })
    });
    stick.set(9);
    reads.set(0);
    // Each 100 ms a message that is no event: it reads no index, so each read is one of the looks.
    let mut src = script([]);
    let mut flow = |from_ds: u64, to_ds: u64, events: Vec<MlmeEvent>| {
        for at in from_ds..to_ds {
            src.steps.push_back(Ok(if at + 1 == to_ds { events.clone() } else { vec![] }));
            l.round(&ctx, &mut src, || at * S / 10).unwrap();
        }
        src.reopened
    };
    assert_eq!(flow(0, 100, vec![]), 0, "what waits in the socket is read first");
    assert_eq!((states(&events_so_far(&ctx, &mut feed).await), reads.get()), (vec![], 1));
    assert_eq!(flow(100, 101, vec![lost_packets(9, Some(50))]), 1);
    let events = events_so_far(&ctx, &mut feed).await;
    assert_eq!(notices(&events), [(RadioNotice::PacketLoss, some("wlx9"), Some(50), None, None), GAP]);
    assert_eq!(states(&events), [], "not on before a receive of the new socket");
    reads.set(0);
    assert_eq!(flow(101, 401, vec![]), 1);
    let on = |name| (some(name), ReaderState::On, None);
    assert_eq!(states(&events_so_far(&ctx, &mut feed).await), [on("wlo1"), on("wlx9")]);
    assert_eq!(reads.get(), 3, "one look each 10 s");
}

/// Review 0649 f5: the stop request comes before the count of a burst is due.
#[tokio::test]
async fn the_stop_leaves_no_notice_without_a_count() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlo1"]);
    let mut feed = ctx.live.feed.subscribe();
    let l = opened(&ctx, |_: &str| IfaceIndex::Known(3));
    let now = || {
        stop.send(true).unwrap();
        S
    };
    listen(&ctx, l, script([std::iter::repeat_n(beacon(3), 13).collect()]), now).unwrap();
    let got = notices(&events_so_far(&ctx, &mut feed).await);
    assert_eq!((got.len(), got.last()), (11, Some(&(RadioNotice::Gap, some("wlo1"), None, Some(RadioNotice::BeaconLoss), Some(3)))));
}

/// Review 0649 f6: a panic loses the counts of the listener, so the session has a gap.
#[tokio::test]
async fn a_panic_of_the_listener_is_a_gap() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    let mut feed = ctx.live.feed.subscribe();
    assert!(on_thread(ctx.clone(), |_| Ok(())).await.is_ok());
    assert!(on_thread(ctx.clone(), |_| Err(anyhow!("a receive failed"))).await.is_err());
    assert_eq!(notices(&events_so_far(&ctx, &mut feed).await), [], "the listener stores its own gap");
    assert!(on_thread(ctx.clone(), |_| panic!("test")).await.is_err());
    assert_eq!(notices(&events_so_far(&ctx, &mut feed).await), [GAP]);
}
