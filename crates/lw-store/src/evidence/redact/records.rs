//! The bundle rule of each record type: which section holds it, and the group that copies it
//! (`sample.rs`, `wifi.rs`, `host.rs`, `counters.rs`, `events.rs`). The parent module has the shared
//! rules for names and addresses, and says how to add a field. Every type and every field is named,
//! with no `_` arm and no `..`.

use super::counters::counters;
use super::host::{host, lan, router};
use super::sample::sample;
use super::wifi::{channel_load, survey_entry};
use super::{Obj, Redactor, Section};
use crate::model::{Envelope, Record};
use serde_json::Value;

impl Redactor {
    pub(super) fn copy(&mut self, e: &Envelope) -> Option<(Section, Value)> {
        let ts = e.ts;
        Some(match &e.rec {
            Record::Sample(s) => (Section::Samples, sample(ts, s)),
            Record::Event(ev) => self.event(ts, ev),
            Record::Wifi(w) => (Section::Wifi, self.station(ts, w)),
            Record::Survey { iface, entries } => {
                let entries: Vec<Value> = entries.iter().map(survey_entry).collect();
                (Section::Wifi, Obj::new(ts, "survey").put("iface", iface).put("entries", entries).done())
            }
            Record::ChannelLoad(c) => (Section::Wifi, Obj::new(ts, "channel_load").put("value", channel_load(c)).done()),
            Record::Scan(s) => (Section::Scan, self.scan(ts, s)),
            Record::Host(h) => (Section::Host, host(ts, h)),
            Record::Router(r) => (Section::Host, router(ts, r)),
            Record::Lan(l) => (Section::Host, lan(ts, l)),
            Record::Counters(c) => (Section::Counters, counters(ts, c)),
            // No section holds them: a speed test has its URL, a heartbeat has no fact of the network.
            Record::Speed(_) | Record::Heartbeat { uptime_s: _ } => return None,
            // A type of a newer version: nobody knows what is in it.
            Record::Unknown => (Section::Host, Obj::new(ts, "unknown").done()),
        })
    }
}
