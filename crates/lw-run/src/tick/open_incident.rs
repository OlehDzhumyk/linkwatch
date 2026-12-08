//! The onset of the open incident for retention (ADR 0013 D2 rule 4): retention keeps the days of
//! an outage until its bundle is written.

use chrono::{DateTime, Utc};

/// The onset goes to retention until this long after the outage ends (ADR 0013 D2 rule 4): the
/// incident bundle closes and is written then (task 0427: close plus 60 s). Here, not in
/// `limits.rs`: that file is outside the files of task 0326.
const OPEN_INCIDENT_AFTER: chrono::TimeDelta = chrono::TimeDelta::seconds(60);

/// The onset that the store last got, and when the outage ended.
#[derive(Default)]
pub(super) struct OpenIncident {
    onset: Option<DateTime<Utc>>,
    ended: Option<DateTime<Utc>>,
}

impl OpenIncident {
    /// The onset to send after one tick, or `None` when it did not change. `failing`: the live
    /// verdict is an outage; `since`: the start of the outage ([`super::VerdictTrack::outage_since`]).
    fn step(&mut self, failing: bool, since: DateTime<Utc>, at: DateTime<Utc>) -> Option<Option<DateTime<Utc>>> {
        let want = if failing {
            self.ended = None;
            // A new outage within the delay keeps the first onset: its days stay protected.
            Some(self.onset.map_or(since, |o| o.min(since)))
        } else {
            let ended = *self.ended.get_or_insert(at);
            self.onset.filter(|_| at - ended < OPEN_INCIDENT_AFTER)
        };
        if want == self.onset {
            return None;
        }
        self.onset = want;
        if want.is_none() {
            self.ended = None;
        }
        Some(want)
    }

    /// One tick: sends a changed onset to the store.
    pub(super) fn note(&mut self, store: &lw_store::StoreHandle, failing: bool, since: DateTime<Utc>, at: DateTime<Utc>) {
        if let Some(onset) = self.step(failing, since, at) {
            store.set_open_incident(onset);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t(s: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap() + chrono::TimeDelta::seconds(s)
    }

    #[test]
    fn the_onset_is_sent_while_the_outage_lasts_and_cleared_60_s_after_its_end() {
        let mut o = OpenIncident::default();
        assert_eq!(o.step(false, t(0), t(0)), None, "no outage: nothing to send");
        assert_eq!(o.step(true, t(5), t(10)), Some(Some(t(5))));
        assert_eq!(o.step(true, t(5), t(11)), None, "sent once");
        assert_eq!(o.step(false, t(5), t(20)), None, "the bundle is not written yet");
        assert_eq!(o.step(false, t(5), t(79)), None);
        assert_eq!(o.step(false, t(5), t(80)), Some(None), "cleared 60 s after the end");
        assert_eq!(o.step(false, t(5), t(81)), None);
    }

    #[test]
    fn a_new_outage_within_the_delay_keeps_the_first_onset() {
        let mut o = OpenIncident::default();
        o.step(true, t(0), t(0));
        o.step(false, t(0), t(30));
        assert_eq!(o.step(true, t(50), t(50)), None, "the first onset stays");
        assert_eq!(o.step(false, t(50), t(60)), None);
        assert_eq!(o.step(false, t(50), t(119)), None, "the delay starts again at the new end");
        assert_eq!(o.step(false, t(50), t(120)), Some(None));
    }
}
