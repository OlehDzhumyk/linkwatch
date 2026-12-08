//! The rate bound of the stored events: `BURST` at once, then one each `REFILL_NS`. What is over
//! the bound is counted, never lost in silence.

use super::limits::{BURST, GAP_REPORT_NS, REFILL_NS};
use crate::model::{RtnlChange, RtnlEvent};

#[derive(Debug)]
pub(super) struct Budget {
    tokens: u32,
    refilled_ns: u64,
    dropped: u64,
    /// Time of the first drop that no `gap` has counted yet.
    dropped_since_ns: u64,
}

impl Default for Budget {
    fn default() -> Self {
        Self { tokens: BURST, refilled_ns: 0, dropped: 0, dropped_since_ns: 0 }
    }
}

impl Budget {
    /// The events to store from `found`, with the count of earlier drops when it is due.
    pub(super) fn admit(&mut self, now_ns: u64, found: Vec<RtnlEvent>) -> Vec<RtnlEvent> {
        self.refill(now_ns);
        let mut out = Vec::new();
        if now_ns.saturating_sub(self.dropped_since_ns) >= GAP_REPORT_NS {
            out.extend(self.flush());
        }
        for event in found {
            if self.tokens > 0 {
                self.tokens -= 1;
                out.push(event);
            } else {
                if self.dropped == 0 {
                    self.dropped_since_ns = now_ns;
                }
                self.dropped += 1;
            }
        }
        out
    }

    pub(super) fn flush(&mut self) -> Option<RtnlEvent> {
        let lost = std::mem::take(&mut self.dropped);
        (lost > 0).then(|| RtnlEvent { lost: Some(lost), ..RtnlEvent::new(RtnlChange::Gap, None) })
    }

    fn refill(&mut self, now_ns: u64) {
        let periods = now_ns.saturating_sub(self.refilled_ns) / REFILL_NS;
        let add = u32::try_from(periods).unwrap_or(u32::MAX);
        self.tokens = self.tokens.saturating_add(add).min(BURST);
        // A full bucket earns nothing: the next period starts now.
        self.refilled_ns = if self.tokens == BURST { now_ns } else { self.refilled_ns + periods * REFILL_NS };
    }
}
