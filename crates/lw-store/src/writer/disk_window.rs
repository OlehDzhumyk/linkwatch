//! The disk window (task 0598): the time in which the writer skips records because the disk is
//! (almost) full, and how the session shows it. No new event kind and no new field: the window is
//! two `disk_pressure` events, its length is the difference of their times, and one
//! `dropped_records` event gives the count of the records that were not written.
//!
//! N = `normal`, E = `events_only`, S = `stopped` (nothing is written).
//!
//! | Step | In the session |
//! |---|---|
//! | N to E | `disk_pressure events_only`. Skipped samples are counted. |
//! | N or E to S | `disk_pressure stopped` gets its time and `seq` now, goes to the live view, and is held in memory. |
//! | in S | Nothing. Each record, also an own event of the writer, is counted as skipped. |
//! | S to E, S to N | First the held event with its own time, then the event of the new mode, then `dropped_records` with all records skipped since the last report. |
//! | E to N | `disk_pressure normal`, then `dropped_records`. |
//! | S again | A second window: its own events and its own count. |
//! | a mode changes, the events file fails | Each `disk_pressure` event is held until the events file works, also `normal` and `events_only`. It keeps its own time and is not counted as lost ([`Writer::write_held`]). |
//! | the clock steps back before a held event or a count is written | The step ends first: the line goes to the file of the new day, not of the future day. |
//! | the run stops in S | The writer tries once to write the held event and `dropped_records` (some hundred bytes, as `summary.json`), also when the events file waits for its next try. The end of the window is the time of `dropped_records`. |
//! | the run stops in E | `dropped_records`. |
//! | the run stops in S and that write fails, or the process dies in S | The held event is lost, no written line is. The next run of the session starts with `start` and a `gap_s` from the last line on the disk, so the time still shows as a gap. |
//!
//! Order: nothing is written in S, so the held event is later than each line on the disk and
//! earlier than each line after it. The events file stays in the order of time and of `seq`.

use super::{Stamp, Writer};
use crate::disk::DiskMode;
use crate::model::{Envelope, EventKind, Record, SCHEMA_VERSION, Stream};
use std::io::Write;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// Events held at the same time. Three is the usual most (the two ends of a window and its count).
/// More come only when the events file cannot be written while the free space goes up and down; the
/// ones over this are counted as lost, so days of that state cost no memory.
const HELD_MAX: usize = 16;

impl Writer {
    pub(super) fn check_disk(&mut self, at: Stamp) {
        if self.last_disk_check.is_some_and(|t| t.elapsed() < self.hooks.disk_check_every) {
            return;
        }
        self.last_disk_check = Some(Instant::now());
        let Some(free) = (self.hooks.free_space)(&self.data_dir) else {
            return;
        };
        let mode = DiskMode::classify(free, &self.cfg);
        if mode == self.mode {
            return;
        }
        self.mode = mode;
        let event = Record::Event(EventKind::DiskPressure { free_bytes: free, mode: mode.name().into() });
        match mode {
            DiskMode::Stopped => tracing::error!(free_bytes = free, "store: disk almost full, writing stopped"),
            DiskMode::EventsOnly => {
                tracing::warn!(free_bytes = free, "store: low disk space, writing events only");
            }
            DiskMode::Normal => {
                tracing::info!(free_bytes = free, skipped = self.disk_skipped, "store: disk space ok, writing all records");
            }
        }
        self.hold(event, at);
        if mode != DiskMode::Stopped {
            self.disk_due = self.disk_skipped;
            self.write_held();
        }
    }

    /// The last events of the run, also when the disk is full: a held window start and the count of
    /// the records that are not in the session. After this call the writer takes no more records.
    pub(super) fn report_at_close(&mut self, at: Stamp) {
        self.disk_due = self.disk_skipped;
        if self.mode == DiskMode::Stopped {
            self.mode = DiskMode::EventsOnly;
        }
        self.retry.remove(&Stream::Events); // no later try: this is the last one
        self.emit_pending_drops(at);
    }

    /// All records that are not in the session and are due for a report: full queue, failed
    /// write, disk window.
    pub(super) fn lost_total(&self) -> u64 {
        self.queue_dropped.load(Ordering::Relaxed) + self.io_lost + self.disk_due
    }

    /// Writes one DroppedRecords event for drops not yet reported.
    pub(super) fn emit_pending_drops(&mut self, at: Stamp) {
        if !self.mode.allows(Stream::Events) {
            return; // reported when the writer may write events again
        }
        self.end_clock_step(self.record_day(at.0), at);
        self.write_held();
        if !self.held.is_empty() || self.retry.get(&Stream::Events).is_some_and(|r| Instant::now() < r.at) {
            return; // the event would be lost too; report when the events file works again
        }
        let total = self.lost_total();
        let pending = total.saturating_sub(self.reported_drops);
        if pending == 0 {
            return;
        }
        self.reported_drops = total;
        tracing::warn!(count = pending, "store: records dropped");
        self.hold(Record::Event(EventKind::DroppedRecords { count: pending }), at);
        self.write_held();
    }

    /// Gives an own event its `seq`, shows it in the live view and keeps it until it is on the disk.
    /// A clock step back ends first, as in `write_record`. The events held before it go to the file
    /// first when the mode allows it: a full bound then drops no event that can be written.
    fn hold(&mut self, rec: Record, (ts, mono_ns): Stamp) {
        self.end_clock_step(self.record_day(ts), (ts, mono_ns));
        if self.mode.allows(Stream::Events) {
            self.write_held();
        }
        let env = Envelope { v: SCHEMA_VERSION, run: self.run.clone(), seq: self.next_seq, ts, mono_ns, rec };
        self.next_seq += 1;
        if self.held.len() < HELD_MAX {
            self.held.push_back(env.clone());
        } else {
            self.io_lost += 1;
        }
        self.publish(env);
    }

    /// Writes the held events in order; the first one that fails stays held with the ones after it.
    pub(super) fn write_held(&mut self) {
        while let Some(env) = self.held.pop_front() {
            if !self.write_through(&env) {
                self.held.push_front(env);
                return;
            }
        }
    }

    /// Writes one event and flushes it; true when its line is in the file. The lines before it are
    /// flushed first, so a failure here concerns this line only, and it is not counted as lost.
    pub(super) fn write_through(&mut self, env: &Envelope) -> bool {
        let stream = env.rec.stream();
        self.flush_stream(stream);
        if self.append(stream, env).is_err() {
            return false;
        }
        let Some(f) = self.files.get_mut(&stream) else { return false };
        match f.w.flush() {
            Ok(()) => true,
            Err(e) => self.drop_file(stream, &e) == 0,
        }
    }
}

#[cfg(test)]
#[path = "disk_window_tests.rs"]
mod tests;
