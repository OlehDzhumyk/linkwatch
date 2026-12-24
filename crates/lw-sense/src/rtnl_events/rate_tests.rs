//! The rate bound as the listener shows it: which changes are stored at which time, and when the
//! count of the others comes. The rows were recorded before task 0752 and stay equal.

use super::*;
use crate::wifi::netlink::tests::{nla, nlmsg};
use std::collections::VecDeque;

const MS: u64 = 1_000_000;

/// Changes at one time: the time in ms and their number. 0: a receive that timed out.
pub(crate) type Step = (u64, u32);

/// `len` steps from a fixed seed: mostly short pauses, some of 10 s to 90 s, a few of an hour.
pub(crate) fn generated(len: usize) -> Vec<Step> {
    let mut seed = 0x0752_u64;
    let mut next = |below: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % below
    };
    let mut at = 1_000;
    let step = |_| {
        at += match next(20) {
            0 => 3_600_000,
            1..=4 => 10_000 + next(80_000),
            _ => next(6_000),
        };
        (at, if next(4) == 0 { 0 } else { next(25) as u32 })
    };
    (0..len).map(step).collect()
}

/// A script of datagrams, each at its own time.
struct Script {
    steps: VecDeque<(u64, Received)>,
    now: u64,
}

impl Source for Script {
    fn receive(&mut self) -> Result<Received> {
        let (at, received) = self.steps.pop_front().unwrap();
        self.now = at;
        Ok(received)
    }
    /// `eth0` with its default route.
    fn snapshot(&mut self) -> Result<Vec<Vec<u8>>> {
        let link = [&[0, 0, 1, 0][..], &2i32.to_ne_bytes(), &1u32.to_ne_bytes(), &[0; 4], &nla(3, b"eth0\0")].concat();
        let route = [&[2, 0, 0, 0, 254, 3, 0, 1][..], &[0; 4], &nla(4, &2u32.to_ne_bytes()), &nla(5, &[192, 0, 2, 1])].concat();
        Ok(vec![nlmsg(16, 0, 0, &link), nlmsg(24, 0, 0, &route)])
    }
    fn now_ns(&self) -> u64 {
        self.now
    }
}

/// One change of the gateway: failed (`up` false) or reachable.
fn neighbour(up: bool) -> Vec<u8> {
    let state: u16 = if up { 0x02 } else { 0x20 };
    let body = [&[2, 0, 0, 0][..], &2i32.to_ne_bytes(), &state.to_ne_bytes(), &[0; 2], &nla(1, &[192, 0, 2, 1])].concat();
    nlmsg(28, 0, 0, &body)
}

/// For each step the number of stored changes and the count of its `gap`; then the count at the stop.
fn stored(steps: &[Step]) -> (Vec<(usize, Option<u64>)>, Option<u64>) {
    let mut up = false;
    let datagram = |&(at, n): &Step| {
        let mut change = |_| {
            up = !up;
            neighbour(!up)
        };
        let changes: Vec<u8> = (0..n).flat_map(&mut change).collect();
        (at * MS, if n == 0 { Received::Idle } else { Received::Datagram(changes) })
    };
    let script = Script { steps: steps.iter().map(datagram).collect(), now: 0 };
    let mut listener = Listener::new(script, &["eth0".to_string()]).unwrap();
    let rows = steps.iter().map(|_| split(listener.next_events().unwrap())).collect();
    (rows, listener.flush().and_then(|gap| split(vec![gap]).1))
}

/// The number of changes, and the count of the `gap`, which is first, alone and has no other field.
fn split(events: Vec<RtnlEvent>) -> (usize, Option<u64>) {
    let lost = events.first().and_then(|e| e.lost);
    if lost.is_some() {
        assert_eq!(events[0], RtnlEvent { lost, ..RtnlEvent::new(RtnlChange::Gap, None) });
    }
    let changes = &events[usize::from(lost.is_some())..];
    assert!(changes.iter().all(|e| e.lost.is_none() && e.change != RtnlChange::Gap), "{events:?}");
    (changes.len(), lost)
}

#[test]
fn rate_table() {
    // (what, steps with (time in ms, changes, stored, count of the gap), count at the stop)
    type Row = (&'static str, &'static [(u64, u32, usize, Option<u64>)], Option<u64>);
    let rows: [Row; 6] = [
        ("a burst across the refill border", &[(1_000, 60, 60, None), (10_999, 5, 0, None), (11_000, 5, 1, None)], Some(9)),
        (
            "the border stays where the first change put it",
            &[(1_000, 60, 60, None), (25_900, 3, 2, None), (30_999, 1, 0, None), (31_000, 1, 1, None)],
            Some(2),
        ),
        ("a full bound starts its period at the change", &[(9_999, 60, 60, None), (10_001, 1, 0, None), (19_999, 1, 1, None)], Some(1)),
        (
            "no change after a loss: the count comes 60 s after the first lost one, one time",
            &[(1_000, 70, 60, None), (40_000, 9, 3, None), (60_999, 0, 0, None), (61_000, 0, 0, Some(16)), (200_000, 0, 0, None)],
            None,
        ),
        (
            "a loss after a gap waits its own 60 s",
            &[(1_000, 61, 60, None), (61_000, 8, 6, Some(1)), (120_999, 0, 0, None), (121_000, 0, 0, Some(2))],
            None,
        ),
        ("a long pause gives one burst and one gap", &[(1_000, 90, 60, None), (86_400_000, 90, 60, Some(30))], Some(30)),
    ];
    for (what, steps, at_stop) in rows {
        let input: Vec<Step> = steps.iter().map(|s| (s.0, s.1)).collect();
        let want: Vec<_> = steps.iter().map(|s| (s.2, s.3)).collect();
        assert_eq!(stored(&input), (want, at_stop), "{what}");
    }
}

#[test]
fn a_generated_sequence_stores_the_same_changes_as_before() {
    let (rows, at_stop) = stored(&generated(120));
    let passed: Vec<usize> = rows.iter().map(|r| r.0).collect();
    let gaps: Vec<(usize, u64)> = rows.iter().enumerate().filter_map(|(i, r)| Some((i, r.1?))).collect();
    let want = [
        0, 24, 5, 20, 0, 11, 4, 12, 0, 0, 0, 8, 6, 0, 0, 1, 7, 0, 20, 11, 1, 0, 21, 13, 0, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1, 0,
        0, 1, 22, 21, 13, 4, 0, 5, 0, 6, 1, 0, 0, 8, 0, 0, 0, 0, 3, 0, 0, 1, 0, 0, 0, 0, 3, 3, 20, 0, 2, 8, 10, 20, 6, 1, 4, 22, 0, 0, 0,
        3, 4, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 2, 0, 0, 0, 3, 0, 1, 0, 0, 8, 0, 1, 0, 0, 1, 0, 0, 1, 0, 1, 0, 0, 1, 0, 0, 0,
    ];
    assert_eq!(passed, want);
    assert_eq!(
        gaps,
        [
            (9, 3),
            (16, 22),
            (17, 2),
            (37, 151),
            (43, 56),
            (50, 34),
            (54, 22),
            (66, 98),
            (69, 25),
            (82, 18),
            (90, 49),
            (102, 125),
            (117, 161)
        ]
    );
    assert_eq!(at_stop, None);
}
