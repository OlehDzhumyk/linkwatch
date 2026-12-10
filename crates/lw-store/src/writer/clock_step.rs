//! A clock step forward and back (task 0497 f2). A file of a day more than
//! [`STEP_DAYS`](crate::limits::STEP_DAYS) after today is from a step forward: the writer closes
//! and compresses it, writes one note and goes on in today's file. The file a step forward
//! leaves stays plain and is not compressed in this run before the clock is back: the step may
//! go back to it, and a write into a file under compression is lost.

use super::{Stamp, Writer};
use crate::model::{EventKind, Record, Stream};
use crate::recover::is_step;
use chrono::NaiveDate;

impl Writer {
    /// Ends a clock step forward when `today` (of a record or of the clock) is more than one day
    /// before the day the writer writes. A real date change never moves today back.
    pub(super) fn end_clock_step(&mut self, today: NaiveDate, at: Stamp) {
        let Some(ahead) = self.last_day.filter(|d| is_step(today, *d)) else { return };
        self.last_day = Some(today);
        let future: Vec<Stream> = self.files.iter().filter(|(_, f)| is_step(today, f.day)).map(|(s, _)| *s).collect();
        for s in future {
            self.close_file(s, true);
        }
        // A left day before today is never written again in this run; today's file is open again.
        let (old, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.left_by_step).into_iter().partition(|(d, _)| *d < today);
        self.left_by_step = keep.into_iter().filter(|(d, _)| *d != today).collect();
        if self.cfg.compress_old {
            for (_, path) in old {
                self.spawn_compress(path);
            }
        }
        let text = format!("clock stepped back from {ahead} to {today}: the day file of {ahead} is closed");
        tracing::warn!(from = %ahead, to = %today, "store: clock stepped back, future day file closed");
        self.write_own(Record::Event(EventKind::Note { text }), at);
    }

    /// Closes the file of `stream` because the day changed to `day`: compressed after a date
    /// change, plain after a clock step forward (kept in `left_by_step`).
    pub(super) fn leave_day(&mut self, stream: Stream, day: NaiveDate) {
        let Some(f) = self.files.get(&stream) else { return };
        if is_step(f.day, day) {
            let left = (f.day, f.path.clone());
            self.close_file(stream, false);
            self.left_by_step.push(left);
        } else {
            self.close_file(stream, true);
        }
    }
}
