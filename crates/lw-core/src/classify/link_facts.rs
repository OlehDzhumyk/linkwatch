//! What one tick says about the link of its path, also when nobody read the link (`Sample::link` is
//! `None`; docs/design/platform-signals.md 5.1). An unread link is not "no link": only an answer
//! from the internet says something about it. Each reader asks here, so no reader guesses.

use super::takes_part_in_verdict;
use crate::model::{IfaceRole, Sample};
use chrono::{DateTime, Utc};

/// An internet target answered in the tick `s` (ICMP or TCP).
pub fn internet_answered(s: &Sample) -> bool {
    s.net.ok > 0 || s.tcp.as_ref().is_some_and(|t| t.ok > 0)
}

/// Nobody read the link and the internet probes failed: the tick does not say if the path or its
/// link is down. No outage, no good time, and the path is no witness for another one.
pub fn is_blind(s: &Sample) -> bool {
    let probed = s.net.of > 0 || s.tcp.as_ref().is_some_and(|t| t.of > 0);
    s.link.is_none() && probed && !internet_answered(s)
}

/// Whether the path had carrier in the tick `s`. `None`: not known. An answer from the internet came
/// through the link, so then an unread link had carrier.
pub fn carrier_of(s: &Sample) -> Option<bool> {
    match &s.link {
        Some(l) => Some(l.carrier),
        None => internet_answered(s).then_some(true),
    }
}

/// Whether one path takes part in the live verdict ([`takes_part_in_verdict`]), tick by tick.
#[derive(Debug, Clone, Copy, Default)]
pub struct VerdictMember {
    /// The last time the path had carrier in this run; `None`: never.
    last_carrier: Option<DateTime<Utc>>,
    takes_part: bool,
}

impl VerdictMember {
    /// Takes the [`carrier_of`] the tick at `at` and returns whether the path takes part. A tick that
    /// does not know the carrier changes nothing: a cable that was out stays out, a path with link
    /// stays in, and a path that never had link takes no part.
    pub fn note(&mut self, role: IfaceRole, carrier: Option<bool>, at: DateTime<Utc>) -> bool {
        if let Some(carrier) = carrier {
            if carrier {
                self.last_carrier = Some(at);
            }
            self.takes_part = takes_part_in_verdict(role, carrier, self.last_carrier, at);
        }
        self.takes_part
    }

    /// The path takes part, by the last tick noted.
    pub fn takes_part(&self) -> bool {
        self.takes_part
    }
}
