//! What the line cap leaves out, as far as the ISP hop rule needs it
//! (`analyze::hop::HopKnown::seed`): the answers of the hop in the sample lines left out, and the
//! notes of the event stream, in the order of `analyze::hop::event_first`.
//!
//! The days before the cut can hold millions of lines, so each is read as a [`Head`] only. A full
//! record is built for the lines that can change the state: the first answer of a run, and the
//! first one after each note. In the first day that is read, the reader parses the lines it
//! leaves out anyway ([`Capped::take_left_out`]), so they are used as they come.
//!
//! The notes go in before the samples they precede, also before kept samples: the event cap can
//! leave out a note whose samples are kept. A note that the reader keeps then arrives twice at
//! the same place, which changes nothing.

use super::cap::{self, Capped};
use crate::analyze::hop::event_first;
use crate::model::{Envelope, EventKind, Record, Stream};
use crate::store::read;
use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;
use std::collections::HashSet;
use std::iter::Peekable;
use std::path::Path;

/// What is read of a sample line of a day that is left out as a whole.
#[derive(Deserialize)]
struct Head {
    run: String,
    seq: u64,
    ts: DateTime<Utc>,
    mono_ns: u64,
    #[serde(default)]
    t: Option<DateTime<Utc>>,
    #[serde(default)]
    isp: Option<Answer>,
}

#[derive(Deserialize)]
struct Answer {
    ok: bool,
}

impl cap::Numbered for Head {
    fn seq(&self) -> u64 {
        self.seq
    }
}

impl Head {
    /// An envelope with the place of this line in the order ([`event_first`]) and no data.
    fn place(&self) -> Envelope {
        let rec = Record::Event(EventKind::Note { text: String::new() });
        Envelope { v: 1, run: self.run.clone(), seq: self.seq, ts: self.t.unwrap_or(self.ts), mono_ns: self.mono_ns, rec }
    }
}

/// Feeds the hop rule. Each method hands the envelopes for it to `sink`.
pub(super) struct HopSeed {
    /// The notes of the event stream that are not handed on yet. Empty when nothing is cut.
    notes: Peekable<Box<dyn Iterator<Item = Envelope>>>,
    /// Runs with an answer handed on since their last note.
    answered: HashSet<String>,
}

impl HopSeed {
    /// `cut`: the line cap leaves out samples or events.
    pub(super) fn new(dir: &Path, cut: bool) -> Self {
        let notes: Box<dyn Iterator<Item = Envelope>> = if cut {
            Box::new(read::iter(dir, Stream::Events).filter(|e| matches!(e.rec, Record::Event(EventKind::Note { .. }))))
        } else {
            Box::new(std::iter::empty())
        };
        Self { notes: notes.peekable(), answered: HashSet::new() }
    }

    /// Hands on the notes that come before `sample`.
    pub(super) fn notes_before(&mut self, sample: &Envelope, sink: &mut impl FnMut(&Envelope)) {
        while let Some(note) = self.notes.next_if(|n| event_first(n, sample)) {
            self.answered.remove(&note.run);
            sink(&note);
        }
    }

    /// Takes every sample line that the cap leaves out. Call it before the first kept sample is
    /// read from `samples`.
    pub(super) fn left_out(&mut self, dir: &Path, samples: &mut Capped, sink: &mut impl FnMut(&Envelope)) {
        let Some(first_day) = samples.first_day() else { return };
        self.whole_days(dir, first_day, sink);
        for env in samples.take_left_out() {
            self.notes_before(&env, sink);
            sink(&env);
        }
    }

    /// The days before `first_day`: the end is a day of the file names, so no kept line is read.
    pub(super) fn whole_days(&mut self, dir: &Path, first_day: NaiveDate, sink: &mut impl FnMut(&Envelope)) {
        cap::for_each_line(
            dir,
            Stream::Samples,
            |day| day < first_day,
            |_, head: Head, bytes| {
                if self.notes.peek().is_some() {
                    self.notes_before(&head.place(), sink);
                }
                if head.isp.is_some_and(|a| a.ok)
                    && !self.answered.contains(&head.run)
                    && let Ok(env) = serde_json::from_slice::<Envelope>(bytes)
                {
                    sink(&env);
                    self.answered.insert(head.run);
                }
            },
        );
    }
}
