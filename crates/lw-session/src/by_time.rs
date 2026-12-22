//! Samples and events in one stream, for [`super::load`], in the order of the one ordering rule
//! (`analyze::hop::event_first`). The store writes samples and events to their own files.

use crate::analyze::hop::event_first;
use crate::model::Envelope;
use std::iter::Peekable;

/// The envelopes of `samples` and `events`, each in its own file order, merged by [`event_first`].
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
        let take_event = match (self.samples.peek(), self.events.peek()) {
            (Some(s), Some(e)) => event_first(e, s),
            (Some(_), None) => false,
            (None, _) => true,
        };
        if take_event { self.events.next() } else { self.samples.next() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EventKind, Record};
    use chrono::DateTime;

    fn note(sec: i64) -> Envelope {
        let ts = DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap();
        Envelope { v: 1, run: "r".into(), seq: 0, ts, mono_ns: 0, rec: Record::Event(EventKind::Note { text: format!("e{sec}") }) }
    }

    fn sample(sec: i64, written: i64) -> Envelope {
        let mut e = note(written);
        let s = crate::model::Sample {
            v6: Default::default(),
            iface: format!("s{sec}"),
            role: crate::model::IfaceRole::Ethernet,
            link: Default::default(),
            gw: None,
            isp: None,
            net: Default::default(),
            tcp: None,
            dns: None,
            rx_delta: Some(0),
            tx_delta: Some(0),
            state: crate::model::PathState::Ok,
            speedtest_active: false,
            scan_active: false,
            scan_external: None,
            overrun: false,
            t: Some(DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap()),
            freq_mhz: None,
            dns_class: None,
            dns_answer: None,
            dns_used: None,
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
