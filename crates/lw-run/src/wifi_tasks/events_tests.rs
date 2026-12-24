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
struct Script(VecDeque<anyhow::Result<Vec<MlmeEvent>>>);

impl MlmeSource for Script {
    fn next_events(&mut self) -> anyhow::Result<Vec<MlmeEvent>> {
        self.0.pop_front().unwrap_or_else(|| Ok(Vec::new()))
    }
}

fn script(steps: impl IntoIterator<Item = Vec<MlmeEvent>>) -> Script {
    Script(steps.into_iter().map(Ok).collect())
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
    let mut l = Listener::new(|_: &str| IfaceIndex::Known(3));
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
    let mut l = Listener::new(|name: &str| if name == "wlx9" { stick.get() } else { IfaceIndex::Known(3) });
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
    ];
    assert_eq!(notices(&events_so_far(&ctx, &mut feed).await), want);
}

/// H4: an adapter that stays away has no open source; when it is back, it has one again.
#[tokio::test]
async fn an_adapter_that_is_away_is_not_on() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlx9"]);
    let mut feed = ctx.live.feed.subscribe();
    let index = Cell::new(IfaceIndex::Gone);
    let mut l = Listener::new(|_: &str| index.get());
    let mut listen = |from: u64, to: u64| (from..to).for_each(|at| l.round(&ctx, &mut script([]), || at * S).unwrap());
    listen(0, 15);
    assert_eq!(states(&events_so_far(&ctx, &mut feed).await), [], "away for a moment: neither on nor away");
    listen(15, 30);
    assert_eq!(states(&events_so_far(&ctx, &mut feed).await), [(some("wlx9"), ReaderState::NotHere, Some(ReaderWhy::NoSource))]);
    // The tracker holds a change back for 10 minutes of its own clock, so a new path shows the way back.
    index.set(IfaceIndex::Known(5));
    add_wifi(&ctx, &["wlx7"]);
    listen(30, 31);
    assert_eq!(states(&events_so_far(&ctx, &mut feed).await), [(some("wlx7"), ReaderState::On, None)]);
}

/// H1, H2: a burst has a bound and a count, and messages that the kernel dropped are a gap.
#[tokio::test]
async fn a_burst_and_an_overrun_are_in_the_session() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    add_wifi(&ctx, &["wlo1"]);
    let mut feed = ctx.live.feed.subscribe();
    let mut l = Listener::new(|_: &str| IfaceIndex::Known(3));
    let burst = std::iter::repeat_n(beacon(3), 25).chain([MlmeEvent::Lost]).collect();
    l.round(&ctx, &mut script([burst]), || S).unwrap();
    let events = events_so_far(&ctx, &mut feed).await;
    let got = notices(&events);
    assert_eq!(got.len(), 11);
    assert!(got[..10].iter().all(|n| n.0 == RadioNotice::BeaconLoss), "{got:?}");
    assert_eq!(got[10], (RadioNotice::Gap, None, None, None, None), "how many the kernel dropped is not known");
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
    let gap = (RadioNotice::Gap, None, None, None, None);
    let want = if cfg!(target_os = "linux") {
        (some("wlx9"), ReaderState::Failed, Some(ReaderWhy::Permission))
    } else {
        (some("wlx9"), ReaderState::NotHere, Some(ReaderWhy::NotBuilt))
    };
    for states_now in [vec![], vec![], vec![want]] {
        // The supervisor starts the task again: a new listener each time.
        let mut src = Script([Err(anyhow!(std::io::Error::from(std::io::ErrorKind::PermissionDenied)))].into());
        assert!(Listener::new(|_: &str| IfaceIndex::Known(3)).round(&ctx, &mut src, || S).is_err());
        let events = events_so_far(&ctx, &mut feed).await;
        assert_eq!((notices(&events), states(&events)), (vec![gap.clone()], states_now));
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
    assert_eq!(open_source(&ctx, open, sleep), Some(4));
    assert_eq!(*slept.borrow(), [limits::RETRY_OPEN; 3]);
    let why = if cfg!(target_os = "linux") { ReaderWhy::NoSource } else { ReaderWhy::NotBuilt };
    assert_eq!(states(&events_so_far(&ctx, &mut feed).await), [(some("wlx9"), ReaderState::NotHere, Some(why))]);
    // The stop request ends the wait.
    assert_eq!(open_source(&ctx, || Err::<(), _>(anyhow!("closed")), |_| true), None);
}
