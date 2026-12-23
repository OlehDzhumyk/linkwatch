//! The bundle rules of the records: one allow-list per record type (the parent module has the rules
//! for names and addresses). A record type with no rule is copied as `{ts, type}` only.

use super::{Obj, Redactor, Section, bare, link, numbers};
use crate::model::{Envelope, HostRole, Ipv4Scope, ProbeResult, Record, Sample, ScanReport, WifiStation};
use chrono::{DateTime, Utc};
use serde_json::{Map, Value};
use std::net::Ipv4Addr;

impl Redactor {
    pub(super) fn copy(&mut self, e: &Envelope) -> Option<(Section, Value)> {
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
}

fn counters(ts: DateTime<Utc>, c: &crate::model::RunCounters) -> Value {
    let links: Vec<Value> = c.links.iter().map(|l| numbers(Obj(Map::new()), l).put("iface", &l.iface).done()).collect();
    Obj::new(ts, "counters").put("secs", c.secs).put("links", links).put("host", numbers(Obj(Map::new()), &c.host).done()).done()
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
