//! Whether the newest run of a session stopped (task 0638).
//!
//! `summary.json` cannot say it alone: a restart continues the session and leaves the file of the
//! run before there (the web session list shows its numbers until the next stop). The event lines
//! can: each line has the id of its run, and a clean stop writes a `stop` event.

use super::read;
use crate::model::{EventKind, Record, Stream};
use std::path::Path;

/// True when the run that wrote the newest event line also wrote a `stop` event. The newest line is
/// the one with the highest `seq`, not the latest time or the last file: `seq` goes on over the runs
/// of a session, also when the clock steps between two of them. False for a run that crashed, that
/// goes on, or whose `stop` event was lost (full disk). It reads every event line of the session.
pub fn newest_run_stopped(session_dir: &Path) -> bool {
    // (seq, run id) of the newest line and of the newest `stop`.
    let (mut newest, mut stop) = (None, None);
    for e in read::iter(session_dir, Stream::Events) {
        let is_stop = matches!(e.rec, Record::Event(EventKind::Stop { .. }));
        let line = Some((e.seq, e.run));
        if is_stop && line > stop {
            stop.clone_from(&line);
        }
        newest = newest.max(line);
    }
    stop.zip(newest).is_some_and(|((_, stopped), (_, run))| stopped == run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Envelope, SCHEMA_VERSION};
    use chrono::{DateTime, NaiveDate};

    /// The day files are not in the order of the runs after a clock step: `seq` decides.
    #[test]
    fn the_run_of_the_highest_seq_decides_also_in_an_older_day_file() {
        let beat = || Record::Heartbeat { uptime_s: 1.0 };
        let stop = || Record::Event(EventKind::Stop { reason: "signal".into() });
        // (name, lines as (day, seq, run, record), stopped)
        let rows = [
            ("no lines", vec![], false),
            ("stopped", vec![(1, 0, "a", beat()), (1, 1, "a", stop())], true),
            ("a new run in an older day file", vec![(1, 2, "b", beat()), (2, 0, "a", beat()), (2, 1, "a", stop())], false),
            ("a new run that stopped, in an older day file", vec![(1, 2, "b", beat()), (1, 3, "b", stop()), (2, 1, "a", stop())], true),
            ("an older run stopped in a later day file", vec![(1, 3, "b", beat()), (2, 0, "a", beat()), (2, 2, "a", stop())], false),
        ];
        for (name, lines, want) in rows {
            let d = tempfile::tempdir().unwrap();
            for (day, seq, run, rec) in lines {
                let day = NaiveDate::from_ymd_opt(2026, 1, day).unwrap();
                let env = Envelope { v: SCHEMA_VERSION, run: run.into(), seq, ts: DateTime::UNIX_EPOCH, mono_ns: 0, rec };
                let path = d.path().join(crate::stream_file_name(Stream::Events, day));
                let before = std::fs::read_to_string(&path).unwrap_or_default();
                std::fs::write(&path, before + &serde_json::to_string(&env).unwrap() + "\n").unwrap();
            }
            assert_eq!(newest_run_stopped(d.path()), want, "{name}");
        }
    }
}
