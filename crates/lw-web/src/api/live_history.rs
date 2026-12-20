//! The minute history of the live tab read from session files (`GET /api/minutes?session=`),
//! and its cache. Moved out of `live.rs` (task 0540: size).

use super::iface_filter::IfaceFilter;
use crate::agg::severity;
use crate::live::{LAN_HISTORY_KEPT, LanPoint, MinuteBucket};
use crate::model::{Envelope, Record, Stream};
use crate::session::Capped;
use crate::store::read;
use chrono::{DateTime, DurationRound, TimeDelta, Utc};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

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

pub(super) type CachedMinutes = Arc<MinutesHistory>;

#[derive(Default)]
pub(crate) struct HistoryCache {
    entries: std::collections::VecDeque<(String, CachedMinutes)>,
}

const HISTORY_CACHE_ENTRIES: usize = 16;

impl HistoryCache {
    pub(super) fn get(&mut self, key: &str) -> Option<CachedMinutes> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        let e = self.entries.remove(i)?;
        let v = e.1.clone();
        self.entries.push_back(e);
        Some(v)
    }

    pub(super) fn put(&mut self, key: String, v: CachedMinutes) {
        self.entries.retain(|(k, _)| *k != key);
        self.entries.push_back((key, v));
        while self.entries.len() > HISTORY_CACHE_ENTRIES {
            self.entries.pop_front();
        }
    }
}

/// Cheap identity of a session's sample and host files: changes whenever one is appended, rotated or compressed.
pub(super) fn files_stamp(dir: &Path) -> String {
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
