//! The onset of the open incident for retention (ADR 0013 D2 rule 4): retention keeps the days of
//! an outage until its bundle is written. At the clear it sends the `outage` bundle trigger first
//! (ADR 0018 D2 rule 1, [`crate::bundle_task`]).

use super::limits::OPEN_INCIDENT_AFTER;
use crate::bundle_task::{self, BundleTask, RunFacts};
use crate::model::LiveVerdict;
use chrono::{DateTime, Utc};
use lw_store::evidence::Trigger;

/// The onset that the store last got, and when the outage ended.
#[derive(Default)]
pub(super) struct OpenIncident {
    onset: Option<DateTime<Utc>>,
    ended: Option<DateTime<Utc>>,
    /// The incident that the last step cleared: its onset and its end.
    closed: Option<(DateTime<Utc>, DateTime<Utc>)>,
    bundle: BundleTask,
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
        if want.is_none() {
            self.closed = self.onset.zip(self.ended);
        }
        self.onset = want;
        if want.is_none() {
            self.ended = None;
        }
        Some(want)
    }

    /// One tick: the changed onset to send, and the bundle trigger to send before it. `bad`: the
    /// interfaces with a bad state now, read only in a failing tick; `run`: read only at a clear.
    fn advance(
        &mut self,
        live: LiveVerdict,
        since: DateTime<Utc>,
        at: DateTime<Utc>,
        bad: impl FnOnce() -> Vec<String>,
        run: impl FnOnce() -> RunFacts,
    ) -> Option<(Option<DateTime<Utc>>, Option<Trigger>)> {
        if live.failing() {
            self.bundle.see(live, bad());
        } else if self.onset.is_some() {
            self.bundle.see(live, Vec::new());
        }
        let onset = self.step(live.failing(), since, at)?;
        let trigger = match (onset, self.closed.take()) {
            (None, Some((o, end))) => self.bundle.finish(o, end, &run()),
            _ => None,
        };
        Some((onset, trigger))
    }

    /// One tick: sends the bundle trigger, then the changed onset, to the store.
    pub(super) fn note(&mut self, ctx: &crate::Ctx, live: LiveVerdict, since: DateTime<Utc>, at: DateTime<Utc>) {
        let step = self.advance(live, since, at, || bundle_task::bad_paths(&ctx.live), || bundle_task::run_facts(&ctx.live));
        if let Some((onset, trigger)) = step {
            if let Some(t) = trigger {
                ctx.store.evidence(t);
            }
            ctx.store.set_open_incident(onset);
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

    use crate::model::Verdict;

    fn live(v: Verdict) -> LiveVerdict {
        LiveVerdict::new(v, false)
    }

    /// Feeds one outage per `(start, end)` (failing from start to end - 1), ticks to `until`, and
    /// gives the triggers with the tick at which each was sent and the onset sent with it.
    fn run(outages: &[(i64, i64)], until: i64) -> Vec<(i64, Option<DateTime<Utc>>, Trigger)> {
        let mut o = OpenIncident::default();
        let mut sent = Vec::new();
        for s in 0..=until {
            let open = outages.iter().find(|(a, b)| (*a..*b).contains(&s));
            let v = if open.is_some() { Verdict::WifiProblem } else { Verdict::AllOk };
            let since = t(open.map_or(0, |(a, _)| *a));
            if let Some((onset, Some(tr))) = o.advance(live(v), since, t(s), || vec!["wlo1".into()], RunFacts::default) {
                sent.push((s, onset, tr));
            }
        }
        sent
    }

    #[test]
    fn an_outage_of_5_s_sends_one_trigger_at_the_clear_and_one_of_4_s_none() {
        assert!(run(&[(10, 14)], 200).is_empty(), "4 s: no bundle");
        let sent = run(&[(10, 15)], 200);
        assert_eq!(sent.len(), 1);
        let (at, onset, tr) = &sent[0];
        assert_eq!((*at, *onset), (75, None), "sent at end + 60 s, with the clear of the onset");
        assert_eq!((tr.onset, tr.end, tr.paths.clone()), (t(10), t(15), vec!["wlo1".to_owned()]));
        assert_eq!(tr.live.as_ref().and_then(|l| l.verdict), Some(Verdict::WifiProblem));
        assert_eq!(tr.network_caused, None, "no readiness recorded: health unknown");
    }

    #[test]
    fn a_second_outage_within_60_s_makes_one_trigger_with_the_first_onset() {
        let sent = run(&[(10, 20), (50, 55)], 300);
        assert_eq!(sent.len(), 1);
        assert_eq!((sent[0].0, sent[0].2.onset, sent[0].2.end), (115, t(10), t(55)));
        let two = run(&[(10, 20), (90, 100)], 300);
        assert_eq!(two.iter().map(|(at, _, tr)| (*at, tr.onset)).collect::<Vec<_>>(), vec![(80, t(10)), (160, t(90))]);
    }
}
