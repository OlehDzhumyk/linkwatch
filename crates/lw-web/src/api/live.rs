//! Live tab: status, minute buckets, events, speed and scans, plus the minute history that is read
//! from session files. The SSE feed: `live_stream`.

use super::guest_view::{LiveCopies, aliased_json_for};
use super::iface_filter::IfaceFilter;
use super::{ApiResult, LimitQuery, MAX_SCAN_LINES, blocking, session_dir};
use crate::agg::severity;
use crate::live::{AlertEntry, EVENTS_KEPT, IfaceStatus, LAN_HISTORY_KEPT, LanPoint, LiveSnapshot, MINUTES_KEPT, MinuteBucket, Sighting};
use crate::model::daily_summary::DailyCanary;
use crate::model::{Envelope, HostSample, LanSample, NetworkFingerprint, Record, RouterSample, ScanReport, SpeedResult, Stream, Verdict};
use crate::session::Capped;
use crate::store::read;
use crate::{AppState, FirstRun, Role};
use axum::extract::{Extension, Query, State};
use axum::response::Response;
use chrono::{DateTime, DurationRound, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

const MAX_HOURS: u32 = (MINUTES_KEPT / 60) as u32;

/// `GET /api/status`: live state without the large arrays (minute buckets, events, speed, scans).
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct StatusResponse<'a> {
    pub now: DateTime<Utc>,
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
    let has_site = st.site.is_some();
    st.live.read(|snap| {
        // Tasks 0462, 0486, 0491: a guest gets the live state without the values that `guest_view` strips.
        let g = LiveCopies::of(snap, role);
        let body = StatusResponse {
            now: Utc::now(),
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
            first_run: st.first_run(role.owner()),
            canary: snap.canary.as_ref(),
        };
        aliased_json_for(&body, role)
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
    let hist: CachedMinutes = match q.session {
        Some(id) => {
            let dir = session_dir(&st, &id)?;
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
    let body = MinutesResponse {
        hours: resp_hours,
        ifaces: &hist.ifaces,
        lan: &hist.lan,
        cut_lines: hist.cut_lines as u64,
        newer_lines: hist.newer_lines,
    };
    Ok(aliased_json_for(&body, role))
}

/// Newest events first, from memory.
/// A reader that is not the owner gets `path_trace` events without hop addresses (task 0483 f1).
pub(super) async fn events(State(st): State<AppState>, Extension(role): Extension<Role>, Query(q): Query<LimitQuery>) -> Response {
    let limit = q.limit.unwrap_or(200).clamp(1, EVENTS_KEPT);
    st.live.read(|snap| {
        let seen: Vec<_> = snap.events.iter().rev().take(limit).map(|e| super::guest_view::for_role(e, role)).collect();
        let body = EventsResponse { events: seen.iter().map(AsRef::as_ref).collect(), alerts: snap.alerts.iter().rev().collect() };
        aliased_json_for(&body, role)
    })
}

/// Speed test results, newest first.
/// A reader that is not the owner gets a MAC-form path name as its alias (task 0528).
pub(super) async fn speed(State(st): State<AppState>, Extension(role): Extension<Role>) -> Response {
    st.live.read(|snap| {
        aliased_json_for(&SpeedResponse { speed: snap.speed.iter().rev().map(|(t, result)| SpeedRow { t: *t, result }).collect() }, role)
    })
}

/// The networks of the last scans per interface, with the channel the interface uses now.
/// A guest gets no SSID or BSSID (task 0486 r2, `guest_view`): the lists merge before they lose them.
pub(super) async fn scan(State(st): State<AppState>, Extension(role): Extension<Role>) -> Response {
    st.live.read(|snap| {
        let merged = snap.merged_scans(Utc::now());
        // The guest copy strips the merged lists, with the one rule of `guest_view`.
        let lists = LiveSnapshot { last_scan: merged.iter().map(|(i, m)| (i.clone(), m.report.clone())).collect(), ..Default::default() };
        let g = LiveCopies::of(&lists, role);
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
        aliased_json_for(&ScanResponse { scan }, role)
    })
}

#[derive(Default)]
struct Acc {
    b: MinuteBucket,
    gw: (f64, u32),
    net: (f64, u32),
}

fn minute_of(ts: DateTime<Utc>) -> DateTime<Utc> {
    ts.duration_trunc(TimeDelta::minutes(1)).unwrap_or(ts)
}

/// Pushes into a per-iface minute map, keeping at most `keep` newest minutes.
fn bucket<'a>(map: &'a mut MinuteMap, iface: &str, t: DateTime<Utc>, keep: usize) -> Option<&'a mut Acc> {
    let m = map.entry(iface.to_string()).or_default();
    if m.len() >= keep && !m.contains_key(&t) {
        let first = *m.keys().next()?;
        if t < first {
            return None;
        }
        m.pop_first();
    }
    let acc = m.entry(t).or_default();
    acc.b.t = t;
    Some(acc)
}

type MinuteMap = BTreeMap<String, BTreeMap<DateTime<Utc>, Acc>>;

/// Downsamples a session's samples (and Wi-Fi / LAN records) into minute buckets + LAN points.
/// Each stream is read from its newest `max_lines` lines; `cut_lines` of the result counts the
/// older lines that were left out, `newer_lines` the lines of a newer format that were not read.
pub(super) fn minutes_from_disk(dir: &Path, filter: &IfaceFilter, keep: usize, max_lines: usize) -> MinutesHistory {
    // Anchor `since` to the session's newest day (not wall-clock now) so querying older
    // recorded sessions still returns their minute buckets.
    let newest_day = crate::store::list_stream_files(dir)
        .ok()
        .and_then(|files| files.into_iter().map(|f| f.day).max())
        .or_else(|| read::last_heartbeat(dir).map(|t| t.date_naive()))
        .unwrap_or_else(|| Utc::now().date_naive());
    let span_days = (keep as i64 / 1440) + 2;
    let since = Some(newest_day - TimeDelta::days(span_days));
    let open = |stream| Capped::open(dir, stream, Some(max_lines), since);
    let mut map = MinuteMap::new();
    let mut samples = open(Stream::Samples);
    fold_samples(&mut map, &mut samples, filter, keep);
    let mut wifi = open(Stream::Wifi);
    fold_wifi(&mut map, &mut wifi, filter);
    let mut host = open(Stream::Host);
    let mut lan = lan_points(&mut host);
    let cut_lines = samples.dropped() + wifi.dropped() + host.dropped();
    let newer_lines = samples.newer() + wifi.newer() + host.newer();
    let ifaces = finish_buckets(map);
    let newest_ts = ifaces.values().filter_map(|v| v.last().map(|b| b.t)).chain(lan.iter().map(|p| p.t)).max();
    if let Some(end_ts) = newest_ts {
        let cutoff = end_ts - TimeDelta::minutes(keep as i64);
        lan.retain(|p| p.t >= cutoff);
    }
    lan.sort_by_key(|p| p.t);
    if lan.len() > LAN_HISTORY_KEPT {
        let drop_n = lan.len() - LAN_HISTORY_KEPT;
        lan.drain(..drop_n);
    }
    MinutesHistory { ifaces, lan, cut_lines, newer_lines }
}

fn fold_samples(map: &mut MinuteMap, lines: impl Iterator<Item = Envelope>, filter: &IfaceFilter, keep: usize) {
    for env in lines {
        let Record::Sample(s) = env.rec else { continue };
        if !filter.matches(&s.iface) {
            continue;
        }
        let Some(a) = bucket(map, &s.iface, minute_of(env.ts), keep) else {
            continue;
        };
        a.b.ticks += 1;
        if s.gw.as_ref().is_some_and(|g| !g.ok) {
            a.b.gw_fail += 1;
        }
        if s.isp.as_ref().is_some_and(|g| !g.ok) {
            a.b.isp_fail += 1;
        }
        if s.net.of > 0 && s.net.ok == 0 {
            a.b.net_fail += 1;
        }
        if let Some(r) = s.gw.as_ref().and_then(|g| g.rtt_ms) {
            a.gw.0 += r;
            a.gw.1 += 1;
            a.b.gw_rtt_max = Some(a.b.gw_rtt_max.map_or(r, |m| m.max(r)));
        }
        if let Some(r) = s.net.rtt_ms {
            a.net.0 += r;
            a.net.1 += 1;
            a.b.net_rtt_max = Some(a.b.net_rtt_max.map_or(r, |m| m.max(r)));
        }
        if a.b.worst.is_none_or(|w| severity(s.state) > severity(w)) {
            a.b.worst = Some(s.state);
        }
        a.b.rx_bytes += s.rx_delta;
        a.b.tx_bytes += s.tx_delta;
    }
}

/// Adds the signal and the channel load of Wi-Fi records to the minutes that exist already.
fn fold_wifi(map: &mut MinuteMap, lines: impl Iterator<Item = Envelope>, filter: &IfaceFilter) {
    for env in lines {
        let t = minute_of(env.ts);
        match env.rec {
            Record::Wifi(w) if filter.matches(&w.iface) => {
                if let Some(sig) = w.signal_avg_dbm.or(w.signal_dbm)
                    && let Some(a) = map.get_mut(&w.iface).and_then(|m| m.get_mut(&t))
                {
                    a.b.signal_dbm = Some(a.b.signal_dbm.map_or(sig, |s| s.min(sig)));
                }
            }
            Record::ChannelLoad(c) if filter.matches(&c.iface) => {
                if let Some(a) = map.get_mut(&c.iface).and_then(|m| m.get_mut(&t)) {
                    a.b.busy_pct = Some(a.b.busy_pct.map_or(c.busy_pct, |b| b.max(c.busy_pct)));
                }
            }
            _ => {}
        }
    }
}

fn lan_points(lines: impl Iterator<Item = Envelope>) -> Vec<LanPoint> {
    lines
        .filter_map(|env| match env.rec {
            Record::Lan(l) => Some(LanPoint { t: env.ts, arp_alive: l.arp_alive, ping_alive: l.ping_alive, unique_seen: l.unique_seen }),
            _ => None,
        })
        .collect()
}

fn finish_buckets(map: MinuteMap) -> BTreeMap<String, Vec<MinuteBucket>> {
    map.into_iter()
        .map(|(name, m)| {
            let v = m
                .into_values()
                .map(|mut a| {
                    a.b.gw_rtt_avg = (a.gw.1 > 0).then(|| a.gw.0 / f64::from(a.gw.1));
                    a.b.net_rtt_avg = (a.net.1 > 0).then(|| a.net.0 / f64::from(a.net.1));
                    a.b
                })
                .collect();
            (name, v)
        })
        .collect()
}

/// Small LRU of history results. Keys include a stamp of the session files (name, size,
/// mtime), so a growing live session is re-read and a finished one is served from memory.
#[derive(Default)]
pub(super) struct MinutesHistory {
    pub ifaces: BTreeMap<String, Vec<MinuteBucket>>,
    pub lan: Vec<LanPoint>,
    /// Older lines left out at the old end of the streams (see [`minutes_from_disk`]).
    pub cut_lines: usize,
    /// Lines of a newer session format in the streams that were read.
    pub newer_lines: u64,
}

type CachedMinutes = Arc<MinutesHistory>;

#[derive(Default)]
pub(crate) struct HistoryCache {
    entries: std::collections::VecDeque<(String, CachedMinutes)>,
}

const HISTORY_CACHE_ENTRIES: usize = 16;

impl HistoryCache {
    fn get(&mut self, key: &str) -> Option<CachedMinutes> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        let e = self.entries.remove(i)?;
        let v = e.1.clone();
        self.entries.push_back(e);
        Some(v)
    }

    fn put(&mut self, key: String, v: CachedMinutes) {
        self.entries.retain(|(k, _)| *k != key);
        self.entries.push_back((key, v));
        while self.entries.len() > HISTORY_CACHE_ENTRIES {
            self.entries.pop_front();
        }
    }
}

/// Cheap identity of a session's sample and host files: changes whenever one is appended, rotated or compressed.
fn files_stamp(dir: &Path) -> String {
    let mut parts: Vec<String> = crate::store::list_stream_files(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|f| matches!(f.stream, Stream::Samples | Stream::Host))
        .filter_map(|f| {
            let m = std::fs::metadata(&f.path).ok()?;
            let mtime = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
            Some(format!("{}:{}:{}", f.path.file_name()?.to_string_lossy(), m.len(), mtime))
        })
        .collect();
    parts.sort();
    parts.join(",")
}
