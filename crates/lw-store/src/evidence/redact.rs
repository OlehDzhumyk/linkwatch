//! The one copy rule of a bundle (ADR 0018 D5): an allow-list per record type and per `EventKind`.
//!
//! `redact/records.rs` names each record type; the rules of its fields are in one file per group
//! (`redact/sample.rs`, `wifi.rs`, `host.rs`, `counters.rs` with `transport.rs` and `cpu.rs`). The
//! rules of the events are in `redact/events.rs`.
//! No text that a person or a log wrote is copied; SSIDs are removed; BSSIDs become `apN` (own AP)
//! and `nbN` (neighbour) names per bundle; addresses become roles (`self`, `gateway`, `dns_router`,
//! `lan`, `reserved`, `dns_public`); public trace hops become `pubN` names per bundle (task 0226);
//! an interface name made from a MAC becomes its alias (`wifi-usb`, task 0486).
//!
//! **To add a field or a kind** (task 0751): the build stops in the rule files until you name it.
//! 1. A number, a flag, a time or a code of ours that a reader needs: name it in the pattern and add
//!    one line in the copy (in a `put_each!` list the name is enough). Absent must stay absent:
//!    - `put`: the usual one; `None` is left out, `false` and 0 stay.
//!    - `put_true`: a flag that the session line leaves out when it is `false`.
//!    - `put_read`: a value that the session line writes as `null` when nobody read it.
//! 2. Any other value: write `field: _` with a short reason (a kind: `{ts, type}` with a reason).
//!    That is so for each free text, address, name of a network, and for a number that names a
//!    thing (a hash, an identifier). A role or a name per bundle can take its place.
//! 3. A new BSSID or public address goes into `own_bssids` or `public_hops` too. Without that it
//!    shows as `ap?` or `pub?`.
//! 4. A new source of `not_seen` goes into `SOURCES`, a new probe error code into `PROBE_ERRORS`
//!    (`redact/codes.rs`). The build does not stop for these two: without it the bundle has `other`.
//! 5. Decide the same field in `crates/lw-web/src/api/guest_view/`, and add it to a test of both.
//!
//! Never write `..` or a `_` arm in the rule files: then the build does not stop. A record type or
//! kind of a newer version (`Unknown`) is copied as `{ts, type}` only.

/// Puts each named field of a struct under its own name, for a group that is copied almost whole:
/// `put_each!(o, c, IpCounters { a, b, c: _ })`. A field with `: _` stays out of the bundle (say why).
/// Each field must be named, and `..` does not parse. The compiler says "pattern requires `..`" here for
/// a field that a list does not name: add the field to that list, never `..` to this pattern.
macro_rules! put_each {
    (@one $o:ident, $field:ident) => { $o.put(stringify!($field), $field) };
    (@one $o:ident, $field:ident _) => { $o };
    ($o:expr, $from:expr, $group:ident { $($field:ident $(: $out:tt)?),+ $(,)? }) => {{
        let $group { $($field $(: $out)?),+ } = $from;
        let o = $o;
        $(let o = put_each!(@one o, $field $($out)?);)+
        o
    }};
}

mod codes;
mod counters;
mod cpu;
mod events;
mod host;
mod probe;
mod records;
mod sample;
mod transport;
mod wifi;

use crate::model::{Audience, Envelope, EventKind, HopClass, Link6, LinkState, Record, alias_mac_names, alias_names, mask_text};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Map, Value};
use std::borrow::Cow;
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

    /// An object inside a line: no `ts` and no `type`.
    fn part() -> Self {
        Self(Map::new())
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

    /// As `put`, but `false` is left out, as in the session line: absent means `false`.
    fn put_true(self, k: &str, v: bool) -> Self {
        if v { self.put(k, v) } else { self }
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

/// Whether `text` holds an address, a MAC or an SSID. An interface name made from a MAC does not
/// count: [`Redactor::line`] gives it its alias.
fn holds_private(text: &str) -> bool {
    matches!(mask_text(&alias_mac_names(text), Audience::Guest), Cow::Owned(_))
}

fn link(l: &LinkState) -> Value {
    let LinkState { present, up, carrier, ipv4, prefix_len, gateway, rx_bytes, tx_bytes, v6 } = l;
    let Link6 { ipv6, ipv6_dad_failed, gateway6 } = v6;
    Obj::part()
        .put("present", present)
        .put("up", up)
        .put("carrier", carrier)
        .put("ipv4", ipv4.map(|_| "self"))
        .put("prefix_len", prefix_len)
        .put("gateway", gateway.map(|_| "gateway"))
        .put("rx_bytes", rx_bytes)
        .put("tx_bytes", tx_bytes)
        // `self`: the interface had a global IPv6 address for the probes. Absent: none was read.
        .put("ipv6", ipv6.map(|_| "self"))
        // `true`: the own IPv6 address failed duplicate address detection, a fault of this host.
        // Absent: no such failure was read.
        .put_true("ipv6_dad_failed", *ipv6_dad_failed)
        // `gateway`: the interface had an IPv6 default route. Absent: none was read.
        .put("gateway6", gateway6.map(|_| "gateway"))
        .done()
}
