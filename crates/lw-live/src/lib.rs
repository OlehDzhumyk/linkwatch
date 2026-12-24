//! In-memory live state shared between the monitor (producer) and the web UI (reader).
//! The run loop owns updates; readers use `read()` to look at the parts they need without
//! copying the whole state (`snapshot()` clones everything, including 72 h of minute buckets).

//!
//! The crate `lw-live` (ADR 0007): the live state (this file) and the minute buckets (`agg`).
//! It is below the router advisor, `run` and the web, which all read it. It implements the
//! store's `Sink`, so the store does not import it.
#![deny(unreachable_pub)]

pub mod agg;
mod host_alerts;
mod open_run;
pub mod scan_merge;
pub use host_alerts::{HOST_ALERT_THIN_S, HOST_ALERTS_KEPT, HostAlertTimes};
pub use open_run::{OpenRun, RunOrigin};
pub use scan_merge::{MergedScan, ScanLog, Sighting};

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
    /// The bytes of the ticks that read them. `None`: no tick read them, which is not 0 bytes.
    pub rx_bytes: Option<u64>,
    pub tx_bytes: Option<u64>,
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
    /// The readiness of the newest start check of the process (task 0461); `None` until it ends.
    /// The run writes it at the session open and when a check ends; the tick reads it here.
    pub readiness: Option<StartReadiness>,
    /// The canary health mark of the last tick (`verdict::canary_health::live`, task 0461);
    /// `None`: unknown.
    pub canary: Option<daily_summary::DailyCanary>,
    pub ifaces: BTreeMap<String, IfaceLive>,
    pub last_scan: BTreeMap<String, ScanReport>,
    /// The newest scans of each interface with their times (task 0515), kept by the store sink.
    /// Empty after a restart. Read it through [`LiveSnapshot::merged_scans`], not directly.
    #[serde(skip)]
    pub scan_log: BTreeMap<String, ScanLog>,
    /// The facts of home mode (task 0570): router MAC, SSID and own addresses. Never serialised: no
    /// API answer, session or pack may have them.
    #[serde(skip)]
    pub home: HomeFacts,
    pub speed: VecDeque<(chrono::DateTime<chrono::Utc>, SpeedResult)>,
    pub events: VecDeque<Envelope>,
    /// The times of the host alerts that count for the canary mark (task 0753), kept by the store
    /// sink. Empty after a restart, as `events` is. Not in any API answer.
    #[serde(skip)]
    pub host_alerts: HostAlertTimes,
    pub dropped_records: u64,
    pub isp_hop: Option<std::net::Ipv4Addr>,
    pub host: Option<HostSample>,
    pub router: Option<RouterSample>,
    pub lan: Option<LanSample>,
    pub lan_history: VecDeque<LanPoint>,
    /// The outage alert that is open (sent, no recovery yet; task 0420). The web shows it as a
    /// banner.
    pub outage_alert: Option<AlertEntry>,
    /// The newest outage alerts and recoveries, at most [`ALERTS_KEPT`], oldest first. Empty after
    /// a restart: the incident list is the record.
    pub alerts: VecDeque<AlertEntry>,
}

impl LiveSnapshot {
    /// The neighbour list of each interface that has a last scan: the networks of the last scans
    /// with the age of the last sighting (task 0515). `last_scan` stays the one last scan, for the
    /// readers that need what is there now (the router advice).
    pub fn merged_scans(&self, now: chrono::DateTime<chrono::Utc>) -> BTreeMap<String, MergedScan> {
        let one = |(iface, last): (&String, &ScanReport)| {
            let merged = self.scan_log.get(iface).map_or_else(|| scan_merge::merged_last_only(last), |log| log.merged(last, now));
            (iface.clone(), merged)
        };
        self.last_scan.iter().map(one).collect()
    }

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
/// `EVENTS_KEPT` events and the times of the host alerts stay in the snapshot.
impl crate::store::Sink for Live {
    fn written(&self, env: Arc<Envelope>) {
        if let Record::Scan(rep) = &env.rec {
            self.update(|s| s.scan_log.entry(rep.iface.clone()).or_default().push(env.ts, rep.clone()));
        }
        if let Record::Event(kind) = &env.rec {
            self.update(|s| {
                if matches!(kind, EventKind::HostAlert { alert, .. } if alert.affects_canary()) {
                    s.host_alerts.push(env.ts);
                }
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

/// Most outage alerts kept in [`LiveSnapshot::alerts`] (task 0420): the recent ones for the event
/// list. The incident list of the report is the record, so a short list is enough.
pub const ALERTS_KEPT: usize = 20;

/// The title and body of an alert in one language.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AlertWords {
    pub title: String,
    pub body: String,
}

/// What an outage alert says.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    /// The network is to blame (the urgent alert).
    Network,
    /// The measuring host stalled: not the network.
    HostStalled,
    /// The paths are healthy again after an alert.
    Recovery,
}

/// One outage alert or recovery that the run decided (task 0420), in every language of the alert
/// text. The web is its own alert channel (design 0417, 3.0 row 6): it gets every decided alert,
/// also with `[alerts] enabled = false` and when the ntfy cooldown drops the message.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AlertEntry {
    pub at: chrono::DateTime<chrono::Utc>,
    pub kind: AlertKind,
    /// The live verdict of the alert; `all_ok` for a recovery.
    pub verdict: Verdict,
    pub en: AlertWords,
    pub uk: AlertWords,
    /// The canary health mark of the outage alert (task 0461): a mark that is not healthy blames no
    /// network. `None`: unknown, and for a recovery.
    pub canary: Option<daily_summary::DailyCanary>,
}

impl LiveSnapshot {
    /// Keeps `e` among the recent alerts. An outage alert is open until its recovery.
    pub fn push_alert(&mut self, e: AlertEntry) {
        self.outage_alert = (e.kind != AlertKind::Recovery).then(|| e.clone());
        self.alerts.push_back(e);
        while self.alerts.len() > ALERTS_KEPT {
            self.alerts.pop_front();
        }
    }
}

#[cfg(test)]
mod alert_tests {
    use super::*;

    fn entry(i: i64, kind: AlertKind) -> AlertEntry {
        let words = AlertWords { title: i.to_string(), body: String::new() };
        let at = chrono::DateTime::from_timestamp(1_800_000_000 + i, 0).unwrap();
        AlertEntry { at, kind, verdict: Verdict::RouterProblem, en: words.clone(), uk: words, canary: None }
    }

    /// Task 0420: an alert is open until its recovery, and only the newest alerts stay.
    #[test]
    fn an_alert_stays_open_until_its_recovery_and_the_list_is_bounded() {
        let mut s = LiveSnapshot::default();
        s.push_alert(entry(0, AlertKind::HostStalled));
        s.push_alert(entry(1, AlertKind::Network));
        assert_eq!(s.outage_alert.as_ref().map(|e| e.kind), Some(AlertKind::Network), "the newer alert is the open one");
        s.push_alert(entry(2, AlertKind::Recovery));
        assert_eq!(s.outage_alert, None);
        for i in 3..(ALERTS_KEPT as i64 + 10) {
            s.push_alert(entry(i, AlertKind::Network));
        }
        assert_eq!(s.alerts.len(), ALERTS_KEPT);
        assert_eq!(s.alerts.back().map(|e| e.en.title.as_str()), Some((ALERTS_KEPT as i64 + 9).to_string().as_str()));
    }
}
