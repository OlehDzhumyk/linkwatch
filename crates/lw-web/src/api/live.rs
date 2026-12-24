//! Live tab: status, minute buckets, events, speed and scans. The minute history that is read
//! from session files: `live_history`. The SSE feed: `live_stream`.

use super::guest_names::Reader;
use super::guest_view::{LiveCopies, aliased_json_for, answer, first_run_for, is_guest, speed_for};
use super::iface_filter::IfaceFilter;
use super::live_history::{CachedMinutes, MinutesHistory, files_stamp, minutes_from_disk};
use super::{ApiResult, LimitQuery, MAX_SCAN_LINES, blocking, session_dir};
use crate::live::{AlertEntry, EVENTS_KEPT, IfaceStatus, LanPoint, LiveSnapshot, MINUTES_KEPT, MinuteBucket, Sighting};
use crate::model::daily_summary::DailyCanary;
use crate::model::{Envelope, HostSample, LanSample, NetworkFingerprint, RouterSample, ScanReport, SpeedResult, Verdict};
use crate::{AppState, FirstRun, Role};
use axum::extract::{Extension, Query, State};
use axum::response::Response;
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

const MAX_HOURS: u32 = (MINUTES_KEPT / 60) as u32;

/// `GET /api/status`: live state without the large arrays (minute buckets, events, speed, scans).
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct StatusResponse<'a> {
    pub now: DateTime<Utc>,
    /// The reader is not the owner: the server took the network values away (task 0550).
    pub guest: bool,
    pub session: Option<StatusSession<'a>>,
    pub started: Option<DateTime<Utc>>,
    pub verdict: Option<Verdict>,
    pub verdict_since: Option<DateTime<Utc>>,
    /// `verdict` is a layer that one path alone proves: the router itself is not excluded
    /// (ADR 0010; `LiveSnapshot::router_not_excluded`).
    pub router_not_excluded: bool,
    /// `verdict` shows the stall view: the measuring host stalled, and the layer is not confirmed
    /// as a network fault (task 0364; `LiveSnapshot::host_stall_caveat`).
    pub host_stalled: bool,
    pub ifaces: BTreeMap<&'a str, IfaceStatus<'a>>,
    pub dropped_records: u64,
    pub isp_hop: Option<std::net::Ipv4Addr>,
    pub events_count: usize,
    pub speed_count: usize,
    /// A site file is configured (`/api/site` answers).
    pub site: bool,
    pub host: Option<&'a HostSample>,
    pub router: Option<&'a RouterSample>,
    pub lan: Option<&'a LanSample>,
    /// The outage alert that is open, in every language of the alert text (task 0420).
    pub outage_alert: Option<&'a AlertEntry>,
    pub first_run: Option<FirstRun>,
    /// The canary health mark of the last tick (task 0461): `healthy: false` blames no network;
    /// `null`: unknown (the start check has not ended, or recorded nothing).
    pub canary: Option<&'a DailyCanary>,
}

/// Session metadata of the running session, without its config.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct StatusSession<'a> {
    pub v: u32,
    pub session: &'a str,
    pub started: DateTime<Utc>,
    pub host: &'a str,
    pub version: &'a str,
    pub point: Option<&'a str>,
    pub label: Option<&'a str>,
    pub note: Option<&'a str>,
    pub host_id: Option<&'a str>,
    pub tz_offset_s: Option<i32>,
    pub clock_synced: Option<bool>,
    pub network: Option<&'a NetworkFingerprint>,
}

/// `GET /api/minutes`: minute buckets per interface and LAN sweep points, oldest first.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct MinutesResponse<'a> {
    pub hours: u32,
    pub ifaces: &'a BTreeMap<String, Vec<MinuteBucket>>,
    pub lan: &'a [LanPoint],
    /// Older stream lines that were left out because the session is longer than
    /// `MAX_SCAN_LINES` lines per stream (the newest are kept). 0 when nothing was cut.
    pub cut_lines: u64,
    /// Stream lines of a newer session format: a newer linkwatch wrote them, and this version
    /// does not read them (docs/CONTRACTS.md, "Session format"). 0 for the live session in memory.
    pub newer_lines: u64,
}

/// `GET /api/events`: newest first.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct EventsResponse<'a> {
    #[serde(serialize_with = "super::events_in_full")]
    pub events: Vec<&'a Envelope>,
    /// The recent outage alerts and recoveries, newest first (task 0420; empty after a restart).
    pub alerts: Vec<&'a AlertEntry>,
}

/// `GET /api/speed`: newest first.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct SpeedResponse<'a> {
    pub speed: Vec<SpeedRow<'a>>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct SpeedRow<'a> {
    pub t: DateTime<Utc>,
    pub result: &'a SpeedResult,
}

/// `GET /api/scan`: last scan per interface.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ScanResponse<'a> {
    pub scan: BTreeMap<&'a str, ScanEntry<'a>>,
}

/// One interface's networks of the last scans with the channel and network the interface uses
/// now (task 0515).
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ScanEntry<'a> {
    /// The networks of the last scans, the newest values of each; `fresh` is the last scan's.
    pub report: &'a ScanReport,
    /// One entry for each network of `report.bss`, in the same order: its age and whether the
    /// last scan has it.
    pub sightings: &'a [Sighting],
    pub our_channel: Option<u32>,
    pub our_freq_mhz: Option<u32>,
    pub our_bssid: Option<&'a str>,
    pub our_ssid: Option<&'a str>,
}

/// Live state without the large arrays (minute buckets, events, speed, scans).
/// Serialised under the read lock from borrowed views: nothing large is copied.
pub(super) async fn status(State(st): State<AppState>, axum::Extension(role): axum::Extension<Role>) -> Response {
    let reader = Reader::of(&st, role).await;
    let of = reader.clone();
    answer(&reader, move || status_body(&st, role, &of)).await
}

fn status_body(st: &AppState, role: Role, reader: &Reader) -> Response {
    let has_site = st.site.is_some();
    st.live.read(|snap| {
        // Tasks 0462, 0486, 0491: a guest gets the live state without the values that `guest_view` strips.
        let g = LiveCopies::of(snap, reader);
        let body = StatusResponse {
            now: Utc::now(),
            guest: is_guest(role),
            session: g.meta.as_ref().or(snap.session.as_ref()).map(|m| StatusSession {
                v: m.v,
                session: &m.session,
                started: m.started,
                host: &m.host,
                version: &m.version,
                point: m.point.as_deref(),
                label: m.label.as_deref(),
                note: m.note.as_deref(),
                host_id: m.host_id.as_deref(),
                tz_offset_s: m.tz_offset_s,
                clock_synced: m.clock_synced,
                network: m.network.as_ref(),
            }),
            started: snap.started,
            verdict: snap.verdict.map(|l| l.verdict),
            verdict_since: snap.verdict_since,
            router_not_excluded: snap.router_not_excluded(),
            host_stalled: snap.host_stall_caveat(),
            ifaces: snap
                .ifaces
                .iter()
                .map(|(name, i)| {
                    let mut status = i.status();
                    (status.last, status.wifi) = (g.last.get(name).or(status.last), g.wifi.get(name).or(status.wifi));
                    (name.as_str(), status)
                })
                .collect(),
            dropped_records: snap.dropped_records,
            isp_hop: snap.isp_hop.filter(|_| role.owner()),
            events_count: snap.events.len(),
            speed_count: snap.speed.len(),
            site: has_site,
            host: snap.host.as_ref(),
            router: g.router.as_ref().or(snap.router.as_ref()),
            lan: snap.lan.as_ref(),
            outage_alert: snap.outage_alert.as_ref(),
            first_run: first_run_for(st.first_run(role.owner()), role),
            canary: snap.canary.as_ref(),
        };
        aliased_json_for(&body, reader)
    })
}

#[derive(Deserialize)]
pub(super) struct MinutesQuery {
    iface: Option<String>,
    hours: Option<u32>,
    minutes: Option<u32>,
    /// Read from this session's files instead of live memory.
    session: Option<String>,
}

/// Minute buckets per interface + LAN device counts: `{"hours": h, "ifaces": {...}, "lan": [...]}`.
pub(super) async fn minutes(State(st): State<AppState>, Extension(role): Extension<Role>, Query(q): Query<MinutesQuery>) -> ApiResult {
    let hours = q.hours.unwrap_or(24).clamp(1, MAX_HOURS);
    let keep = q.minutes.map(|m| m.clamp(5, MAX_HOURS * 60) as usize).unwrap_or(hours as usize * 60);
    let resp_hours = q.hours.unwrap_or_else(|| (keep as u32).div_ceil(60).max(1)).clamp(1, MAX_HOURS);
    let filter = IfaceFilter::new(q.iface.clone(), role);
    let reader = Reader::of(&st, role).await;
    let hist: CachedMinutes = match q.session {
        Some(id) => {
            let dir = session_dir(&st, &reader, &id)?;
            let cache = st.history.clone();
            blocking(&st, move || {
                // Re-reading JSONL is the expensive part; reuse the result while the files are unchanged.
                let key = format!("{}|{filter}|{keep}|{}", dir.display(), files_stamp(&dir));
                if let Some(hit) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
                    return hit;
                }
                let v = Arc::new(minutes_from_disk(&dir, &filter, keep, MAX_SCAN_LINES));
                cache.lock().unwrap_or_else(|e| e.into_inner()).put(key, v.clone());
                v
            })
            .await?
        }
        None => {
            let cutoff = Utc::now() - TimeDelta::minutes(keep as i64);
            Arc::new(st.live.read(|snap| {
                MinutesHistory {
                    ifaces: snap
                        .ifaces
                        .iter()
                        .filter(|(name, _)| filter.matches(name))
                        .map(|(name, i)| {
                            let skip = i.minutes.len().saturating_sub(keep);
                            (name.clone(), i.minutes.iter().skip(skip).cloned().collect())
                        })
                        .collect(),
                    lan: snap.lan_history.iter().filter(|p| p.t >= cutoff).cloned().collect(),
                    cut_lines: 0,
                    newer_lines: 0,
                }
            }))
        }
    };
    let of = reader.clone();
    let body = move || {
        let body = MinutesResponse {
            hours: resp_hours,
            ifaces: &hist.ifaces,
            lan: &hist.lan,
            cut_lines: hist.cut_lines as u64,
            newer_lines: hist.newer_lines,
        };
        aliased_json_for(&body, &of)
    };
    Ok(answer(&reader, body).await)
}

/// Newest events first, from memory.
/// A reader that is not the owner gets `path_trace` events without hop addresses (task 0483 f1).
pub(super) async fn events(State(st): State<AppState>, Extension(role): Extension<Role>, Query(q): Query<LimitQuery>) -> Response {
    let limit = q.limit.unwrap_or(200).clamp(1, EVENTS_KEPT);
    let reader = Reader::of(&st, role).await;
    let of = reader.clone();
    let body = move |snap: &LiveSnapshot| {
        let seen: Vec<_> = snap.events.iter().rev().take(limit).map(|e| super::guest_view::for_role(e, &of)).collect();
        let body = EventsResponse { events: seen.iter().map(AsRef::as_ref).collect(), alerts: snap.alerts.iter().rev().collect() };
        aliased_json_for(&body, &of)
    };
    answer(&reader, move || st.live.read(body)).await
}

/// Speed test results, newest first.
/// A reader that is not the owner gets a MAC-form path name as its alias (task 0528) and no
/// address in the URL or the error (task 0540 f10).
pub(super) async fn speed(State(st): State<AppState>, Extension(role): Extension<Role>) -> Response {
    let reader = Reader::of(&st, role).await;
    let of = reader.clone();
    let body = move |snap: &LiveSnapshot| {
        let seen: Vec<_> = snap.speed.iter().rev().map(|(t, r)| (*t, speed_for(r, role).map_or(Cow::Borrowed(r), Cow::Owned))).collect();
        aliased_json_for(&SpeedResponse { speed: seen.iter().map(|(t, result)| SpeedRow { t: *t, result }).collect() }, &of)
    };
    answer(&reader, move || st.live.read(body)).await
}

/// The networks of the last scans per interface, with the channel the interface uses now.
/// A guest gets no SSID or BSSID (task 0486 r2, `guest_view`): the lists merge before they lose them.
pub(super) async fn scan(State(st): State<AppState>, Extension(role): Extension<Role>) -> Response {
    let reader = Reader::of(&st, role).await;
    let of = reader.clone();
    let body = move |snap: &LiveSnapshot| {
        let merged = snap.merged_scans(Utc::now());
        // The guest copy strips the merged lists, with the one rule of `guest_view`.
        let lists = LiveSnapshot { last_scan: merged.iter().map(|(i, m)| (i.clone(), m.report.clone())).collect(), ..Default::default() };
        let g = LiveCopies::of(&lists, &of);
        let scan = merged
            .iter()
            .map(|(iface, m)| {
                let wifi = snap.ifaces.get(iface).and_then(|i| i.wifi.as_ref());
                let ids = wifi.filter(|_| role.owner());
                let entry = ScanEntry {
                    report: g.scan.get(iface).unwrap_or(&m.report),
                    sightings: &m.sightings,
                    our_channel: wifi.and_then(|w| w.channel),
                    our_freq_mhz: wifi.and_then(|w| w.freq_mhz),
                    our_bssid: ids.and_then(|w| w.bssid.as_deref()),
                    our_ssid: ids.and_then(|w| w.ssid.as_deref()),
                };
                (iface.as_str(), entry)
            })
            .collect();
        aliased_json_for(&ScanResponse { scan }, &of)
    };
    answer(&reader, move || st.live.read(body)).await
}

/// Task 0550: the test sits here, not in `tests/`: that folder is not part of this task's files.
#[cfg(test)]
mod guest_flag_tests {
    use super::status;
    use crate::{AppState, Role, live::Live};
    use axum::extract::{Extension, State};

    /// `/api/status` says in a field whether the reader is a guest, so the UI does not guess it
    /// from a value. The owner and a guest get the same data; only the flag differs.
    #[tokio::test]
    async fn the_status_flags_a_guest_and_not_the_owner() {
        let d = tempfile::tempdir().unwrap();
        let (_tx, rx) = tokio::sync::watch::channel(false);
        let st = AppState::new(Live::new(), d.path().to_path_buf(), None, Some("t".into()), None, Default::default(), rx);
        for (role, guest) in [(Role::Owner, false), (Role::View, true), (Role::Anonymous, true)] {
            let r = status(State(st.clone()), Extension(role)).await;
            let body = axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap();
            let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(v["guest"], serde_json::Value::Bool(guest), "{role:?}: {v}");
        }
    }
}
