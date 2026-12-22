//! The accumulators of the streaming analyzer: what it keeps per interface and for the host while
//! envelopes arrive (stage `ingest`, `ingest::Ingested::push`), and what the stages read after it.

use super::rtt_counts::RttCounts;
use super::stages::episodes::OpenEp;
use super::*;

#[derive(Default)]
pub(super) struct BandAcc {
    pub(super) ticks: u64,
    pub(super) bad_ticks: u64,
    pub(super) gw: RttCounts,
    pub(super) net: RttCounts,
    pub(super) signal: Vec<i32>,
    pub(super) channels: BTreeSet<u32>,
}

#[derive(Clone, Copy)]
pub(super) struct PrevWifiCounters {
    pub(super) ts: DateTime<Utc>,
    pub(super) retries: Option<u32>,
    pub(super) failed: Option<u32>,
    pub(super) beacon_loss: Option<u32>,
}

/// `Degraded` ticks of one interface and the longest unbroken run of them.
#[derive(Default)]
pub(super) struct DegradedAcc {
    pub(super) ticks: u64,
    /// First and last tick of the open run.
    run: Option<(DateTime<Utc>, DateTime<Utc>)>,
    pub(super) longest_s: f64,
}

impl DegradedAcc {
    /// Feed one tick. A tick that is not degraded, or a gap longer than `gap_s`, ends the run.
    pub(super) fn feed(&mut self, ts: DateTime<Utc>, degraded: bool, gap_s: i64, tick: Duration) {
        if !degraded {
            self.run = None;
            return;
        }
        self.ticks += 1;
        let start = match self.run {
            Some((start, last)) if (ts - last).num_seconds() <= gap_s => start,
            _ => ts,
        };
        self.run = Some((start, ts));
        let len_s = ((ts - start) + tick).num_milliseconds() as f64 / 1000.0;
        self.longest_s = self.longest_s.max(len_s);
    }
}

/// An interval without link or address: start, end, and the last time the path had carrier.
pub(super) type NoLinkSpan = (DateTime<Utc>, DateTime<Utc>, Option<DateTime<Utc>>);

/// One part of every path, by interface name: the input of a stage that reads only that part.
pub(super) type Parts<'a, T> = BTreeMap<&'a str, &'a T>;

/// The part `f` of every path in `ifs`.
pub(super) fn parts<'a, T>(ifs: &'a BTreeMap<String, IfAcc>, f: impl Fn(&'a IfAcc) -> &'a T) -> Parts<'a, T> {
    ifs.iter().map(|(n, a)| (n.as_str(), f(a))).collect()
}

/// Link and coverage of one path: when it had ticks, when it had no link.
#[derive(Default)]
pub(super) struct LinkAcc {
    pub(super) role: Option<IfaceRole>,
    /// Measured ticks (`classify::tick_class`): with link and address and a probe result.
    pub(super) ticks: u64,
    pub(super) bad_ticks: u64,
    pub(super) no_link_ticks: u64,
    /// The gateway probes of the measured ticks (task 0525).
    pub(super) gateway: super::GatewayReplies,
    /// Ticks with link but without a probe result (task 0470): not measured.
    pub(super) no_result_ticks: u64,
    /// The times without a measurement, for `compare` (task 0622).
    pub(super) not_measured: super::unmeasured::NotMeasured,
    /// Merged intervals without link or address, each with the last time the path had carrier
    /// in this run up to the end of the interval (`None`: never before; such a path takes no part in the
    /// cross-path verdict, see `classify::takes_part_in_verdict`).
    pub(super) no_link: Vec<NoLinkSpan>,
    /// The run of the last span in `no_link`: a new run starts a new span.
    pub(super) no_link_run: Option<String>,
    /// Merged time spans in which the path had ticks with link (start, end of the last tick).
    /// Cross-path analysis compares an episode only with paths present during it.
    pub(super) coverage: Vec<(DateTime<Utc>, DateTime<Utc>)>,
    /// When the path had only ticks that say nothing about it: then it is no witness.
    pub(super) witness: super::witness::Witness,
    pub(super) last_carrier: Option<DateTime<Utc>>,
    pub(super) had_link: bool,
    /// The last run in which the path had link (`classify::is_no_link_tick`).
    pub(super) linked_run: Option<String>,
}

/// Probe RTTs and tick counts of one path by local hour and by minute.
#[derive(Default)]
pub(super) struct RttAcc {
    pub(super) hour_ticks: [u64; 24],
    pub(super) hour_loss: [u64; 24],
    /// Probe RTTs (ms) outside speed tests, by local hour. The overall, peak (18-24) and
    /// off-peak percentiles of the report read these together, so each value is counted once.
    pub(super) hour_gw: [RttCounts; 24],
    pub(super) hour_net: [RttCounts; 24],
    /// Per-minute RTT medians (raw values only for the newest minute).
    pub(super) minutes: super::minutes::MinuteRtts,
    /// RTTs during our own speed test (latency under load).
    pub(super) loaded_gw: RttCounts,
    pub(super) loaded_net: RttCounts,
}

/// What the Wi-Fi stream and the samples say about the radio of one path.
#[derive(Default)]
pub(super) struct RadioAcc {
    pub(super) signal: Vec<(DateTime<Utc>, i32)>,
    pub(super) busy: Vec<(DateTime<Utc>, f64)>,
    pub(super) rx_busy: Vec<(DateTime<Utc>, f64)>,
    /// What the busy channel rules need besides `busy` (task 0636).
    pub(super) channel: super::busy::Channel,
    /// Frequency of the last sample that carried one. Only samples set it, so the result does
    /// not depend on how the Wi-Fi stream and the sample stream interleave while they are read.
    pub(super) last_freq_mhz: Option<u32>,
    pub(super) wifi_freqs: Vec<(DateTime<Utc>, u32)>,
    pub(super) bands: BTreeMap<String, BandAcc>,
    pub(super) roams: u32,
    pub(super) reconnects: u32,
}

/// Totals of the Wi-Fi station counters of one path (deltas between records).
#[derive(Default)]
pub(super) struct WifiCounterAcc {
    pub(super) prev: Option<PrevWifiCounters>,
    pub(super) tx_retries_total: u64,
    pub(super) tx_failed_total: u64,
    pub(super) beacon_loss_total: u64,
    /// Seconds that the totals cover.
    pub(super) secs: f64,
}

/// The monitor's and the host's own load on one path.
#[derive(Default)]
pub(super) struct OwnLoadAcc {
    pub(super) overrun_ticks: u64,
    /// The last sample of the path was a bad tick with link (stage `ingest`, `step_prev_bad`).
    pub(super) prev_bad: bool,
    pub(super) self_traffic_ticks: u64,
    /// Own heavy-traffic ticks in the evening hours (18-24 local).
    pub(super) evening_self_ticks: u64,
    pub(super) last_self_traffic: Option<DateTime<Utc>>,
    /// The run that the path is in (`None` before its first tick).
    pub(super) run: Option<OwnRun>,
}

/// What starts again on one path in each run, as the live classifier does
/// (`ingest::record::own_activity`).
pub(super) struct OwnRun {
    /// The run id; `""` is a run too (task 0378).
    pub(super) id: String,
    /// Own scan ticks and the ticks just after them.
    pub(super) scan_tail: crate::classify::ScanTail,
    /// The analyzer's copy of the classifier's loss window, with the heavy ticks marked
    /// (`classify::LossWindow::holds_own_loss`, task 0372).
    pub(super) loss_window: crate::classify::LossWindow,
}

/// Stalls of one path: it answered, but too late.
#[derive(Default)]
pub(super) struct StallAcc {
    pub(super) stalls: u32,
    /// Stalls during the host's own traffic (counted apart).
    pub(super) self_traffic_stalls: u32,
    pub(super) last_stall: Option<DateTime<Utc>>,
    /// Time and local bytes of each counted stall; `None`: the bytes were not read.
    pub(super) stall_events: Vec<(DateTime<Utc>, Option<u64>)>,
}

/// Everything the analyzer keeps for one path (interface), in typed parts: a stage reads only
/// the parts it needs.
#[derive(Default)]
pub(super) struct IfAcc {
    pub(super) link: LinkAcc,
    pub(super) degraded: DegradedAcc,
    /// The open episode (stage `episodes`).
    pub(super) open: OpenEp,
    pub(super) rtt: RttAcc,
    pub(super) radio: RadioAcc,
    pub(super) counters: WifiCounterAcc,
    pub(super) own: OwnLoadAcc,
    pub(super) stall: StallAcc,
    /// Speed test results (Mbit/s).
    pub(super) speed: Vec<(DateTime<Utc>, f64)>,
    /// The tick times of the path in its last run (stage `ingest`, `classify::LateTrack`).
    pub(super) late: RunLate,
    /// The last line of the path with a monotonic time (stage `ingest`, task 0350).
    pub(super) last_send: Option<LastSend>,
}

/// The run and the [`crate::classify::LateTrack`] of the path in it.
#[derive(Default)]
pub(super) struct RunLate {
    pub(super) run: String,
    pub(super) track: crate::classify::LateTrack,
}

/// The run and the monotonic time (`Envelope::mono_ns`) of the line of a sample.
pub(super) struct LastSend {
    pub(super) run: String,
    pub(super) mono_ns: u64,
}

/// What the host (the measuring device) reported during the session.
#[derive(Default)]
pub(super) struct HostAcc {
    /// Host samples seen.
    pub(super) samples: u64,
    /// Time-sorted after `seal`.
    pub(super) throttled_at: Vec<DateTime<Utc>>,
    pub(super) power_save_ifaces: BTreeSet<String>,
    /// The power-save readings of each Wi-Fi interface (task 0496).
    pub(super) power_save: BTreeMap<String, PowerSaveAcc>,
    /// Readings of the power-save state, and how many of them said "on": those of the interface
    /// with the highest share, from one stream ([`PowerSaveAcc::counts`]). Set by `seal`.
    pub(super) power_save_known: u64,
    pub(super) power_save_on: u64,
    pub(super) clock_unsynced: bool,
    pub(super) max_cpu: Option<f64>,
    pub(super) max_temp: Option<f64>,
}

/// Power-save readings of one interface from one stream: how many, and how many said "on".
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct PowerSaveCount {
    pub(super) known: u64,
    pub(super) on: u64,
}

impl PowerSaveCount {
    pub(super) fn add(&mut self, on: bool) {
        self.known += 1;
        self.on += u64::from(on);
    }
}

/// The power-save readings of one Wi-Fi interface (task 0496, ANALYSIS-MAP D6). The host stream
/// and the Wi-Fi station stream both read it, at different rates.
#[derive(Debug, Default)]
pub(super) struct PowerSaveAcc {
    /// Times of the readings that said "on", of both streams. Time-sorted after `seal`.
    pub(super) on_at: Vec<DateTime<Utc>>,
    pub(super) host: PowerSaveCount,
    pub(super) station: PowerSaveCount,
}

impl PowerSaveAcc {
    /// The counts of one stream: the one with more readings (the station stream on a tie). Two
    /// streams at two rates are never added: the share would weigh one of them twice.
    pub(super) fn counts(&self) -> PowerSaveCount {
        if self.host.known > self.station.known { self.host } else { self.station }
    }

    /// A reading of this interface from `lo` to `hi` (both ends inclusive) said "on".
    pub(super) fn on_between(&self, lo: DateTime<Utc>, hi: DateTime<Utc>) -> bool {
        let a = self.on_at.partition_point(|t| *t < lo);
        a < self.on_at.partition_point(|t| *t <= hi)
    }
}

impl HostAcc {
    /// Sorts the power-save readings and sets the session share (`power_save_known` and
    /// `power_save_on`) from the interface with the highest share (the M4 blind of stage
    /// `masking`).
    pub(super) fn seal_power_save(&mut self) {
        let share = |c: &PowerSaveCount| c.on as f64 / c.known.max(1) as f64;
        let mut best = PowerSaveCount::default();
        for a in self.power_save.values_mut() {
            a.on_at.sort();
            let c = a.counts();
            if c.known > 0 && (best.known == 0 || share(&c) > share(&best)) {
                best = c;
            }
        }
        (self.power_save_known, self.power_save_on) = (best.known, best.on);
    }

    /// The interfaces with at least one power-save reading (task 0544): `IfaceReport::power_save_read`.
    pub(super) fn power_save_read(&self) -> BTreeSet<String> {
        self.power_save.iter().filter(|(_, p)| p.counts().known > 0).map(|(i, _)| i.clone()).collect()
    }
}
