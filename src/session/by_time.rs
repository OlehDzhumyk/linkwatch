//! Samples and events in one stream, in time order, for [`super::load`].
//!
//! A consumer that streams (`analyze::reclassify`, and the analyzer for the ISP hop rule) must
//! see the note of a new hop address (`analyze::hop::change_note`) no later than the samples
//! after it: the live loop forgot the old hop at that moment. The store writes samples and events
//! to their own files, so the loader merges them by time. At the same time the event comes first.

use crate::model::{Envelope, Record};
use chrono::{DateTime, Utc};
use std::iter::Peekable;

/// The time at which an envelope counts: the sample time for a sample, else the envelope time.
fn at(e: &Envelope) -> DateTime<Utc> {
    match &e.rec {
        Record::Sample(s) => s.t.unwrap_or(e.ts),
        _ => e.ts,
    }
}

/// The envelopes of `samples` and `events`, each in its own file order, merged by time.
pub(super) struct ByTime<S: Iterator<Item = Envelope>, E: Iterator<Item = Envelope>> {
    samples: Peekable<S>,
    events: Peekable<E>,
}

impl<S: Iterator<Item = Envelope>, E: Iterator<Item = Envelope>> ByTime<S, E> {
    pub(super) fn new(samples: S, events: E) -> Self {
        Self { samples: samples.peekable(), events: events.peekable() }
    }
}

impl<S: Iterator<Item = Envelope>, E: Iterator<Item = Envelope>> Iterator for ByTime<S, E> {
    type Item = Envelope;

    fn next(&mut self) -> Option<Envelope> {
        let event_first = match (self.samples.peek(), self.events.peek()) {
            (Some(s), Some(e)) => at(e) <= at(s),
            (Some(_), None) => false,
            (None, _) => true,
        };
        if event_first { self.events.next() } else { self.samples.next() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EventKind;

    fn note(sec: i64) -> Envelope {
        let ts = DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap();
        Envelope { v: 1, run: "r".into(), seq: 0, ts, mono_ns: 0, rec: Record::Event(EventKind::Note { text: format!("e{sec}") }) }
    }

    fn sample(sec: i64, written: i64) -> Envelope {
        let mut e = note(written);
        let s = crate::model::Sample {
            iface: format!("s{sec}"),
            role: crate::model::IfaceRole::Ethernet,
            link: Default::default(),
            gw: None,
            isp: None,
            net: Default::default(),
            tcp: None,
            dns: None,
            rx_delta: 0,
            tx_delta: 0,
            state: crate::model::PathState::Ok,
            speedtest_active: false,
            scan_active: false,
            overrun: false,
            t: Some(DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap()),
            freq_mhz: None,
            pkt_delta: None,
        };
        e.rec = Record::Sample(s);
        e
    }

    fn name(e: &Envelope) -> String {
        match &e.rec {
            Record::Sample(s) => s.iface.clone(),
            Record::Event(EventKind::Note { text }) => text.clone(),
            _ => unreachable!(),
        }
    }

    #[test]
    fn samples_and_events_come_in_time_order_with_the_event_first_at_the_same_time() {
        // The sample time counts, not the time the store wrote the sample.
        let samples = vec![sample(0, 0), sample(1, 5), sample(2, 2), sample(3, 3)];
        let events = vec![note(1), note(2), note(9)];
        let order: Vec<String> = ByTime::new(samples.into_iter(), events.into_iter()).map(|e| name(&e)).collect();
        assert_eq!(order, ["s0", "e1", "s1", "e2", "s2", "s3", "e9"]);
    }

    #[test]
    fn each_stream_keeps_its_file_order() {
        // A clock step back in the samples: they are not sorted, only merged.
        let samples = vec![sample(5, 5), sample(1, 6)];
        let order: Vec<String> = ByTime::new(samples.into_iter(), vec![note(3)].into_iter()).map(|e| name(&e)).collect();
        assert_eq!(order, ["e3", "s5", "s1"]);
    }
}
