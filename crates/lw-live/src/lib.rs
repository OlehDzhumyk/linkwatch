//! In-memory live state shared between the monitor (producer) and the web UI (reader).
//! The run loop owns updates; readers use `read()` to look at the parts they need without
//! copying the whole state (`snapshot()` clones everything, including 72 h of minute buckets).

//!
//! The crate `lw-live` (ADR 0007): the live state (this file) and the minute buckets (`agg`).
//! It is below the router advisor, `run` and the web, which all read it. It implements the
//! store's `Sink`, so the store does not import it.
#![deny(unreachable_pub)]

pub mod agg;
mod open_run;
pub use open_run::{BadRun, OpenRun, RunOrigin};

// `crate::model::..`, `crate::config::..` and `crate::store::..` keep the paths they had in the
// root crate.
use lw_config as config;
use lw_model as model;
use lw_store as store;

use crate::model::*;
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, RwLock};
use tokio::sync::broadcast;

/// Per-minute aggregate of one interface (kept for the last `MINUTES_KEPT` minutes).
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MinuteBucket {
    /// Minute start, UTC.
    pub t: chrono::DateTime<chrono::Utc>,
    pub ticks: u32,
    pub gw_fail: u32,
    pub isp_fail: u32,
    pub net_fail: u32,
    pub gw_rtt_avg: Option<f64>,
    pub gw_rtt_max: Option<f64>,
    pub net_rtt_avg: Option<f64>,
    pub net_rtt_max: Option<f64>,
    /// Worst state seen in this minute.
    pub worst: Option<PathState>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub signal_dbm: Option<i32>,
    pub busy_pct: Option<f64>,
}

/// One LAN device count point for the timeline (counts only).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LanPoint {
    pub t: chrono::DateTime<chrono::Utc>,
    pub arp_alive: u32,
    pub ping_alive: u32,
    pub unique_seen: u32,
}

pub const MINUTES_KEPT: usize = 72 * 60;
pub const LAN_HISTORY_KEPT: usize = MINUTES_KEPT;
pub const EVENTS_KEPT: usize = 2000;

#[derive(Debug, Clone, Serialize, Default)]
pub struct IfaceLive {
    pub name: String,
    pub role: Option<IfaceRole>,
    pub state: Option<PathState>,
    pub state_since: Option<chrono::DateTime<chrono::Utc>>,
    pub last: Option<Sample>,
    pub wifi: Option<WifiStation>,
    pub channel_load: Option<ChannelLoad>,
    pub minutes: VecDeque<MinuteBucket>,
    /// Totals since start.
    pub ticks: u64,
    pub gw_fail: u64,
    pub net_fail: u64,
    pub down_s: f64,
    /// The open run of bad ticks and its origin, set by the monitor in each tick (task 0379).
    pub open_run: Option<OpenRun>,
    /// The last time the path had carrier in this run (the monitor's input of
    /// `classify::takes_part_in_verdict` for `open_run`).
    #[serde(skip)]
    pub carrier_seen: Option<chrono::DateTime<chrono::Utc>>,
    /// The current run of bad ticks by their instant states, as the report opens an episode (the
    /// monitor's start of the run for `open_run`).
    #[serde(skip)]
    pub bad_run: Option<BadRun>,
}

/// Borrowed view of an interface without the minute history, for cheap status responses.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct IfaceStatus<'a> {
    pub name: &'a str,
    pub role: Option<IfaceRole>,
    pub state: Option<PathState>,
    pub state_since: Option<chrono::DateTime<chrono::Utc>>,
    pub last: Option<&'a Sample>,
    pub wifi: Option<&'a WifiStation>,
    pub channel_load: Option<&'a ChannelLoad>,
    pub minutes_count: usize,
    pub ticks: u64,
    pub gw_fail: u64,
    pub net_fail: u64,
    pub down_s: f64,
    /// The open run of bad ticks and its origin (task 0379). Only `network` is a network
    /// incident; the monitor decides it, the web shows it.
    pub open_run: Option<OpenRun>,
}

impl IfaceLive {
    pub fn status(&self) -> IfaceStatus<'_> {
        IfaceStatus {
            name: &self.name,
            role: self.role,
            state: self.state,
            state_since: self.state_since,
            last: self.last.as_ref(),
            wifi: self.wifi.as_ref(),
            channel_load: self.channel_load.as_ref(),
            minutes_count: self.minutes.len(),
            ticks: self.ticks,
            gw_fail: self.gw_fail,
            net_fail: self.net_fail,
            down_s: self.down_s,
            open_run: self.open_run,
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct LiveSnapshot {
    pub session: Option<SessionMeta>,
    pub started: Option<chrono::DateTime<chrono::Utc>>,
    /// The live verdict with its one-path fact, written by the monitor in one tick; the alert, the
    /// headline, the advisor and the web read it (ADR 0010, tasks 0317, 0322).
    pub verdict: Option<LiveVerdict>,
    pub verdict_since: Option<chrono::DateTime<chrono::Utc>>,
    pub ifaces: BTreeMap<String, IfaceLive>,
    pub last_scan: BTreeMap<String, ScanReport>,
    pub speed: VecDeque<(chrono::DateTime<chrono::Utc>, SpeedResult)>,
    pub events: VecDeque<Envelope>,
    pub dropped_records: u64,
    pub isp_hop: Option<std::net::Ipv4Addr>,
    pub host: Option<HostSample>,
    pub router: Option<RouterSample>,
    pub lan: Option<LanSample>,
    pub lan_history: VecDeque<LanPoint>,
}

impl LiveSnapshot {
    /// The live verdict is a layer that one path alone proves: a surface that shows it says that
    /// the router itself is not excluded (ADR 0010).
    pub fn router_not_excluded(&self) -> bool {
        self.verdict.is_some_and(LiveVerdict::router_not_excluded)
    }

    /// The live verdict shows the stall view ([`LiveVerdict::host_stall_caveat`], task 0364).
    pub fn host_stall_caveat(&self) -> bool {
        self.verdict.is_some_and(LiveVerdict::host_stall_caveat)
    }
}

#[derive(Clone)]
pub struct Live {
    inner: Arc<RwLock<LiveSnapshot>>,
    /// Every envelope written (events, samples, wifi, speed) is broadcast here.
    pub feed: broadcast::Sender<Arc<Envelope>>,
}

impl Default for Live {
    fn default() -> Self {
        Self::new()
    }
}

/// The live view of what the store wrote: every envelope goes to `feed`, and the newest
/// `EVENTS_KEPT` events stay in the snapshot.
impl crate::store::Sink for Live {
    fn written(&self, env: Arc<Envelope>) {
        if matches!(env.rec, Record::Event(_)) {
            self.update(|s| {
                s.events.push_back((*env).clone());
                while s.events.len() > EVENTS_KEPT {
                    s.events.pop_front();
                }
            });
        }
        // No receivers is normal (no web clients).
        let _ = self.feed.send(env);
    }

    fn dropped_total(&self, total: u64) {
        self.update(|s| s.dropped_records = total);
    }
}

impl Live {
    pub fn new() -> Self {
        let (feed, _) = broadcast::channel(1024);
        Self { inner: Arc::new(RwLock::new(LiveSnapshot::default())), feed }
    }

    /// Full deep copy. Expensive (all minute buckets and events); prefer `read`.
    pub fn snapshot(&self) -> LiveSnapshot {
        self.inner.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Run `f` under the read lock. Keep `f` short and never await inside it.
    pub fn read<R>(&self, f: impl FnOnce(&LiveSnapshot) -> R) -> R {
        let g = self.inner.read().unwrap_or_else(|e| e.into_inner());
        f(&g)
    }

    pub fn update<R>(&self, f: impl FnOnce(&mut LiveSnapshot) -> R) -> R {
        let mut g = self.inner.write().unwrap_or_else(|e| e.into_inner());
        f(&mut g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Sink;

    fn env(seq: u64, rec: Record) -> Arc<Envelope> {
        Arc::new(Envelope { v: 1, run: "r".into(), seq, ts: chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap(), mono_ns: 0, rec })
    }

    #[test]
    fn the_store_sink_feeds_every_envelope_and_keeps_only_the_newest_events() {
        let live = Live::new();
        let mut feed = live.feed.subscribe();
        let note = |i: usize| Record::Event(EventKind::Note { text: i.to_string() });
        live.written(env(0, Record::Heartbeat { uptime_s: 1.0 }));
        assert_eq!(feed.try_recv().map(|e| e.seq).ok(), Some(0), "the feed gets every envelope, not only events");
        for i in 0..EVENTS_KEPT + 3 {
            live.written(env(i as u64 + 1, note(i)));
        }
        live.dropped_total(7);
        let snap = live.snapshot();
        assert_eq!(snap.events.len(), EVENTS_KEPT, "the heartbeat is not an event; the oldest events are gone");
        assert_eq!(snap.events.front().map(|e| e.seq), Some(4));
        assert_eq!(snap.dropped_records, 7);
    }
}
