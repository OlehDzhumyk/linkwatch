//! The one copy rule of a bundle (ADR 0018 D5): an allow-list per record type and per `EventKind`.
//!
//! The rules of the records are in `redact/records.rs`, the rules of the events in `redact/events.rs`.
//! A record or an event kind with no rule there (`Unknown`, a variant added later) is copied as
//! `{ts, type}` only: the list fails closed. No text that a person or a log wrote is copied; SSIDs
//! are removed; BSSIDs become `apN` (own AP) and `nbN` (neighbour) names per bundle; addresses
//! become roles (`self`, `gateway`, `dns_router`, `lan`, `reserved`, `dns_public`); public trace
//! hops become `pubN` names per bundle (task 0226); an interface name made from a MAC becomes its
//! alias (`wifi-usb`, task 0486).

mod events;
mod records;

use crate::model::{Envelope, EventKind, HopClass, LinkState, Record, alias_names};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::net::Ipv4Addr;

/// The bundle section of a redacted line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Samples,
    Events,
    Wifi,
    Scan,
    LogFacts,
    Counters,
    Host,
}

/// One redacted JSON object: `ts`, `type`, then the allowed fields; an absent value is left out.
struct Obj(Map<String, Value>);

impl Obj {
    fn new(ts: DateTime<Utc>, ty: &str) -> Self {
        let mut m = Map::new();
        m.insert("ts".into(), Value::String(ts.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)));
        m.insert("type".into(), Value::String(ty.into()));
        Self(m)
    }

    fn put(mut self, k: &str, v: impl Serialize) -> Self {
        match serde_json::to_value(v) {
            Ok(Value::Null) | Err(_) => {}
            Ok(v) => {
                self.0.insert(k.into(), v);
            }
        }
        self
    }

    /// As `put`, but a value that nobody read stays in the line as `null`.
    fn put_read(mut self, k: &str, v: Option<impl Serialize>) -> Self {
        self.0.insert(k.into(), serde_json::to_value(v).unwrap_or_default());
        self
    }

    /// The fields of `ev` as the day file has them, without its kind (the type of the line).
    fn put_event(mut self, ev: &EventKind) -> Self {
        if let Ok(Value::Object(m)) = serde_json::to_value(ev) {
            self.0.extend(m.into_iter().filter(|(k, _)| k != "kind"));
        }
        self
    }

    fn done(self) -> Value {
        Value::Object(self.0)
    }
}

/// The names of the BSSIDs of one bundle.
pub(crate) struct Redactor {
    ap: HashMap<String, String>,
    nb: HashMap<String, String>,
    /// The `pubN` names of the public trace hops (spec path-trace §6.1).
    pubs: HashMap<Ipv4Addr, String>,
}

/// The own-AP BSSIDs of a line, in field order.
fn own_bssids(rec: &Record) -> Vec<&str> {
    match rec {
        Record::Wifi(w) => w.bssid.iter().map(String::as_str).collect(),
        Record::Event(EventKind::Roam { from_bssid, to_bssid, .. }) => from_bssid.iter().chain(to_bssid).map(String::as_str).collect(),
        Record::Event(EventKind::Reconnect { bssid, .. } | EventKind::WifiDisconnect { bssid, .. }) => {
            bssid.iter().map(String::as_str).collect()
        }
        _ => Vec::new(),
    }
}

impl Redactor {
    /// Names the own APs `ap1`, `ap2` ... in order of first appearance in `lines` (time order), so a
    /// scan line before the first station line still gives the own AP its `apN` name.
    pub(crate) fn new<'a>(lines: impl IntoIterator<Item = &'a Envelope>) -> Self {
        let (mut ap, mut pubs) = (HashMap::new(), HashMap::new());
        for e in lines {
            for b in own_bssids(&e.rec) {
                let n = ap.len() + 1;
                ap.entry(b.to_ascii_lowercase()).or_insert_with(|| format!("ap{n}"));
            }
            for a in public_hops(&e.rec) {
                let n = pubs.len() + 1;
                pubs.entry(a).or_insert_with(|| format!("pub{n}"));
            }
        }
        Self { ap, nb: HashMap::new(), pubs }
    }

    fn ap_name(&self, b: Option<&String>) -> Option<String> {
        b.map(|b| self.ap.get(&b.to_ascii_lowercase()).cloned().unwrap_or_else(|| "ap?".into()))
    }

    fn scan_name(&mut self, b: &str) -> String {
        let b = b.to_ascii_lowercase();
        if let Some(a) = self.ap.get(&b) {
            return a.clone();
        }
        let n = self.nb.len() + 1;
        self.nb.entry(b).or_insert_with(|| format!("nb{n}")).clone()
    }

    /// The redacted copy of one stored line and its section; `None` for a line that no section
    /// holds (speed results, heartbeats).
    pub(crate) fn line(&mut self, e: &Envelope) -> Option<(Section, Value)> {
        // Task 0486 (ADR 0018 D5, MAC row): a MAC-form interface name at any depth, also a key
        // (the power save map of a host line, task 0540 f5), shows its alias: the one walk.
        self.copy(e).map(|(s, mut v)| {
            alias_names(&mut v);
            (s, v)
        })
    }
}

/// The public hop addresses of a line, in hop order.
fn public_hops(rec: &Record) -> Vec<Ipv4Addr> {
    match rec {
        Record::Event(EventKind::PathTrace(p)) => p.hops.iter().filter(|h| h.class == HopClass::Public).filter_map(|h| h.addr).collect(),
        _ => Vec::new(),
    }
}

/// `{ts, type}` of a line with no rule: only the name of its kind is read.
fn bare(ts: DateTime<Utc>, v: &impl Serialize, tag: &str) -> Value {
    let name = serde_json::to_value(v).ok().and_then(|v| v.get(tag)?.as_str().map(str::to_owned)).unwrap_or_else(|| "unknown".into());
    Obj::new(ts, &name).done()
}

/// The number and bool fields of a record; strings, lists and maps are left out (names, models).
fn numbers(mut o: Obj, v: &impl Serialize) -> Obj {
    if let Ok(Value::Object(m)) = serde_json::to_value(v) {
        o.0.extend(m.into_iter().filter(|(_, v)| v.is_number() || v.is_boolean()));
    }
    o
}

fn link(l: &LinkState) -> Value {
    Obj(Map::new())
        .put("present", l.present)
        .put("up", l.up)
        .put("carrier", l.carrier)
        .put("ipv4", l.ipv4.map(|_| "self"))
        .put("prefix_len", l.prefix_len)
        .put("gateway", l.gateway.map(|_| "gateway"))
        .put("rx_bytes", l.rx_bytes)
        .put("tx_bytes", l.tx_bytes)
        .done()
}
