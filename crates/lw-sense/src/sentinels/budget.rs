//! The rate bound of the stored events: a burst at once, then one each `REFILL_NS`. What is over
//! the bound is counted, never lost in silence.

use super::limits::{GAP_REPORT_NS, REFILL_NS};
use crate::model::{UeventAction, UeventEvent};

#[derive(Debug)]
pub(super) struct Budget {
    burst: u32,
    tokens: u32,
    refilled_ns: u64,
    dropped: u64,
    /// Time of the first drop that no `gap` has counted yet.
    dropped_since_ns: u64,
}

impl Budget {
    pub(super) fn new(burst: u32) -> Self {
        Self { burst, tokens: burst, refilled_ns: 0, dropped: 0, dropped_since_ns: 0 }
    }

    /// Whether one event can be stored now. A refused event is counted.
    pub(super) fn admit(&mut self, now_ns: u64) -> bool {
        self.refill(now_ns);
        if self.tokens > 0 {
            self.tokens -= 1;
            return true;
        }
        if self.dropped == 0 {
            self.dropped_since_ns = now_ns;
        }
        self.dropped += 1;
        false
    }

    /// The count of the refused events, when it is due.
    pub(super) fn due(&mut self, now_ns: u64) -> Option<UeventEvent> {
        (now_ns.saturating_sub(self.dropped_since_ns) >= GAP_REPORT_NS).then(|| self.flush()).flatten()
    }

    /// The count of the refused events that no `gap` has counted yet.
    pub(super) fn flush(&mut self) -> Option<UeventEvent> {
        let lost = std::mem::take(&mut self.dropped);
        (lost > 0).then(|| UeventEvent { lost: Some(lost), ..UeventEvent::new(UeventAction::Gap, None, None) })
    }

    fn refill(&mut self, now_ns: u64) {
        let periods = now_ns.saturating_sub(self.refilled_ns) / REFILL_NS;
        let add = u32::try_from(periods).unwrap_or(u32::MAX);
        self.tokens = self.tokens.saturating_add(add).min(self.burst);
        // A full bucket earns nothing: the next period starts now.
        self.refilled_ns = if self.tokens == self.burst { now_ns } else { self.refilled_ns + periods * REFILL_NS };
    }
}
