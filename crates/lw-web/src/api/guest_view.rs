//! What a reader that is not the owner may see of a stored line (task 0483 f1, ADR 0017): a
//! `path_trace` event loses its hop addresses, and a `mark` event its note (task 0428, design
//! canary-mark-and-stats §1.2 rule 2). A sample or a `link_change` event loses the host's global
//! IPv6 address and the IPv6 gateway (task 0462: the address holds the home's delegated prefix).
//! Task 0540 f1: they lose the IPv4 address and the gateway too; a value that is there becomes
//! `0.0.0.0`, so "has an address" stays. A trace loses its target, a speed result the address in
//! its URL and error, the start check card the addresses in its lines (f4, f10).
//! A `dhcp_lease` event loses the addresses of its servers (task 0486: they name the ISP as the
//! trace hops do); the roles stay. A sample loses the DNS server address, a Wi-Fi station and a
//! scan their SSIDs and BSSIDs, a router sample its model, a roam, reconnect or Wi-Fi disconnect
//! event its BSSIDs, a `note` event its text, a `security` event its detail, and the network
//! fingerprint (a `network_info` event and `session.network` of `/api/status`) its gateway
//! address and MAC, BSSIDs and ISP hop (task 0486 r2 to r4, owner decision "strip now": they
//! name the home, the ISP or the router).
//! The owner keeps them (the ISP hop is shown to the owner already). Used by `/api/events`,
//! `/api/sessions/{id}/events`, the `/api/live` feed, `/api/status` and `/api/scan`.
//!
//! Task 0491: the routes that read whole sessions (report, export, summary, session list, support
//! pack, compare, evidence, router audit and advice) give a reader that is not the owner a copy
//! too. Two kinds of rule: a field rule per record type for a value with no fixed form (an owner
//! note, a router model, an SSID), and one form rule for free text ([`scrub_text`]): every IPv4
//! or IPv6 address, every MAC or BSSID and every SSID becomes `[hidden]`, also in a field
//! that is added later and in text of an older writer. The table of every route and field: the
//! report of task 0491.
//!
//! Task 0840: no copy holds the name of a place, a session label or the point in a session id. The
//! mapping is in `guest_names`; its rule for free text runs in each JSON body here.
//!
//! Every record type (`guest_view/records.rs`), event kind (`guest_view/events.rs`) and response field
//! (below) is named, with no `_` arm (tasks 0486, 0491): a new kind or field does not compile until it
//! is decided there. **To add a field of a record or an event** (task 0751): the build stops in
//! those two files until you name it.
//! 1. A number, a flag, a time or a code of ours that a guest may see: write `field: _`. It goes
//!    out as stored.
//! 2. A value that names the home, a person, a device or the ISP (an address, a network name, a
//!    hash, an identifier): name the field and clear it, with a short reason.
//! 3. A free text or a map with free keys: clear it, or drop the entries that [`holds_private`]
//!    finds.
//! 4. Decide the same field in `crates/lw-store/src/evidence/redact/`, and add it to a test of both.
//!
//! Never write `..` or a `(_)` arm for a value with fields: then the build does not stop.

mod cpu;
mod events;
mod records;
mod transport;

use super::guest_names::{GuestNames, Reader};
use crate::Role;
use crate::live::LiveSnapshot;
use crate::model::verdict_stored::InFull;
use crate::model::{
    AdapterId, Envelope, Link6, LinkState, NetworkFingerprint, PathTarget, RouterSample, Sample, ScanReport, SessionMeta, SpeedResult,
    WifiStation,
};
use crate::start_check::{FirstRun, StartCheck, StartCheckItem, StartCheckLine};
use axum::response::IntoResponse;
use records::{drop_network_ids, strip, strip_router, strip_sample, strip_scan, strip_speed};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

pub(crate) use super::guest_places::{strip_control, strip_plan, strip_site};
#[cfg(feature = "router-audit")]
pub(crate) use super::guest_sessions::strip_audit;
pub(crate) use super::guest_sessions::{
    pack_opts, report_body, strip_compare, strip_report, strip_session, strip_session_entry, strip_summary,
};

/// `env` as `reader` may see it. No copy when nothing is taken away.
pub(crate) fn for_role<'a>(env: &'a Envelope, reader: &Reader) -> Cow<'a, Envelope> {
    let Some(names) = reader.names() else { return Cow::Borrowed(env) };
    let mut out = env.clone();
    let Envelope {
        v: _,       // the version of the format
        run: _,     // a random identifier of one run of the service: it names no place and no device
        seq: _,     // a count of lines
        ts: _,      // the time of the line
        mono_ns: _, // the time since the start of the host
        rec,
    } = &mut out;
    strip(rec, names);
    if out == *env { Cow::Borrowed(env) } else { Cow::Owned(out) }
}

/// `v` as a reader that is not the owner may see it, with `strip` applied; `None`: as stored.
fn copy_for<T: Clone + PartialEq>(v: &T, role: Role, strip: impl Fn(&mut T)) -> Option<T> {
    if role == Role::Owner {
        return None;
    }
    let mut out = v.clone();
    strip(&mut out);
    (out != *v).then_some(out)
}

/// The last sample of a path as a reader that is not the owner may see it; `None`: as stored.
pub(crate) fn sample_for(s: &Sample, role: Role) -> Option<Sample> {
    copy_for(s, role, strip_sample)
}

/// A speed result as a reader that is not the owner may see it (task 0540 f10); `None`: as stored.
pub(crate) fn speed_for(r: &SpeedResult, role: Role) -> Option<SpeedResult> {
    copy_for(r, role, strip_speed)
}

/// The start check card of `/api/status` for `role` (task 0540 f4): its lines name the host and
/// the gateway address. Another reader gets the form rule on every text; the codes stay.
pub(crate) fn first_run_for(mut run: Option<FirstRun>, role: Role) -> Option<FirstRun> {
    if role != Role::Owner {
        run.iter_mut().filter_map(|r| r.check.as_mut()).for_each(strip_check);
    }
    run
}

fn strip_check(c: &mut StartCheck) {
    let StartCheck { level: _, at: _, items, lines } = c;
    for StartCheckItem { code: _, spoils, evidence, fix, blocking: _ } in items {
        [spoils, evidence, fix].into_iter().for_each(scrub_in_place);
    }
    for StartCheckLine { level: _, name: _, detail, fix } in lines {
        scrub_in_place(detail);
        fix.iter_mut().for_each(scrub_in_place);
    }
}

/// The copies of the live state that `/api/status` and `/api/scan` give to `role` in place of the
/// stored values, by path name. Empty for the owner and where nothing is taken away.
#[derive(Default)]
pub(crate) struct LiveCopies {
    pub last: BTreeMap<String, Sample>,
    pub wifi: BTreeMap<String, WifiStation>,
    pub scan: BTreeMap<String, ScanReport>,
    pub router: Option<RouterSample>,
    /// `session` of the status.
    pub meta: Option<SessionMeta>,
}

/// Whether `role` gets the guest copy of the data: every role but the owner. The one source of
/// `StatusResponse.guest` (task 0550).
pub(crate) fn is_guest(role: Role) -> bool {
    !role.owner()
}

impl LiveCopies {
    pub(crate) fn of(snap: &LiveSnapshot, reader: &Reader) -> Self {
        let Some(names) = reader.names() else { return Self::default() };
        let role = Role::View; // each role but the owner gets the same copy
        Self {
            last: by_name(&snap.ifaces, |i| i.last.as_ref().and_then(|s| sample_for(s, role))),
            wifi: by_name(&snap.ifaces, |i| i.wifi.as_ref().and_then(|w| copy_for(w, role, drop_network_ids))),
            scan: by_name(&snap.last_scan, |r| copy_for(r, role, strip_scan)),
            router: snap.router.as_ref().and_then(|r| copy_for(r, role, strip_router)),
            meta: snap.session.as_ref().and_then(|m| copy_for(m, role, |m| strip_meta(m, names))),
        }
    }
}

/// The values that `copy` gives, by the name of their path.
fn by_name<S, T>(m: &BTreeMap<String, S>, copy: impl Fn(&S) -> Option<T>) -> BTreeMap<String, T> {
    m.iter().filter_map(|(n, v)| copy(v).map(|c| (n.clone(), c))).collect()
}

pub(super) fn scrub_in_place(text: &mut String) {
    if let Cow::Owned(t) = scrub_text(text) {
        *text = t;
    }
}

/// The meta of a session (task 0491): the owner note (free text: it may name a place or a person),
/// the addresses of the network and of each path, the SSID of a path. The config gets the form
/// rule. The label goes; the point and the session id become those of `names` (task 0840). The signal
/// set stays: it holds codes only (task 0626). Of an adapter the driver, the bus, the numbers and the antennas
/// stay; the kernel release and the driver version do not: they tell which holes this host has (task 0662).
pub(super) fn strip_meta(m: &mut SessionMeta, names: &GuestNames) {
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let SessionMeta {
        v: _, session, started: _, host: _, version: _, point, label, note, config, host_id: _, tz_offset_s: _,
        clock_synced: _, network, targets, signals: _, adapters
    } = m;
    (*label, *note) = (None, None);
    *session = names.session_id(session);
    point.iter_mut().for_each(|p| *p = names.place(p).into());
    names.hide_value(config);
    scrub_value(config);
    network.iter_mut().for_each(drop_network_addresses);
    for t in targets {
        let PathTarget { iface: _, role: _, gateway_ip, gateway_mac, subnet: _, ssid } = t;
        (*gateway_ip, *gateway_mac, *ssid) = (None, None, None);
    }
    for a in adapters {
        #[rustfmt::skip] // One line per few fields: the size rule counts lines.
        let AdapterId {
            iface: _, since: _, kernel, driver: _, driver_version, bus: _, vendor: _, device: _, antennas: _
        } = a;
        (*kernel, *driver_version) = (None, None);
    }
}

/// The gateway address and MAC, the BSSIDs and the ISP hop. The subnet stays: a LAN prefix that
/// many homes share.
fn drop_network_addresses(f: &mut NetworkFingerprint) {
    let NetworkFingerprint { gateway_ip, gateway_mac, subnet: _, bssids, isp_hop } = f;
    (*gateway_ip, *gateway_mac, *isp_hop) = (None, None, None);
    bssids.clear();
}

/// Every IPv6 address of the link goes. The flag of a failed DAD stays: it is an observer fact. The
/// IPv4 address and the gateway become `0.0.0.0` when they are there (task 0540 f1): a guest still
/// sees whether the path has an address. The link flags, the prefix length and the byte counts stay.
fn hide_addresses(l: &mut LinkState) {
    let LinkState { present: _, up: _, carrier: _, ipv4, prefix_len: _, gateway, rx_bytes: _, tx_bytes: _, v6 } = l;
    let Link6 { ipv6, ipv6_dad_failed: _, gateway6 } = v6;
    (*ipv6, *gateway6) = (None, None);
    for a in [ipv4, gateway].into_iter().flatten() {
        *a = Ipv4Addr::UNSPECIFIED;
    }
}

// ---------- the form rule for free text (task 0491) ----------

/// `s` with every IPv4 or IPv6 address, every MAC or BSSID and every SSID replaced by `[hidden]`:
/// the one masker of free text, `lw_model::mask_text` (task 0492).
pub(crate) fn scrub_text(s: &str) -> Cow<'_, str> {
    lw_model::mask_text(s, lw_model::Audience::Guest)
}

/// Whether the form rule hides a part of `text`. An interface name made from a MAC does not count:
/// it leaves the host under its alias ([`alias_names`]).
fn holds_private(text: &str) -> bool {
    matches!(scrub_text(&lw_model::alias_mac_names(text)), Cow::Owned(_))
}

/// [`scrub_text`] on every string of `v`. An object key that is an address goes with its value
/// (`dns_servers` of a report is keyed by the server address). A key made from a MAC-form interface
/// name stays under its alias ([`alias_names`]): a `summary.json` map is keyed by the path
/// (review 0518 r1 f1). A key that holds more private data than that goes with its value.
pub(crate) fn scrub_value(v: &mut serde_json::Value) {
    use serde_json::Value;
    match v {
        Value::String(s) => scrub_in_place(s),
        Value::Array(a) => a.iter_mut().for_each(scrub_value),
        Value::Object(m) => {
            rekey(m, |k| (!holds_private(k)).then(|| lw_model::alias_mac_names(k).into_owned()));
            m.values_mut().for_each(scrub_value);
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// The keys of `m` as `shown` gives them; `None` drops the entry. Two keys that become one: the
/// first in key order stays (an alias is one word for each kind, so two adapters of one kind
/// share it, as in the support pack: the one word cannot tell them apart).
fn rekey(m: &mut serde_json::Map<String, serde_json::Value>, shown: impl Fn(&str) -> Option<String>) {
    for (k, v) in std::mem::take(m) {
        if let Some(key) = shown(&k) {
            m.entry(key).or_insert(v);
        }
    }
}

/// A guest reads a MAC-form interface name (`wlx<MAC>`) as its alias wherever it stands (task
/// 0527): the one walk of a JSON value lives in `lw-model` (review 0545 f1).
pub(crate) use lw_model::alias_names;

/// `v` as JSON for `reader` in a live route (status, minutes, scan, events, site, plan): as it is for
/// the owner; another reader gets the names of [`GuestNames::hide`] and the aliases of
/// [`alias_names`], and no other change (the form rule of [`json_for`] would hide the subnet that
/// these routes show).
pub(crate) fn aliased_json_for<T: serde::Serialize>(v: &T, reader: &Reader) -> axum::response::Response {
    let Some(names) = reader.names() else { return super::json_body(v) };
    match serde_json::to_value(v) {
        Ok(mut value) => {
            names.hide_value(&mut value);
            alias_names(&mut value);
            super::json_body(&value)
        }
        Err(e) => super::internal(e).into_response(),
    }
}

/// An envelope of the live feed as JSON `data` of `reader`: [`for_role`] and, for a reader that is
/// not the owner, [`GuestNames::hide`] and [`alias_names`]. The owner gets the line as it was.
pub(crate) fn feed_event(env: &Envelope, reader: &Reader) -> Option<axum::response::sse::Event> {
    let seen = for_role(env, reader);
    let event = axum::response::sse::Event::default();
    let Some(names) = reader.names() else { return event.json_data(InFull(&seen)).ok() };
    let mut value = serde_json::to_value(InFull(&seen)).ok()?;
    names.hide_value(&mut value);
    alias_names(&mut value);
    event.json_data(&value).ok()
}

// ---------- the copies of the session routes (task 0491) ----------

/// `v` as JSON for `reader`: as it is for the owner; with [`GuestNames::hide`] and the form rule on
/// every string for another reader. An object key stays: it is a word of ours.
pub(crate) fn json_for<T: serde::Serialize>(v: &T, reader: &Reader) -> axum::response::Response {
    let Some(names) = reader.names() else { return super::json_body(v) };
    match serde_json::to_value(v) {
        Ok(mut value) => {
            // The names first: the form rule can cut a part out of a name.
            names.hide_value(&mut value);
            scrub_value(&mut value);
            super::json_body(&value)
        }
        Err(e) => super::internal(e).into_response(),
    }
}

/// A whole text (Markdown, HTML) for `reader`, with the form rule. The names are not hidden here: a
/// label can be a word of the page (`table`, `style`). The values that the text is made of lose them
/// before (`strip_session`, `strip_report`).
pub(crate) fn text_for(text: String, reader: &Reader) -> String {
    if reader.owner() { text } else { scrub_text(&text).into_owned() }
}

/// The answer that `make` builds for `reader`. The copy for a guest walks the whole body, so it does not
/// run on an async thread.
pub(crate) async fn answer(reader: &Reader, make: impl FnOnce() -> axum::response::Response + Send + 'static) -> axum::response::Response {
    if reader.owner() {
        return make();
    }
    tokio::task::spawn_blocking(make).await.unwrap_or_else(|e| super::stopped(&e).into_response())
}

/// An evidence body (`v`) for `reader`: as it is for the owner. Another reader gets the alias of
/// every interface name made from a MAC ([`alias_names`]: an `iface` field, the names of `paths`,
/// any other string or key; a bundle of a writer before task 0486 keeps them, review 0491 r1 f3),
/// then [`json_for`].
pub(crate) fn evidence_for<T: serde::Serialize>(v: &T, reader: &Reader) -> axum::response::Response {
    if reader.owner() {
        return super::json_body(v);
    }
    match serde_json::to_value(v) {
        Ok(mut value) => {
            alias_names(&mut value);
            json_for(&value, reader)
        }
        Err(e) => super::internal(e).into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::events::strip_event;
    use super::*;
    use crate::model::{EventKind, Platform, Signal, SignalMissing, SignalSet};

    /// Task 0626: a guest sees which signals a session lacks, in the meta and in the event.
    #[test]
    fn a_guest_sees_the_signal_set() {
        let set = SignalSet {
            platform: Platform::Macos,
            given: [Signal::Link].into(),
            missing: [(Signal::WifiId, SignalMissing::Permission)].into(),
        };
        let mut ev = EventKind::Signals(set.clone());
        strip_event(&mut ev, &GuestNames::default());
        assert_eq!(ev, EventKind::Signals(set.clone()));
        let mut meta = SessionMeta { signals: Some(set.clone()), ..crate::test_util::meta_at("s", None, chrono::DateTime::UNIX_EPOCH) };
        strip_meta(&mut meta, &GuestNames::default());
        assert_eq!(meta.signals, Some(set));
    }

    /// Task 0662: of an adapter a guest gets the driver, the bus, the numbers, the antennas and the
    /// path by its alias; no kernel release and no driver version.
    #[test]
    fn a_guest_sees_the_model_of_an_adapter_only() {
        let stored = serde_json::json!({
            "iface": "wlx020000000001", "since": "2026-12-01T00:00:00Z", "kernel": "6.8.0-1-test", "driver": "mt7921u",
            "driver_version": "1.2", "bus": "usb", "vendor": "0e8d", "device": "7961", "antennas": 2
        });
        let mut meta = SessionMeta {
            adapters: vec![serde_json::from_value(stored).unwrap()],
            ..crate::test_util::meta_at("s", None, chrono::DateTime::UNIX_EPOCH)
        };
        strip_meta(&mut meta, &GuestNames::default());
        let mut seen = serde_json::to_value(&meta).unwrap();
        alias_names(&mut seen);
        let want = serde_json::json!({
            "iface": "wifi-usb", "since": "2026-12-01T00:00:00Z", "driver": "mt7921u", "bus": "usb", "vendor": "0e8d",
            "device": "7961", "antennas": 2
        });
        assert_eq!(seen["adapters"], serde_json::json!([want]));
    }
}
