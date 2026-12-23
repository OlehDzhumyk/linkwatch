//! The bundle rules of the events: one allow-list per `EventKind` (the parent module has the rules
//! for names and addresses). An event kind with no rule is copied as `{ts, type}` only.

use super::{Obj, Redactor, Section, bare, link};
use crate::model::{DhcpLeaseEvent, EventKind, HopClass, LeaseHost, ManagerEvent, PathTrace};
use chrono::{DateTime, Utc};
use serde_json::{Map, Value};

impl Redactor {
    pub(super) fn event(&self, ts: DateTime<Utc>, ev: &EventKind) -> (Section, Value) {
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
