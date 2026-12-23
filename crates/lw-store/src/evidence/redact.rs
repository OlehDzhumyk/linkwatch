//! The one copy rule of a bundle (ADR 0018 D5): an allow-list per record type and per `EventKind`.
//!
//! A record or an event kind with no rule here (`Unknown`, a variant added later) is copied as
//! `{ts, type}` only: the list fails closed. No text that a person or a log wrote is copied; SSIDs
//! are removed; BSSIDs become `apN` (own AP) and `nbN` (neighbour) names per bundle; addresses
//! become roles (`self`, `gateway`, `dns_router`, `lan`, `reserved`, `dns_public`); public trace
//! hops become `pubN` names per bundle (task 0226); an interface name made from a MAC becomes its
//! alias (`wifi-usb`, task 0486).

use crate::model::{
    DhcpLeaseEvent, Envelope, EventKind, HopClass, HostRole, Ipv4Scope, LeaseHost, LinkState, ManagerEvent, PathTrace, ProbeResult, Record,
    Sample, ScanReport, WifiStation, alias_names,
};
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

    fn copy(&mut self, e: &Envelope) -> Option<(Section, Value)> {
        let ts = e.ts;
        Some(match &e.rec {
            Record::Sample(s) => (Section::Samples, sample(ts, s)),
            Record::Event(ev) => self.event(ts, ev),
            Record::Wifi(w) => (Section::Wifi, self.station(ts, w)),
            Record::Survey { iface, entries } => (Section::Wifi, Obj::new(ts, "survey").put("iface", iface).put("entries", entries).done()),
            Record::ChannelLoad(c) => (Section::Wifi, Obj::new(ts, "channel_load").put("value", c).done()),
            Record::Scan(s) => (Section::Scan, self.scan(ts, s)),
            Record::Host(h) => (Section::Host, numbers(Obj::new(ts, "host"), h).put("wifi_power_save", &h.wifi_power_save).done()),
            Record::Router(r) => (Section::Host, numbers(Obj::new(ts, "router"), r).done()),
            Record::Lan(l) => (Section::Host, numbers(Obj::new(ts, "lan"), l).put("iface", &l.iface).done()),
            Record::Counters(c) => (Section::Counters, counters(ts, c)),
            Record::Speed(_) | Record::Heartbeat { .. } => return None,
            other => (Section::Host, bare(ts, other, "type")),
        })
    }

    fn station(&self, ts: DateTime<Utc>, w: &WifiStation) -> Value {
        Obj::new(ts, "wifi")
            .put("iface", &w.iface)
            .put("connected", w.connected)
            .put("bssid", self.ap_name(w.bssid.as_ref()))
            .put("freq_mhz", w.freq_mhz)
            .put("channel", w.channel)
            .put("width_mhz", w.width_mhz)
            .put("signal_dbm", w.signal_dbm)
            .put("signal_avg_dbm", w.signal_avg_dbm)
            .put("tx_bitrate_mbps", w.tx_bitrate_mbps)
            .put("rx_bitrate_mbps", w.rx_bitrate_mbps)
            .put("tx_retries", w.tx_retries)
            .put("tx_failed", w.tx_failed)
            .put("beacon_loss", w.beacon_loss)
            .put("connected_s", w.connected_s)
            .put("power_save", w.power_save)
            .done()
    }

    fn scan(&mut self, ts: DateTime<Utc>, s: &ScanReport) -> Value {
        let bss: Vec<Value> = s
            .bss
            .iter()
            .map(|b| {
                let mut o = Map::new();
                o.insert("bssid".into(), Value::String(self.scan_name(&b.bssid)));
                let rest = Obj(Map::new())
                    .put("freq_mhz", b.freq_mhz)
                    .put("channel", b.channel)
                    .put("width_mhz", b.width_mhz)
                    .put("signal_dbm", b.signal_dbm)
                    .put("seen_ms_ago", b.seen_ms_ago)
                    .put("associated", b.associated)
                    .put("security", &b.security)
                    .put("wps", b.wps)
                    .put("pmf", &b.pmf)
                    .put("bss_load_stations", b.bss_load_stations)
                    .put("bss_load_util_255", b.bss_load_util_255);
                o.extend(rest.0);
                Value::Object(o)
            })
            .collect();
        Obj::new(ts, "scan").put("iface", &s.iface).put("fresh", s.fresh).put("reason", &s.reason).put("bss", bss).done()
    }

    fn event(&self, ts: DateTime<Utc>, ev: &EventKind) -> (Section, Value) {
        let o = |ty: &str| Obj::new(ts, ty);
        let v = match ev {
            EventKind::Start { version, gap_s, .. } => o("start").put("version", version).put("gap_s", gap_s),
            EventKind::Stop { .. } => o("stop"),
            EventKind::StateChange { iface, from, to, prev_duration_s } => {
                o("state_change").put("iface", iface).put("from", from).put("to", to).put("prev_duration_s", prev_duration_s)
            }
            // The event as stored: it holds the pairs of the two verdicts (`verdict_stored`), and no private data.
            EventKind::VerdictChange { host_stalled, .. } => o("verdict_change").put_event(ev).put("host_stalled", host_stalled),
            EventKind::LinkChange { iface, from, to } => o("link_change").put("iface", iface).put("from", link(from)).put("to", link(to)),
            EventKind::Roam { iface, from_bssid, to_bssid, not_before } => o("roam")
                .put("iface", iface)
                .put("from_bssid", self.ap_name(from_bssid.as_ref()))
                .put("to_bssid", self.ap_name(to_bssid.as_ref()))
                .put("not_before", not_before),
            EventKind::ChannelChange { iface, from_mhz, to_mhz, not_before } => {
                o("channel_change").put("iface", iface).put("from_mhz", from_mhz).put("to_mhz", to_mhz).put("not_before", not_before)
            }
            EventKind::ClockJump { wall_delta_s, mono_delta_s } => {
                o("clock_jump").put("wall_delta_s", wall_delta_s).put("mono_delta_s", mono_delta_s)
            }
            EventKind::SuspendGap { secs } => o("suspend_gap").put("secs", secs),
            EventKind::DroppedRecords { count } => o("dropped_records").put("count", count),
            EventKind::TaskRestart { task, .. } => o("task_restart").put("task", task),
            EventKind::DiskPressure { free_bytes, mode } => o("disk_pressure").put("free_bytes", free_bytes).put("mode", mode),
            EventKind::Note { .. } => o("note"),
            EventKind::Reconnect { iface, bssid, not_before } => {
                o("reconnect").put("iface", iface).put("bssid", self.ap_name(bssid.as_ref())).put("not_before", not_before)
            }
            EventKind::WifiDisconnect { iface, bssid, reason_code, by_ap, timed_out, .. } => o("wifi_disconnect")
                .put("iface", iface)
                .put("bssid", self.ap_name(bssid.as_ref()))
                .put("reason_code", reason_code)
                .put("by_ap", by_ap)
                .put("timed_out", timed_out),
            EventKind::HostAlert { alert, iface, cause, .. } => o("host_alert").put("alert", alert).put("iface", iface).put("cause", cause),
            EventKind::Security { detector, severity, iface, .. } => {
                o("security").put("detector", detector).put("severity", severity).put("iface", iface)
            }
            EventKind::NetworkInfo { .. } => o("network_info"),
            EventKind::NetworkChange(_) => o("network_change"),
            EventKind::Rtnl(r) => rtnl(o("rtnl"), r),
            EventKind::DhcpLease(d) => lease(o("dhcp_lease"), d),
            EventKind::Uevent(u) => uevent(o("uevent"), u),
            EventKind::Retention(r) => retention(o("retention"), r),
            EventKind::LogFact(f) => return (Section::LogFacts, log_fact(o("log_fact"), f).done()),
            EventKind::Readiness { level } => o("readiness").put("level", level),
            EventKind::PathTrace(p) => self.path_trace(o("path_trace"), p),
            // Task 0428 (ADR 0018 D5 table): `mark_id` and time only; the note is person text.
            EventKind::Mark(m) => o("mark").put("mark_id", &m.id).put("at", m.at),
            EventKind::Manager(m) => manager(o("manager"), m),
            // Codes only: a name or a reason that this version does not know was dropped or read as `other`.
            EventKind::Signals(s) => o("signals").put("platform", s.platform).put("given", &s.given).put("missing", &s.missing),
            EventKind::Pmtu(p) => o("pmtu")
                .put("iface", &p.iface)
                .put("trigger", p.trigger)
                .put("target_role", p.target_role)
                .put("sizes", &p.sizes)
                .put("error", p.error.as_deref().map(probe_error)),
            other => return (Section::Events, bare(ts, other, "kind")),
        };
        (Section::Events, v.done())
    }
}

impl Redactor {
    /// A trace with roles for addresses (spec path-trace §6.1): the target is `internet`, a public
    /// hop is its `pubN` name, every other hop address is left out (the class stays).
    fn path_trace(&self, o: Obj, p: &PathTrace) -> Obj {
        let hops: Vec<Value> = p
            .hops
            .iter()
            .map(|h| {
                let alias =
                    h.addr.filter(|_| h.class == HopClass::Public).map(|a| self.pubs.get(&a).cloned().unwrap_or_else(|| "pub?".into()));
                Obj(Map::new())
                    .put("ttl", h.ttl)
                    .put("class", h.class)
                    .put("addr", alias)
                    .put("sent", h.sent)
                    .put("answered", h.answered)
                    .put("kind", h.kind)
                    .put("rtt_ms", h.rtt_ms)
                    .put("other", h.other)
                    .done()
            })
            .collect();
        o.put("iface", &p.iface)
            .put("trigger", p.trigger)
            .put("onset", p.onset)
            .put("state", p.state)
            .put("target", "internet")
            .put("stop", p.stop)
            .put("duration_ms", p.duration_ms)
            .put("hops", hops)
            .put("error", p.error.as_deref().map(probe_error))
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

fn counters(ts: DateTime<Utc>, c: &crate::model::RunCounters) -> Value {
    let links: Vec<Value> = c.links.iter().map(|l| numbers(Obj(Map::new()), l).put("iface", &l.iface).done()).collect();
    Obj::new(ts, "counters").put("secs", c.secs).put("links", links).put("host", numbers(Obj(Map::new()), &c.host).done()).done()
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

/// The role of a DNS server address: the gateway of the path, else the lease role of its scope
/// (`HostRole::of_scope`, task 0486 r3): `dns_public`, `lan` or `reserved`.
fn dns_role(server: Ipv4Addr, gateway: Option<Ipv4Addr>) -> &'static str {
    if Some(server) == gateway {
        return "dns_router";
    }
    match HostRole::of_scope(Ipv4Scope::of(server)) {
        HostRole::Public => "dns_public",
        HostRole::Lan => "lan",
        _ => "reserved",
    }
}

fn probe(p: Option<&ProbeResult>, gateway: Option<Ipv4Addr>) -> Option<Value> {
    p.map(|p| {
        Obj(Map::new())
            .put("ok", p.ok)
            .put("rtt_ms", p.rtt_ms)
            .put("err", &p.err)
            .put("server", p.server.map(|s| dns_role(s, gateway)))
            .done()
    })
}

fn sample(ts: DateTime<Utc>, s: &Sample) -> Value {
    // Without a read link the gateway is not known: a DNS server then gets the role of its scope.
    let gw = s.link.as_ref().and_then(|l| l.gateway);
    Obj::new(ts, "sample")
        .put("t", s.t)
        .put("iface", &s.iface)
        .put("role", s.role)
        .put("state", s.state)
        .put_read("link", s.link.as_ref().map(link))
        .put("gw", probe(s.gw.as_ref(), gw))
        .put("isp", probe(s.isp.as_ref(), gw))
        .put("net", &s.net)
        .put("tcp", &s.tcp)
        .put("dns", probe(s.dns.as_ref(), gw))
        .put("dns_class", s.dns_class)
        .put("dns_answer", s.dns_answer)
        .put("dns_used", s.dns_used)
        .put_read("rx_delta", s.rx_delta)
        .put_read("tx_delta", s.tx_delta)
        .put("speedtest_active", s.speedtest_active)
        .put("overrun", s.overrun)
        .put("scan_active", s.scan_active)
        .put("freq_mhz", s.freq_mhz)
        .put("pkt_delta", s.pkt_delta)
        .done()
}

fn host_role(h: &LeaseHost) -> Value {
    Obj(Map::new()).put("role", h.role).done()
}

fn lease(o: Obj, d: &DhcpLeaseEvent) -> Obj {
    let info = d.lease.as_ref().map(|l| {
        Obj(Map::new())
            .put("source", l.source)
            .put("server", l.server.as_ref().map(host_role))
            .put("dns", l.dns.iter().map(host_role).collect::<Vec<_>>())
            .put("start", l.start)
            .put("lease_s", l.lease_s)
            .put("renew_s", l.renew_s)
            .put("rebind_s", l.rebind_s)
            .done()
    });
    o.put("iface", &d.iface)
        .put("lease", info)
        .put("changed", &d.changed)
        .put("prev_server", d.prev_server.as_ref().map(host_role))
        .put("not_seen", d.not_seen)
}

fn rtnl(o: Obj, r: &crate::model::RtnlEvent) -> Obj {
    o.put("change", r.change)
        .put("iface", &r.iface)
        .put("family", r.family)
        .put("gateway_mac_hash", &r.gateway_mac_hash)
        .put("lost", r.lost)
}

fn uevent(o: Obj, u: &crate::model::UeventEvent) -> Obj {
    o.put("action", u.action).put("subsystem", u.subsystem).put("iface", &u.iface).put("driver", &u.driver).put("lost", u.lost)
}

/// A signal of a network manager (task 0426): codes only. A code word that this version does not
/// know was read as `other`, so no text of the line is copied; `iface` as in every other line.
fn manager(o: Obj, m: &ManagerEvent) -> Obj {
    o.put("source", m.source)
        .put("change", m.change)
        .put("iface", &m.iface)
        .put("role", m.role)
        .put("new_state", m.new_state)
        .put("old_state", m.old_state)
        .put("reason", m.reason)
        .put("disconnect_reason", m.disconnect_reason)
        .put("state", m.state)
        .put("why", m.why)
        .put("lost", m.lost)
}

/// The socket error codes that a trace or a Path MTU probe can store (lw-sense: `probe::err_code`,
/// `probe::icmp::echo_detailed`, `probe::trace`). A code that is new there is `other` in a bundle
/// until it is in this list.
const PROBE_ERRORS: [&str; 13] = [
    "timeout",
    "unreachable",
    "net_down",
    "no_device",
    "permission",
    "refused",
    "no_addr",
    "fd_limit",
    "bind_failed",
    "socket_failed",
    "send_failed",
    "recv_failed",
    "emsgsize",
];

/// The `error` of a stored line is text: a bundle holds it only when it is a known code word.
fn probe_error(code: &str) -> &'static str {
    PROBE_ERRORS.into_iter().find(|c| *c == code).unwrap_or("other")
}

fn retention(o: Obj, r: &crate::model::RetentionEvent) -> Obj {
    o.put("clock", r.clock)
        .put("since", r.since)
        .put("until", r.until)
        .put("ahead_days", r.ahead_days)
        .put("age_backlog_days", r.age_backlog_days)
        .put("over_budget_bytes", r.over_budget_bytes)
}

fn log_fact(o: Obj, f: &crate::model::LogFact) -> Obj {
    o.put("template", f.template)
        .put("at", f.at)
        .put("driver", &f.driver)
        .put("iface", &f.iface)
        .put("role", f.role)
        .put("reason_code", f.reason_code)
        .put("why", f.why)
}
