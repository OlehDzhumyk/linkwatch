//! A clock step (task 0497 f2, review 0497 f1). A day file more than
//! [`STEP_DAYS`](crate::limits::STEP_DAYS) away from the day the writer goes to is from a clock
//! step: the writer closes it plain and goes on in the file of the new day. In this run no file
//! a step closed is compressed at once: the clock may return to its day, and a write into a file under
//! compression is lost. The next open compresses it (`recover`), or this run does after
//! [`STEP_SETTLE`] when the clock stays on a day away from it ([`Writer::compress_settled`]).

use super::{Stamp, Writer};
use crate::limits::STEP_SETTLE;
use crate::model::{EventKind, Record, Stream};
use crate::recover::is_step;
use chrono::{DateTime, NaiveDate, Utc};
use std::path::PathBuf;

/// A day file that a clock step left plain, and the time of the clock when it was closed.
pub(super) struct Left {
    pub(super) day: NaiveDate,
    pub(super) path: PathBuf,
    pub(super) at: DateTime<Utc>,
}

impl Writer {
    /// The day of the file for a record stamped `ts`: the clock's today when `ts` is a step
    /// ahead of it (a record stamped before the clock came back).
    pub(super) fn record_day(&self, ts: DateTime<Utc>) -> NaiveDate {
        let day = ts.date_naive();
        let today = self.hooks.clock.now().date_naive();
        if is_step(today, day) { today } else { day }
    }

    /// Ends a clock step forward when `today` (of a record or of the clock) is more than one day
    /// before the day the writer writes. A real date change never moves today back.
    pub(super) fn end_clock_step(&mut self, today: NaiveDate, at: Stamp) {
        let Some(ahead) = self.last_day.filter(|d| is_step(today, *d)) else { return };
        self.last_day = Some(today);
        let future: Vec<Stream> = self.files.iter().filter(|(_, f)| is_step(today, f.day)).map(|(s, _)| *s).collect();
        for s in future {
            self.close_file(s, false);
        }
        let text = format!("clock stepped back from {ahead} to {today}: the day file of {ahead} is closed");
        tracing::warn!(from = %ahead, to = %today, "store: clock stepped back, future day file closed");
        self.write_own(Record::Event(EventKind::Note { text }), at);
    }

    /// Compresses the day files that a step left plain (task 0497 r1 f2) once the clock has stood
    /// [`STEP_SETTLE`] on a day more than one day from them, before or after: a past day after a
    /// step forward that stayed, a future day after the clock came back (task 0598). A return to
    /// such a day is a step again; a write into a file under gzip waits for the claim
    /// (`claim_for_append`).
    pub(super) fn compress_settled(&mut self) {
        let now = self.hooks.clock.now();
        let today = now.date_naive();
        let settle = chrono::Duration::from_std(STEP_SETTLE).unwrap_or_default();
        let away = |day: NaiveDate| is_step(day, today) || is_step(today, day);
        let (due, wait): (Vec<Left>, Vec<Left>) =
            std::mem::take(&mut self.left_by_step).into_iter().partition(|l| away(l.day) && now - l.at >= settle);
        self.left_by_step = wait;
        if self.cfg.compress_old {
            for l in due {
                self.spawn_compress(l.path);
            }
        }
    }

    /// Closes the file of `stream` because the day changed to `day`: compressed after a date
    /// change, plain after a clock step forward.
    pub(super) fn leave_day(&mut self, stream: Stream, day: NaiveDate) {
        let Some(f) = self.files.get(&stream) else { return };
        let compress = !is_step(f.day, day);
        self.close_file(stream, compress);
    }
}
