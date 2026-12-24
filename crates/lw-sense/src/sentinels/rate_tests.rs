//! The two rate bounds as the listener shows them: which events are stored at which time, and when
//! the count of the others comes. The rows were recorded before task 0752 and stay equal.

use super::*;
use crate::model::{EventKind, UeventAction, UeventEvent};
use crate::rtnl_events::{Received, rate_tests::generated};
use std::collections::VecDeque;

const MS: u64 = 1_000_000;

/// Events at one time: the time in ms, those of the monitored interface, the others.
type Step = (u64, u32, u32);

struct Script {
    steps: VecDeque<(u64, Received)>,
    now: u64,
}

impl Source for Script {
    fn receive(&mut self) -> anyhow::Result<Received> {
        let (at, received) = self.steps.pop_front().unwrap();
        self.now = at;
        Ok(received)
    }
    fn now_ns(&self) -> u64 {
        self.now
    }
}

fn add(subsystem: &str, field: &str) -> Received {
    Received::Datagram(format!("add@/devices/x\0ACTION=add\0DEVPATH=/devices/x\0SUBSYSTEM={subsystem}\0{field}\0").into_bytes())
}

/// The receives of one step. Each fifth of the other events is a lost kernel message, which has the
/// same bound.
fn receives(&(at, monitored, others): &Step) -> Vec<(u64, Received)> {
    let other = |i| if i % 5 == 4 { Received::Overrun } else { add("usb", "PRODUCT=1234/5678/100") };
    let mut all: Vec<Received> = (0..monitored).map(|_| add("net", "INTERFACE=wlo1")).chain((0..others).map(other)).collect();
    if all.is_empty() {
        all.push(Received::Idle);
    }
    all.into_iter().map(|r| (at * MS, r)).collect()
}

/// What one step stored: monitored events, other events, the counts of its gaps.
type Stored = (usize, usize, Vec<u64>);

fn count(events: Vec<EventKind>) -> Stored {
    let mut out = Stored::default();
    for event in events {
        let EventKind::Uevent(event) = event else { panic!("{event:?}") };
        match event.lost {
            Some(lost) => {
                assert_eq!(event, UeventEvent { lost: Some(lost), ..UeventEvent::new(UeventAction::Gap, None, None) });
                out.2.push(lost);
            }
            None if event.iface.is_some() => out.0 += 1,
            None => out.1 += 1,
        }
    }
    out
}

/// What each step stored, then the counts at the stop.
fn stored(steps: &[Step]) -> (Vec<Stored>, Vec<u64>) {
    let steps: Vec<_> = steps.iter().map(receives).collect();
    let script = Script { steps: steps.iter().flatten().cloned().collect(), now: 0 };
    let mut listener = Listener::new(script, Path::new("/nonexistent"), &["wlo1".into()]);
    let rows = steps.iter().map(|s| count(s.iter().flat_map(|_| listener.next_events().unwrap()).collect())).collect();
    (rows, count(listener.flush()).2)
}

#[test]
fn rate_table() {
    // (what, steps with (time in ms, monitored, others, what is stored), counts at the stop)
    type Row = (&'static str, &'static [(u64, u32, u32, (usize, usize, &'static [u64]))], &'static [u64]);
    let rows: [Row; 6] = [
        (
            "a burst across the refill border",
            &[(1_000, 30, 60, (30, 60, &[])), (10_999, 5, 5, (0, 0, &[])), (11_000, 5, 5, (1, 1, &[]))],
            &[9, 9],
        ),
        (
            "the border stays where the first event put it",
            &[(1_000, 30, 60, (30, 60, &[])), (25_900, 3, 4, (2, 2, &[])), (30_999, 1, 1, (0, 0, &[])), (31_000, 1, 1, (1, 1, &[]))],
            &[2, 3],
        ),
        (
            "each bound has its own events and its own border",
            &[(1_000, 31, 0, (30, 0, &[])), (5_000, 0, 61, (0, 60, &[])), (11_000, 1, 1, (1, 0, &[])), (15_000, 1, 1, (0, 1, &[]))],
            &[2, 2],
        ),
        (
            "no event after a loss: each count comes 60 s after the first lost one, one time",
            &[
                (1_000, 35, 0, (30, 0, &[])),
                (2_000, 0, 67, (0, 60, &[])),
                (60_999, 0, 0, (0, 0, &[])),
                (61_000, 0, 0, (0, 0, &[5])),
                (62_000, 0, 0, (0, 0, &[7])),
                (200_000, 0, 0, (0, 0, &[])),
            ],
            &[],
        ),
        (
            "a loss after a gap waits its own 60 s",
            &[(1_000, 31, 0, (30, 0, &[])), (61_000, 8, 0, (6, 0, &[1])), (120_999, 0, 0, (0, 0, &[])), (121_000, 0, 0, (0, 0, &[2]))],
            &[],
        ),
        (
            "a long pause gives one burst and one gap of each bound",
            &[(1_000, 40, 90, (30, 60, &[])), (86_400_000, 40, 90, (30, 60, &[10, 30]))],
            &[10, 30],
        ),
    ];
    for (what, steps, at_stop) in rows {
        let input: Vec<Step> = steps.iter().map(|s| (s.0, s.1, s.2)).collect();
        let want: Vec<Stored> = steps.iter().map(|s| (s.3.0, s.3.1, s.3.2.to_vec())).collect();
        assert_eq!(stored(&input), (want, at_stop.to_vec()), "{what}");
    }
}

#[test]
fn a_generated_sequence_stores_the_same_events_as_before() {
    // A third of the events is of the monitored interface.
    let steps: Vec<Step> = generated(120).into_iter().map(|(at, n)| (at, n / 3, n - n / 3)).collect();
    let (rows, at_stop) = stored(&steps);
    let (monitored, others): (Vec<usize>, Vec<usize>) = rows.iter().map(|r| (r.0, r.1)).unzip();
    let gaps: Vec<(usize, Vec<u64>)> = rows.into_iter().enumerate().filter(|(_, r)| !r.2.is_empty()).map(|(i, r)| (i, r.2)).collect();
    assert_eq!(
        monitored,
        [
            0, 8, 1, 6, 0, 3, 1, 5, 0, 0, 0, 2, 6, 1, 0, 2, 3, 0, 6, 3, 0, 0, 7, 7, 0, 5, 4, 6, 2, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0,
            1, 7, 7, 4, 7, 3, 3, 0, 2, 2, 4, 0, 6, 0, 1, 4, 0, 3, 0, 0, 1, 0, 0, 0, 0, 3, 2, 6, 0, 0, 2, 3, 6, 2, 0, 1, 7, 2, 4, 0, 1, 5,
            3, 6, 0, 2, 0, 0, 7, 5, 0, 0, 3, 0, 1, 0, 3, 0, 0, 0, 0, 7, 0, 2, 1, 0, 0, 1, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0
        ]
    );
    assert_eq!(
        others,
        [
            0, 16, 4, 14, 0, 8, 3, 10, 0, 0, 0, 6, 12, 4, 0, 4, 6, 0, 14, 8, 1, 0, 14, 16, 0, 11, 5, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1,
            0, 0, 1, 15, 14, 9, 15, 7, 5, 0, 6, 1, 0, 0, 8, 0, 0, 0, 0, 3, 0, 0, 1, 0, 0, 0, 0, 3, 3, 14, 0, 2, 6, 7, 14, 4, 1, 3, 15, 4,
            8, 0, 2, 11, 3, 0, 0, 0, 0, 0, 8, 0, 0, 0, 2, 0, 0, 0, 3, 0, 1, 0, 0, 8, 0, 1, 0, 0, 1, 0, 0, 1, 0, 1, 0, 0, 1, 0, 0, 0
        ]
    );
    assert_eq!(
        gaps,
        [
            (43, vec![43, 120]),
            (50, vec![3]),
            (54, vec![14]),
            (66, vec![63]),
            (67, vec![20]),
            (69, vec![5, 15]),
            (90, vec![23]),
            (102, vec![26, 80]),
            (117, vec![41, 107])
        ]
    );
    assert_eq!(at_stop, Vec::<u64>::new());
}
