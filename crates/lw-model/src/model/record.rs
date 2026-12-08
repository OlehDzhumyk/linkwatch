//! Small readers of [`Record`] and [`Envelope`]: which stream a record goes to, and the time at
//! which an envelope counts.

use super::{Envelope, Record, Stream};
use chrono::{DateTime, Utc};

impl Record {
    /// Which file stream this record belongs to.
    pub fn stream(&self) -> Stream {
        match self {
            Record::Sample(_) => Stream::Samples,
            Record::Event(_) => Stream::Events,
            Record::Wifi(_) | Record::Survey { .. } | Record::ChannelLoad(_) | Record::Scan(_) => Stream::Wifi,
            Record::Speed(_) => Stream::Speed,
            Record::Host(_) | Record::Router(_) | Record::Lan(_) | Record::Counters(_) => Stream::Host,
            Record::Heartbeat { .. } | Record::Unknown => Stream::Events,
        }
    }
}

impl Envelope {
    /// The time at which this envelope counts: for a sample its tick time (`Sample::t`), else the
    /// time the store wrote it. An old sample without `t` counts at its write time.
    pub fn sample_time(&self) -> DateTime<Utc> {
        match &self.rec {
            Record::Sample(s) => s.t.unwrap_or(self.ts),
            _ => self.ts,
        }
    }
}
