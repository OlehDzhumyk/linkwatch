//! When the ISP hop was known: the one per-run rule (ADR 0009) for recorded sessions, and the one
//! ordering rule that it needs.
//!
//! The hop is known in a run (`Envelope::run`) from its first answer to echo, and stays known for
//! the rest of the run, also while it fails (a long outage of the line is still the line). Two
//! things end it: a new run, and a new hop address from discovery. The live loop writes the
//! note [`change_note`] when discovery changes the address and then resets its memory
//! (`run/tick/hop.rs`); the answers of the old hop say nothing about the new one.
//!
//! [`HopKnown`] keeps what the live `IspHop` keeps: per run, whether the hop answered since the
//! last note. An answer or a note counts for the samples pushed after it, not by time, as in the
//! live loop. So `--reclassify` (`analyze::reclassify`) and the analyzer (for each bad tick,
//! stage `episodes`) ask it while the samples stream in, and the streams must come in the order
//! of [`event_first`].
//!
//! The ordering rule: the store writes samples and events to their own files, and a reader that
//! merges them puts an event before a sample when [`event_first`] says so. In one run the write
//! order counts (`mono_ns`, which a step of the wall clock does not move): a note written after a
//! sample comes after it, also when the clock stepped back between them. Else the time counts
//! ([`Envelope::sample_time`]); at the same time the event comes first. Every reader of a
//! session uses this rule: `session::by_time` for a full load, and `session::LiveSession` for
//! the new lines of each refresh.
//!
//! Limits: the note gets its time when the store writes it, not at the moment discovery changed
//! the live memory. A tick that starts between the two counts the wrong hop here. A reader that
//! leaves out the oldest lines (the web line cap) first passes them to [`HopKnown::seed`]. A live
//! reader can take a note one refresh late when the writer puts it on disk during the refresh
//! (`session::live`, `Merge`).

use crate::model::{Envelope, EventKind, Record};
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::net::Ipv4Addr;

const NOTE_PREFIX: &str = "isp hop ";

/// The text of the note that the live loop writes when discovery finds the hop address `hop`
/// (`prev`: the address before).
pub fn change_note(hop: Ipv4Addr, prev: Option<Ipv4Addr>) -> String {
    format!("{NOTE_PREFIX}{hop} (was {prev:?})")
}

/// Whether `text` is a note [`change_note`]: the only note that changes what [`HopKnown`] holds.
pub fn is_change_note(text: &str) -> bool {
    text.starts_with(NOTE_PREFIX)
}

/// The ordering rule of the module doc: the envelope `event` of the event stream comes before
/// the envelope `sample` of the sample stream.
pub fn event_first(event: &Envelope, sample: &Envelope) -> bool {
    OrderKey::of(event).first(&OrderKey::of(sample))
}

/// What the ordering rule reads of a line. A reader that parses only a few fields of a line
/// builds it without an [`Envelope`].
pub struct OrderKey<'a> {
    pub run: &'a str,
    pub mono_ns: u64,
    /// [`Envelope::sample_time`].
    pub at: DateTime<Utc>,
}

impl<'a> OrderKey<'a> {
    pub fn of(e: &'a Envelope) -> Self {
        Self { run: &e.run, mono_ns: e.mono_ns, at: e.sample_time() }
    }

    /// [`event_first`], with `self` as the event.
    pub fn first(&self, sample: &OrderKey<'_>) -> bool {
        if self.run == sample.run && self.mono_ns > 0 && sample.mono_ns > 0 { self.mono_ns <= sample.mono_ns } else { self.at <= sample.at }
    }
}

/// When the ISP hop was known, run by run: one flag per run.
#[derive(Default, Clone)]
pub(in crate::analyze) struct HopKnown {
    /// Per run: the hop answered since the start of the run or the last note [`change_note`].
    seen: HashMap<String, bool>,
    /// The notes up to the first sample after [`HopKnown::seed`] were in the seed already.
    seeded: bool,
    /// The hop answered at least once in the session, in any run.
    ever: bool,
}

impl HopKnown {
    /// Takes one envelope of any stream: a sample (did the hop answer?) or the note
    /// [`change_note`]. Call it in the order of [`event_first`].
    pub(in crate::analyze) fn push(&mut self, e: &Envelope) {
        match &e.rec {
            Record::Sample(s) => {
                self.seeded = false;
                let answered = s.isp.as_ref().is_some_and(|i| i.ok);
                self.ever |= answered;
                match self.seen.get_mut(&e.run) {
                    Some(seen) => *seen |= answered,
                    None => {
                        self.seen.insert(e.run.clone(), answered);
                    }
                }
            }
            Record::Event(EventKind::Note { text }) if is_change_note(text) && !self.seeded => {
                self.seen.insert(e.run.clone(), false);
            }
            _ => {}
        }
    }

    /// Takes one envelope that a reader left out (the line cap), or a note that the cap may
    /// have left out, in the order of [`event_first`]: a note comes before the first sample it
    /// precedes, also between two kept samples. A note that the reader then gives again at the
    /// same place does not count twice.
    pub(in crate::analyze) fn seed(&mut self, e: &Envelope) {
        self.seeded = false;
        self.push(e);
        self.seeded = true;
    }

    /// The hop answered at least once in the session (task 0201: else no tick could separate
    /// the line from the internet beyond it).
    pub(in crate::analyze) fn ever(&self) -> bool {
        self.ever
    }

    /// The hop was known in run `run` for the sample pushed last.
    pub(in crate::analyze) fn at(&self, run: &str) -> bool {
        self.seen.get(run).copied().unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Sample};

    fn sample(run: &str, sec: i64, isp_ok: Option<bool>) -> Envelope {
        let s = Sample {
            iface: "eth0".into(),
            role: IfaceRole::Ethernet,
            link: LinkState { present: true, up: true, carrier: true, ..Default::default() },
            gw: None,
            isp: isp_ok.map(|ok| if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") }),
            net: MultiResult { ok: 0, of: 3, rtt_ms: None },
            tcp: None,
            dns: None,
            rx_delta: 0,
            tx_delta: 0,
            state: PathState::Ok,
            speedtest_active: false,
            scan_active: false,
            overrun: false,
            t: Some(DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap()),
            freq_mhz: None,
            pkt_delta: None,
        };
        let ts = DateTime::from_timestamp(1_800_000_000 + sec, 0).unwrap();
        Envelope { v: 1, run: run.into(), seq: 0, ts, mono_ns: 0, rec: Record::Sample(s) }
    }

    fn note(run: &str, sec: i64) -> Envelope {
        let text = change_note(Ipv4Addr::new(198, 51, 100, 9), Some(Ipv4Addr::new(198, 51, 100, 1)));
        let mut e = sample(run, sec, None);
        e.rec = Record::Event(EventKind::Note { text });
        e
    }

    fn with_mono(mut e: Envelope, mono_s: u64) -> Envelope {
        e.mono_ns = mono_s * 1_000_000_000;
        e
    }

    fn sec(e: &Envelope) -> i64 {
        e.sample_time().timestamp() - 1_800_000_000
    }

    /// Pushes `envs` in order; the seconds of the samples of run `run` for which the hop was known.
    fn known(h: &mut HopKnown, envs: &[Envelope], run: &str) -> Vec<i64> {
        let mut out = vec![];
        for e in envs {
            h.push(e);
            if matches!(e.rec, Record::Sample(_)) && e.run == run && h.at(run) {
                out.push(sec(e));
            }
        }
        out
    }

    #[test]
    fn the_hop_is_known_from_its_first_answer_to_the_end_of_that_run() {
        let envs: Vec<Envelope> =
            [("r1", 0, false), ("r1", 10, true), ("r1", 20, false), ("r1", 30, false), ("r2", 40, false), ("r3", 50, true)]
                .into_iter()
                .map(|(run, sec, ok)| sample(run, sec, Some(ok)))
                .collect();
        let mut h = HopKnown::default();
        assert_eq!(known(&mut h, &envs, "r1"), [10, 20, 30], "also while it fails");
        assert!(!h.at("r2"), "a new run starts without it");
        assert!(h.at("r3"));
        assert!(!h.at("r9"), "an unknown run");
    }

    #[test]
    fn a_new_hop_address_is_not_known_until_it_answers() {
        // Hop A answers at 0..=50; discovery sets B at 55; B answers first at 80.
        let mut envs = vec![];
        for sec in (0..=100).step_by(10) {
            if sec == 60 {
                envs.push(note("r1", 55));
            }
            envs.push(sample("r1", sec, Some(sec <= 50 || sec >= 80)));
        }
        assert_eq!(known(&mut HopKnown::default(), &envs, "r1"), [0, 10, 20, 30, 40, 50, 80, 90, 100]);
    }

    #[test]
    fn an_answer_on_one_interface_counts_from_its_sample_on() {
        // Two interfaces per tick: the first fails, the second answers (as the live loop).
        let envs = [sample("r1", 0, Some(false)), sample("r1", 0, Some(true)), sample("r1", 10, Some(false))];
        let mut h = HopKnown::default();
        h.push(&envs[0]);
        assert!(!h.at("r1"));
        h.push(&envs[1]);
        h.push(&envs[2]);
        assert!(h.at("r1"));
    }

    #[test]
    fn two_runs_that_overlap_in_time_keep_their_own_answer() {
        // After a clock step back, run r2 covers the same time as r1. Its hop never answered.
        let mut envs: Vec<Envelope> = (0..=100).step_by(10).map(|s| sample("r1", s, Some(true))).collect();
        envs.extend((30..=60).step_by(10).map(|s| sample("r2", s, Some(false))));
        let mut h = HopKnown::default();
        assert_eq!(known(&mut h, &envs, "r1").len(), 11);
        assert!(!h.at("r2"));
        assert!(h.at("r1"));
    }

    #[test]
    fn the_write_order_counts_in_a_run_and_the_time_elsewhere() {
        let early = with_mono(sample("r1", 100, None), 100);
        let late_note = with_mono(note("r1", 50), 150);
        assert!(!event_first(&late_note, &early), "written after the sample, though the clock stepped back");
        assert!(event_first(&with_mono(note("r1", 200), 99), &early), "written before it");
        assert!(event_first(&with_mono(note("r2", 50), 150), &early), "another run: the time counts");
        assert!(event_first(&note("r1", 50), &sample("r1", 100, None)), "no write order: the time counts");
        assert!(event_first(&note("r1", 100), &sample("r1", 100, None)), "the same time: the event first");
        assert!(!event_first(&note("r1", 101), &sample("r1", 100, None)));
    }

    #[test]
    fn a_seeded_note_does_not_count_twice() {
        // The cap left out 0..=20: the hop answered at 0, a note at 5, the new hop at 20. The
        // reader then gives the note at 5 again before the first sample it keeps.
        let mut h = HopKnown::default();
        for e in [sample("r1", 0, Some(true)), note("r1", 5), sample("r1", 10, Some(false)), sample("r1", 20, Some(true))] {
            h.seed(&e);
        }
        let kept = [note("r1", 5), sample("r1", 30, Some(false)), note("r1", 35), sample("r1", 40, Some(false))];
        assert_eq!(known(&mut h, &kept, "r1"), [30], "a note after the first kept sample counts");
    }
}
