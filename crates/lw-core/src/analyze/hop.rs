//! When the ISP hop was known: the one per-run rule (ADR 0009) for recorded sessions.
//!
//! The hop is known in a run (`Envelope::run`) from its first answer to echo, and stays known for
//! the rest of the run, also while it fails (a long outage of the line is still the line). Two
//! things end it: a new run, and a new hop address from discovery. The live loop writes the
//! note [`change_note`] when discovery changes the address and then resets its memory
//! (`run/tick/hop.rs`); the answers of the old hop say nothing about the new one.
//!
//! [`HopKnown`] takes every envelope ([`HopKnown::push`]) and answers per run and time
//! ([`HopKnown::at`]). `--reclassify` (`analyze::reclassify`) and the analyzer (for each bad
//! tick, stage `episodes`) ask it while the samples stream in, so a note must come no later than
//! the samples after it: the session loader merges samples and events by time
//! (`session::by_time`). A note that comes before earlier samples changes nothing for them.
//! The answer for a time does not depend on the order once every envelope is in.
//!
//! Limit: the note gets its time when the store writes it, not at the moment discovery changed
//! the live memory. A tick that starts between the two counts the wrong hop here.

use crate::model::{Envelope, EventKind, Record};
use chrono::{DateTime, Utc};
use std::net::Ipv4Addr;

const NOTE_PREFIX: &str = "isp hop ";

/// The text of the note that the live loop writes when discovery finds the hop address `hop`
/// (`prev`: the address before).
pub fn change_note(hop: Ipv4Addr, prev: Option<Ipv4Addr>) -> String {
    format!("{NOTE_PREFIX}{hop} (was {prev:?})")
}

fn is_change_note(text: &str) -> bool {
    text.starts_with(NOTE_PREFIX)
}

/// When the ISP hop was known, run by run.
#[derive(Default, Clone)]
pub(in crate::analyze) struct HopKnown {
    runs: Vec<RunHop>,
}

#[derive(Clone, Default)]
struct RunHop {
    run: String,
    /// Spans of sample times in which the hop answered: the hop answered at both ends and at
    /// every sample time between them (on at least one interface). In time order unless the
    /// clock stepped back in this run (`sorted`).
    answers: Vec<(DateTime<Utc>, DateTime<Utc>)>,
    sorted: bool,
    /// A sample time after the last span in which the hop did not answer: the next answer
    /// starts a new span.
    gap_at: Option<DateTime<Utc>>,
    /// Times of the notes [`change_note`]: discovery changed the hop address.
    resets: Vec<DateTime<Utc>>,
}

impl HopKnown {
    /// Takes one envelope of any stream: a sample (did the hop answer?) or the note
    /// [`change_note`]. Within one stream, call it in file order. [`HopKnown::at`] for the time
    /// of a sample is final once that sample and every note up to its time are in.
    pub(in crate::analyze) fn push(&mut self, e: &Envelope) {
        match &e.rec {
            Record::Sample(s) => self.sample(&e.run, s.t.unwrap_or(e.ts), s.isp.as_ref().is_some_and(|i| i.ok)),
            Record::Event(EventKind::Note { text }) if is_change_note(text) => self.run_mut(&e.run).resets.push(e.ts),
            _ => {}
        }
    }

    /// The hop was known at `t` in run `run`: it answered at or before `t`, after the last
    /// address change at or before `t`. `t` is the time of a sample of that run.
    pub(in crate::analyze) fn at(&self, run: &str, t: DateTime<Utc>) -> bool {
        let Some(r) = self.runs.iter().rev().find(|r| r.run == run) else { return false };
        let since = r.resets.iter().filter(|x| **x <= t).max();
        let after = |e: &DateTime<Utc>| since.is_none_or(|s| e >= s);
        // A span that starts at or before `t` holds an answer in [since, t] when it ends at or
        // after `since`: its end is an answer, and so is `t` when `t` is inside it.
        if r.sorted {
            let i = r.answers.partition_point(|(s, _)| *s <= t);
            i > 0 && after(&r.answers[i - 1].1)
        } else {
            r.answers.iter().any(|(s, e)| *s <= t && after(e))
        }
    }

    fn sample(&mut self, run: &str, t: DateTime<Utc>, answered: bool) {
        let r = self.run_mut(run);
        let last = r.answers.last().map(|(_, e)| *e);
        if !answered {
            if last.is_some_and(|e| t > e) && r.gap_at.is_none() {
                r.gap_at = Some(t);
            }
            return;
        }
        match last {
            // The same span: no sample time without an answer since its end.
            Some(e) if t >= e && r.gap_at.is_none_or(|g| g >= t) => {
                if let Some(span) = r.answers.last_mut() {
                    span.1 = t;
                }
            }
            _ => {
                r.sorted &= last.is_none_or(|e| t > e);
                r.answers.push((t, t));
            }
        }
        r.gap_at = None;
    }

    fn run_mut(&mut self, run: &str) -> &mut RunHop {
        let i = match self.runs.iter().rposition(|r| r.run == run) {
            Some(i) => i,
            None => {
                self.runs.push(RunHop { run: run.to_string(), sorted: true, ..Default::default() });
                self.runs.len() - 1
            }
        };
        &mut self.runs[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Sample};

    fn at(s: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
    }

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
            t: Some(at(sec)),
            freq_mhz: None,
            pkt_delta: None,
        };
        Envelope { v: 1, run: run.into(), seq: 0, ts: at(sec), mono_ns: 0, rec: Record::Sample(s) }
    }

    fn note(run: &str, sec: i64) -> Envelope {
        let text = change_note(Ipv4Addr::new(198, 51, 100, 9), Some(Ipv4Addr::new(198, 51, 100, 1)));
        Envelope { v: 1, run: run.into(), seq: 0, ts: at(sec), mono_ns: 0, rec: Record::Event(EventKind::Note { text }) }
    }

    /// The seconds of `0..=end` (step 10) at which run `run` knew the hop.
    fn known(h: &HopKnown, run: &str, end: i64) -> Vec<i64> {
        (0..=end).step_by(10).filter(|s| h.at(run, at(*s))).collect()
    }

    #[test]
    fn the_hop_is_known_from_its_first_answer_to_the_end_of_that_run() {
        let mut h = HopKnown::default();
        for (run, sec, ok) in
            [("r1", 0, false), ("r1", 10, true), ("r1", 20, false), ("r1", 100, false), ("r2", 200, false), ("r3", 400, true)]
        {
            h.push(&sample(run, sec, Some(ok)));
        }
        assert_eq!(known(&h, "r1", 100), [10, 20, 30, 40, 50, 60, 70, 80, 90, 100], "also while it fails");
        assert!(known(&h, "r2", 300).is_empty(), "a new run starts without it");
        assert_eq!(known(&h, "r3", 400), [400]);
        assert!(known(&h, "r9", 400).is_empty(), "an unknown run");
    }

    #[test]
    fn a_new_hop_address_is_not_known_until_it_answers() {
        // Hop A answers at 0..=50; discovery sets B at 55; B answers first at 80.
        let mut h = HopKnown::default();
        for sec in (0..=100).step_by(10) {
            if sec == 60 {
                h.push(&note("r1", 55));
            }
            h.push(&sample("r1", sec, Some(sec <= 50 || sec >= 80)));
        }
        assert_eq!(known(&h, "r1", 100), [0, 10, 20, 30, 40, 50, 80, 90, 100]);
    }

    #[test]
    fn a_note_read_after_the_samples_gives_the_same_answer() {
        // Once every envelope is in, the order does not change the answer.
        let mut h = HopKnown::default();
        for sec in (0..=100).step_by(10) {
            h.push(&sample("r1", sec, Some(sec <= 50 || sec >= 80)));
        }
        h.push(&note("r1", 55));
        assert_eq!(known(&h, "r1", 100), [0, 10, 20, 30, 40, 50, 80, 90, 100]);
    }

    #[test]
    fn an_answer_on_one_interface_is_enough_in_a_tick() {
        // Two interfaces per tick: one fails, the other answers. One span, no gap.
        let mut h = HopKnown::default();
        for sec in (0..=40).step_by(10) {
            h.push(&sample("r1", sec, Some(false)));
            h.push(&sample("r1", sec, Some(sec != 20)));
        }
        assert_eq!(h.runs[0].answers.len(), 2, "tick 20 had no answer");
        h.push(&note("r1", 15));
        assert_eq!(known(&h, "r1", 40), [0, 10, 30, 40], "after the change at 15, the first answer is at 30");
    }

    #[test]
    fn two_runs_that_overlap_in_time_keep_their_own_answer() {
        // After a clock step back, run r2 covers the same time as r1. Its hop never answered.
        let mut h = HopKnown::default();
        for sec in (0..=100).step_by(10) {
            h.push(&sample("r1", sec, Some(true)));
        }
        for sec in (30..=60).step_by(10) {
            h.push(&sample("r2", sec, Some(false)));
        }
        assert_eq!(known(&h, "r1", 100).len(), 11);
        assert!(known(&h, "r2", 100).is_empty());
    }

    #[test]
    fn a_clock_step_back_in_a_run_keeps_the_earlier_answers() {
        let mut h = HopKnown::default();
        h.push(&sample("r1", 100, Some(true)));
        h.push(&sample("r1", 50, Some(false)));
        h.push(&sample("r1", 60, Some(true)));
        assert!(!h.runs[0].sorted);
        assert_eq!(known(&h, "r1", 120), [60, 70, 80, 90, 100, 110, 120]);
    }
}
