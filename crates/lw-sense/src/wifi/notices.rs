//! The rate bound of the notices about the radio link (task 0649). A driver in a weak place can send a notice
//! each second for days; the session keeps the first ones, some of the others and the count of the rest.

use crate::budget::{Bound, Budget};
use crate::model::{RadioNotice, RadioNoticeEvent};
use std::collections::BTreeMap;

pub mod limits {
    /// Notices of one path and kind that can be stored at once: a link that fails gives some of them in a row,
    /// and their seconds show the course of the fault.
    pub const BURST: u32 = 10;
    /// One more notice can be stored each period: at most 6 in a minute after the burst, 8,640 in a day.
    pub const REFILL_NS: u64 = 10_000_000_000;
    /// Longest wait before the count of the notices over the bound is stored.
    pub const GAP_REPORT_NS: u64 = 60_000_000_000;
}

const BOUND: Bound = Bound { burst: limits::BURST, refill_ns: limits::REFILL_NS, report_ns: limits::GAP_REPORT_NS };

/// The bound of one listener: one budget for each path and kind, so a flood of one hides no other one.
#[derive(Debug, Default)]
pub struct NoticeBound(BTreeMap<(Option<String>, RadioNotice), Budget>);

impl NoticeBound {
    /// The event, when it can be stored at `now_ns` (`CLOCK_MONOTONIC`). A refused one is counted.
    pub fn admit(&mut self, ev: RadioNoticeEvent, now_ns: u64) -> Option<RadioNoticeEvent> {
        let budget = self.0.entry((ev.iface.clone(), ev.notice)).or_insert_with(|| Budget::new(BOUND));
        budget.admit(now_ns).then_some(ev)
    }

    /// The counts of the refused notices that are due. Ask also when no notice comes.
    pub fn due(&mut self, now_ns: u64) -> Vec<RadioNoticeEvent> {
        self.gaps(|b| b.due(now_ns))
    }

    /// All counts that no event has yet (at the end of the listener).
    pub fn flush(&mut self) -> Vec<RadioNoticeEvent> {
        self.gaps(Budget::flush)
    }

    fn gaps(&mut self, mut count: impl FnMut(&mut Budget) -> Option<u64>) -> Vec<RadioNoticeEvent> {
        let gap = |((iface, notice), budget): (&(Option<String>, RadioNotice), &mut Budget)| {
            let lost = count(budget)?;
            Some(RadioNoticeEvent { of: Some(*notice), lost: Some(lost), ..RadioNoticeEvent::new(RadioNotice::Gap, iface.as_deref()) })
        };
        self.0.iter_mut().filter_map(gap).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000_000;

    fn gap(iface: Option<&str>, of: RadioNotice, lost: u64) -> RadioNoticeEvent {
        RadioNoticeEvent { of: Some(of), lost: Some(lost), ..RadioNoticeEvent::new(RadioNotice::Gap, iface) }
    }

    /// H1: a notice each 100 ms for 10 minutes on one path.
    #[test]
    fn a_burst_is_bounded_and_its_count_is_stored() {
        let mut b = NoticeBound::default();
        let beacon = || RadioNoticeEvent::new(RadioNotice::BeaconLoss, Some("wlo1"));
        let (mut stored, mut counted) = (Vec::new(), 0);
        for i in 0..6_000 {
            let now = 1_000 * S + i * S / 10;
            counted += b.due(now).iter().map(|g| g.lost.unwrap()).sum::<u64>();
            stored.extend(b.admit(beacon(), now).map(|_| i));
        }
        assert_eq!(stored[..11], [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 100], "the burst, then one after 10 s");
        assert_eq!(stored.len(), 10 + 59);
        assert!(counted > 0, "the count comes in the burst too, not only at the end");
        let last = b.flush();
        assert_eq!(last, [gap(Some("wlo1"), RadioNotice::BeaconLoss, 6_000 - 69 - counted)], "no notice is lost without a count");
        assert_eq!(b.flush(), []);
    }

    /// H4: a flood on one path, or of one kind, takes no place of another one.
    #[test]
    fn each_path_and_kind_has_its_own_bound() {
        let mut b = NoticeBound::default();
        for _ in 0..13 {
            b.admit(RadioNoticeEvent::new(RadioNotice::BeaconLoss, Some("wlo1")), S);
        }
        for (notice, iface) in [(RadioNotice::PacketLoss, Some("wlo1")), (RadioNotice::BeaconLoss, Some("wlx9")), (RadioNotice::Gap, None)]
        {
            let ev = RadioNoticeEvent::new(notice, iface);
            assert_eq!(b.admit(ev.clone(), S), Some(ev));
        }
        assert_eq!(b.due(60 * S), []);
        assert_eq!(b.due(61 * S), [gap(Some("wlo1"), RadioNotice::BeaconLoss, 3)]);
        // A listener that overruns again and again: marks over the bound are a count too.
        for _ in 0..11 {
            b.admit(RadioNoticeEvent::new(RadioNotice::Gap, None), 61 * S);
        }
        assert_eq!(b.flush(), [gap(None, RadioNotice::Gap, 1)]);
    }
}
