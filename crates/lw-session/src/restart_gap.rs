//! The gap of a restart in a recorded session (task 0331).
//!
//! A `start` event carries `gap_s`. Writers before task 0331 counted it from the last heartbeat
//! of the run before, and a heartbeat comes only every `heartbeat_s`: the gap was up to that much
//! too long. The store now counts from the later of the heartbeat and the last line
//! (`store::OpenInfo::gap_s`). For the sessions on disk, the reader cuts `gap_s` to the time
//! since the last sample or event of another run that came before the `start`. So the gap counts
//! from the later of the two, for old and new sessions alike.
//!
//! Both readers push the `start` at the same place among the samples and events: `load` merges
//! them by `analyze::hop::event_first`, and `LiveSession` holds a `start` as it holds the hop
//! notes. Only these two streams count: the other streams come after them in a full load.

use crate::model::{Envelope, EventKind, Record, Stream};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// The time of the last line of the sample or event stream (heartbeats too) of each run pushed so far.
#[derive(Default)]
pub(super) struct RunEnds {
    last: HashMap<String, DateTime<Utc>>,
}

impl RunEnds {
    /// Cuts the `gap_s` of a `start` in `env` to the time since the last line of another run
    /// before it, then notes `env`. Call it for every envelope, before the analyzer takes it.
    pub(super) fn take(&mut self, env: &mut Envelope) {
        let Envelope { run, ts, rec, .. } = env;
        if !matches!(rec.stream(), Stream::Samples | Stream::Events) {
            return;
        }
        if let Record::Event(EventKind::Start { gap_s: Some(g), .. }) = rec {
            let before = self.last.iter().filter(|(r, t)| *r != run && *t <= ts).map(|(_, t)| *t).max();
            if let Some(end) = before {
                *g = g.min((*ts - end).num_milliseconds() as f64 / 1000.0);
            }
        }
        match self.last.get_mut(run.as_str()) {
            Some(last) => *last = (*last).max(*ts),
            None => {
                self.last.insert(run.clone(), *ts);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{IfaceRole, PathState, Sample};

    fn at(s: f64) -> DateTime<Utc> {
        DateTime::from_timestamp_millis(1_800_000_000_000 + (s * 1000.0) as i64).unwrap()
    }

    fn env(run: &str, s: f64, rec: Record) -> Envelope {
        Envelope { v: 1, run: run.into(), seq: 0, ts: at(s), mono_ns: 0, rec }
    }

    fn start(gap: f64) -> Record {
        Record::Event(EventKind::Start { version: "x".into(), gap_s: Some(gap), boot_id: "b".into(), prev_boot_id: None })
    }

    fn note() -> Record {
        Record::Event(EventKind::Note { text: "n".into() })
    }

    fn gap_of(e: &Envelope) -> Option<f64> {
        match &e.rec {
            Record::Event(EventKind::Start { gap_s, .. }) => *gap_s,
            _ => None,
        }
    }

    fn sample() -> Record {
        Record::Sample(Sample {
            iface: "eth0".into(),
            role: IfaceRole::Ethernet,
            link: Default::default(),
            gw: None,
            isp: None,
            net: Default::default(),
            tcp: None,
            dns: None,
            rx_delta: 0,
            tx_delta: 0,
            state: PathState::Ok,
            speedtest_active: false,
            scan_active: false,
            overrun: false,
            t: None,
            freq_mhz: None,
            pkt_delta: None,
        })
    }

    #[test]
    fn the_gap_counts_from_the_later_of_the_heartbeat_and_the_last_line() {
        // (row, lines of run 1 before the start at 100 s, stored gap_s, gap_s the report uses)
        let hb = || Record::Heartbeat { uptime_s: 1.0 };
        let host = || Record::Host(Default::default());
        type Lines = Vec<(f64, Record)>;
        let rows: [(&str, Lines, f64, f64); 6] = [
            ("last sample after the heartbeat", vec![(80.0, hb()), (89.0, sample())], 20.0, 11.0),
            ("last event after the heartbeat", vec![(80.0, hb()), (89.5, note())], 20.0, 10.5),
            ("heartbeat after the last line", vec![(70.0, sample())], 20.0, 20.0),
            ("the heartbeat line is a line", vec![(70.0, sample()), (85.0, hb())], 20.0, 15.0),
            ("no line of run 1", vec![], 20.0, 20.0),
            ("a host line does not count", vec![(70.0, sample()), (95.0, host())], 20.0, 20.0),
        ];
        for (row, lines, stored, want) in rows {
            let mut ends = RunEnds::default();
            for (s, rec) in lines {
                ends.take(&mut env("r1", s, rec));
            }
            // A line of run 2 that a live reader pushes before the held start does not count.
            ends.take(&mut env("r2", 100.5, note()));
            let mut e = env("r2", 100.0, start(stored));
            ends.take(&mut e);
            assert_eq!(gap_of(&e), Some(want), "{row}");
        }
    }

    #[test]
    fn a_line_of_another_run_after_the_start_does_not_count() {
        // A third run (or a clock step) with lines after the start leaves the gap as stored.
        let mut ends = RunEnds::default();
        ends.take(&mut env("r3", 150.0, note()));
        let mut e = env("r2", 100.0, start(20.0));
        ends.take(&mut e);
        assert_eq!(gap_of(&e), Some(20.0));
    }
}
