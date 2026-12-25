//! The bundle rules of the events: one allow-list per `EventKind` (the parent module has the
//! shared rules for names and addresses, and says how to add a field). Every kind and every field is
//! named, with no `_` arm and no `..`.

use super::{Obj, Redactor, Section, codes, link};
use crate::model::{
    DhcpLeaseEvent, EventKind, EvidenceLevelEvent, HopClass, LateReply, LeaseHost, LeaseInfo, LogFact, ManagerEvent, Mark, NetworkChange,
    PathTrace, PmtuEvent, PmtuSize, PublicAddrEvent, RadioNoticeEvent, ReaderStateEvent, ReplyTtl, RetentionEvent, RouterFactsEvent,
    RtnlEvent, SignalSet, TraceHop, UeventEvent,
};
use chrono::{DateTime, Utc};
use serde_json::Value;

impl Redactor {
    pub(super) fn event(&self, ts: DateTime<Utc>, ev: &EventKind) -> (Section, Value) {
        let o = |ty: &str| Obj::new(ts, ty);
        let v = match ev {
            // The boot ids name one boot of this host. The flag stands in their place: no clock could check the gap.
            EventKind::Start { version, gap_s, boot_id, prev_boot_id } => {
                let checked = prev_boot_id.as_deref().is_some_and(|prev| crate::restart_clock::same_boot(prev, boot_id));
                o("start").put("version", version).put("gap_s", gap_s).put_true("gap_unchecked", gap_s.is_some() && !checked)
            }
            EventKind::Stop { reason: _ } => o("stop"), // free text
            EventKind::StateChange { iface, from, to, prev_duration_s } => {
                o("state_change").put("iface", iface).put("from", from).put("to", to).put("prev_duration_s", prev_duration_s)
            }
            // As stored: a verdict can be two keys on disk, and only `verdict_stored` knows them.
            &EventKind::VerdictChange { from, to, prev_duration_s, host_stalled } => o("verdict_change")
                .put_event(&EventKind::VerdictChange { from, to, prev_duration_s, host_stalled })
                .put("host_stalled", host_stalled),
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
            EventKind::TaskRestart { task, error: _ } => o("task_restart").put("task", task), // `error` is free text
            EventKind::DiskPressure { free_bytes, mode } => o("disk_pressure").put("free_bytes", free_bytes).put("mode", mode),
            EventKind::Note { text: _ } => o("note"), // free text
            EventKind::Reconnect { iface, bssid, not_before } => {
                o("reconnect").put("iface", iface).put("bssid", self.ap_name(bssid.as_ref())).put("not_before", not_before)
            }
            // `reason` is text; its code stays.
            EventKind::WifiDisconnect { iface, bssid, reason_code, reason: _, by_ap, timed_out } => o("wifi_disconnect")
                .put("iface", iface)
                .put("bssid", self.ap_name(bssid.as_ref()))
                .put("reason_code", reason_code)
                .put("by_ap", by_ap)
                .put("timed_out", timed_out),
            // `detail` is free text, here and in the next kind.
            EventKind::HostAlert { alert, detail: _, iface, cause } => {
                o("host_alert").put("alert", alert).put("iface", iface).put("cause", cause)
            }
            EventKind::Security { detector, severity, iface, detail: _ } => {
                o("security").put("detector", detector).put("severity", severity).put("iface", iface)
            }
            EventKind::NetworkInfo { fingerprint: _ } => o("network_info"), // the whole value names the home network
            // Only the time: ADR 0018 D5 table.
            EventKind::NetworkChange(NetworkChange { iface: _, step: _ }) => o("network_change"),
            EventKind::Rtnl(r) => rtnl(o("rtnl"), r),
            EventKind::DhcpLease(d) => lease(o("dhcp_lease"), d),
            EventKind::Uevent(u) => uevent(o("uevent"), u),
            EventKind::Retention(r) => retention(o("retention"), r),
            EventKind::LogFact(f) => return (Section::LogFacts, log_fact(o("log_fact"), f).done()),
            EventKind::Readiness { level } => o("readiness").put("level", level),
            EventKind::PathTrace(p) => self.path_trace(o("path_trace"), p),
            // Task 0428 (ADR 0018 D5 table): `mark_id` and time only; the note is person text.
            EventKind::Mark(Mark { id, at, source: _, note: _, late: _ }) => o("mark").put("mark_id", id).put("at", at),
            EventKind::Manager(m) => manager(o("manager"), m),
            // Codes only: a name or a reason that this version does not know was dropped or read as `other`.
            EventKind::Signals(SignalSet { platform, given, missing }) => {
                o("signals").put("platform", platform).put("given", given).put("missing", missing)
            }
            EventKind::Pmtu(p) => pmtu(o("pmtu"), p),
            // The hash stands for one public address: two bundles of a session with the same hash
            // show the same address. The class alone waits for a reader that asks for it.
            EventKind::PublicAddr(PublicAddrEvent { iface: _, source: _, hash: _, class: _ }) => o("public_addr"),
            EventKind::ReaderState(r) => reader_state(o("reader_state"), r),
            EventKind::RadioNotice(n) => radio_notice(o("radio_notice"), n),
            EventKind::RouterFacts(f) => router_facts(o("router_facts"), f),
            EventKind::LateReply(l) => late_reply(o("late_reply"), l),
            EventKind::ReplyTtl(t) => reply_ttl(o("reply_ttl"), t),
            // Codes and a time. They belong into `levels` of the bundle (ADR 0018 D3), which no version fills yet.
            EventKind::EvidenceLevel(EvidenceLevelEvent { level: _, configured: _, until: _, why: _, not_met: _ }) => o("evidence_level"),
            // A kind of a newer version: nobody knows what is in it.
            EventKind::Unknown => o("unknown"),
        };
        (Section::Events, v.done())
    }
}

impl Redactor {
    /// A trace with roles for addresses (spec path-trace §6.1): the target is `internet`, a public
    /// hop is its `pubN` name, every other hop address is left out (the class stays).
    fn path_trace(&self, o: Obj, p: &PathTrace) -> Obj {
        let PathTrace { iface, trigger, onset, state, target: _, stop, duration_ms, hops, error } = p;
        o.put("iface", iface)
            .put("trigger", trigger)
            .put("onset", onset)
            .put("state", state)
            .put("target", "internet")
            .put("stop", stop)
            .put("duration_ms", duration_ms)
            .put("hops", hops.iter().map(|h| self.trace_hop(h)).collect::<Vec<_>>())
            .put("error", error.as_deref().map(codes::probe_error))
    }

    fn trace_hop(&self, h: &TraceHop) -> Value {
        let TraceHop { ttl, class, addr, sent, answered, kind, rtt_ms, other } = h;
        let alias = addr.filter(|_| *class == HopClass::Public).map(|a| self.pubs.get(&a).cloned().unwrap_or_else(|| "pub?".into()));
        Obj::part()
            .put("ttl", ttl)
            .put("class", class)
            .put("addr", alias)
            .put("sent", sent)
            .put("answered", answered)
            .put("kind", kind)
            .put("rtt_ms", rtt_ms)
            .put("other", other)
            .done()
    }
}

/// Task 0667. Codes, counts and a time: they say which values of the bundle nobody read.
fn reader_state(o: Obj, r: &ReaderStateEvent) -> Obj {
    let ReaderStateEvent { reader, iface, state, why, changes, since, left_out_ipv6, left_out_port } = r;
    o.put("reader", reader)
        .put("iface", iface)
        .put("state", state)
        .put("why", why)
        .put("changes", changes)
        .put("since", since)
        .put("left_out_ipv6", left_out_ipv6)
        .put("left_out_port", left_out_port)
}

/// Task 0649. Codes and counts: the kernel's address of the other side is never stored.
fn radio_notice(o: Obj, n: &RadioNoticeEvent) -> Obj {
    let RadioNoticeEvent { notice, iface, packets, of, lost } = n;
    o.put("notice", notice).put("iface", iface).put("packets", packets).put("of", of).put("lost", lost)
}

/// Task 0668: numbers and a place in the config; the address of the target is not in the event.
fn late_reply(o: Obj, l: &LateReply) -> Obj {
    let LateReply { iface, probe, index, tick, rtt_ms, left_out } = l;
    o.put("iface", iface).put("probe", probe).put("index", index).put("tick", tick).put("rtt_ms", rtt_ms).put("left_out", left_out)
}

/// Task 0668, as [`late_reply`].
fn reply_ttl(o: Obj, t: &ReplyTtl) -> Obj {
    let ReplyTtl { iface, probe, index, tick, ttl, before, left_out } = t;
    o.put("iface", iface)
        .put("probe", probe)
        .put("index", index)
        .put("tick", tick)
        .put("ttl", ttl)
        .put("before", before)
        .put("left_out", left_out)
}

/// Task 0687: only the path. A guest reads the same bundle, and an open firewall, a count of open ports or their
/// causes tell a stranger how to reach this home. The values are in the session.
fn router_facts(o: Obj, f: &RouterFactsEvent) -> Obj {
    let RouterFactsEvent {
        iface,
        nat: _,
        connection: _,
        idle_disconnect_s: _,
        port_rules: _,
        port_rules_at_least: _,
        ipv6_firewall: _,
        ipv6_pinholes: _,
        restart_number: _,
        no_value: _,
    } = f;
    o.put("iface", iface)
}

fn pmtu(o: Obj, p: &PmtuEvent) -> Obj {
    let PmtuEvent { iface, trigger, target_role, sizes, error } = p;
    o.put("iface", iface)
        .put("trigger", trigger)
        .put("target_role", target_role)
        .put("sizes", sizes.iter().map(pmtu_size).collect::<Vec<_>>())
        .put("error", error.as_deref().map(codes::probe_error))
}

fn pmtu_size(s: &PmtuSize) -> Value {
    let PmtuSize { size, sent, answered, local_emsgsize, frag_needed_mtu } = s;
    Obj::part()
        .put("size", size)
        .put("sent", sent)
        .put("answered", answered)
        .put_true("local_emsgsize", *local_emsgsize)
        .put("frag_needed_mtu", frag_needed_mtu)
        .done()
}

/// The role only: the address is of the DHCP server or of a DNS server.
fn host_role(h: &LeaseHost) -> Value {
    let LeaseHost { role, addr: _ } = h;
    Obj::part().put("role", role).done()
}

fn lease(o: Obj, d: &DhcpLeaseEvent) -> Obj {
    let DhcpLeaseEvent { iface, lease, changed, prev_server, not_seen } = d;
    o.put("iface", iface)
        .put("lease", lease.as_ref().map(lease_info))
        .put("changed", changed)
        .put("prev_server", prev_server.as_ref().map(host_role))
        .put("not_seen", not_seen)
}

fn lease_info(l: &LeaseInfo) -> Value {
    let LeaseInfo { source, server, dns, start, lease_s, renew_s, rebind_s } = l;
    Obj::part()
        .put("source", source)
        .put("server", server.as_ref().map(host_role))
        .put("dns", dns.iter().map(host_role).collect::<Vec<_>>())
        .put("start", start)
        .put("lease_s", lease_s)
        .put("renew_s", renew_s)
        .put("rebind_s", rebind_s)
        .done()
}

/// `gateway_mac_hash` stays on purpose: its random key lives for one listener run and is not
/// stored, so it says "the same device" in this run only.
fn rtnl(o: Obj, r: &RtnlEvent) -> Obj {
    let RtnlEvent { change, iface, family, gateway_mac_hash, lost } = r;
    o.put("change", change).put("iface", iface).put("family", family).put("gateway_mac_hash", gateway_mac_hash).put("lost", lost)
}

fn uevent(o: Obj, u: &UeventEvent) -> Obj {
    let UeventEvent { action, subsystem, iface, driver, lost } = u;
    o.put("action", action).put("subsystem", subsystem).put("iface", iface).put("driver", driver).put("lost", lost)
}

/// A signal of a network manager (task 0426): codes only. A code word that this version does not
/// know was read as `other`, so no text of the line is copied; `iface` as in every other line.
fn manager(o: Obj, m: &ManagerEvent) -> Obj {
    let ManagerEvent {
        source,
        change,
        iface,
        role,
        new_state,
        old_state,
        reason,
        disconnect_reason,
        auth_status,
        assoc_status,
        roam_ms,
        state,
        why,
        lost,
    } = m;
    o.put("source", source)
        .put("change", change)
        .put("iface", iface)
        .put("role", role)
        .put("new_state", new_state)
        .put("old_state", old_state)
        .put("reason", reason)
        .put("disconnect_reason", disconnect_reason)
        .put("auth_status", auth_status)
        .put("assoc_status", assoc_status)
        .put("roam_ms", roam_ms)
        .put("state", state)
        .put("why", why)
        .put("lost", lost)
}

/// `deleted` names other sessions, and a session name can hold a point. `ahead_at` is harmless, but
/// no reader of a bundle asked for it yet.
fn retention(o: Obj, r: &RetentionEvent) -> Obj {
    let RetentionEvent { clock, since, until, ahead_days, age_backlog_days, deleted: _, over_budget_bytes, ahead_at: _ } = r;
    o.put("clock", clock)
        .put("since", since)
        .put("until", until)
        .put("ahead_days", ahead_days)
        .put("age_backlog_days", age_backlog_days)
        .put("over_budget_bytes", over_budget_bytes)
}

fn log_fact(o: Obj, f: &LogFact) -> Obj {
    let LogFact { template, at, driver, iface, role, reason_code, why } = f;
    o.put("template", template)
        .put("at", at)
        .put("driver", driver)
        .put("iface", iface)
        .put("role", role)
        .put("reason_code", reason_code)
        .put("why", why)
}
