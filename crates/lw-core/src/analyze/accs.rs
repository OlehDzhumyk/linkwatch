//! The accumulators of the streaming analyzer: what it keeps per interface and for the host while
//! envelopes arrive (`engine::Analyzer::push`), and what the stages read when it finishes.

use super::stages::episodes::OpenEp;
use super::*;

#[derive(Default)]
pub(super) struct BandAcc {
    pub(super) ticks: u64,
    pub(super) bad_ticks: u64,
    pub(super) gw: Vec<f32>,
    pub(super) net: Vec<f32>,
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

#[derive(Default)]
pub(super) struct IfAcc {
    pub(super) role: Option<IfaceRole>,
    pub(super) ticks: u64,
    pub(super) bad_ticks: u64,
    pub(super) no_link_ticks: u64,
    /// Merged intervals without link or address, each with the last time the path had carrier
    /// up to the end of the interval (`None`: never before; such a path takes no part in the
    /// cross-path verdict, see `classify::takes_part_in_verdict`).
    pub(super) no_link: Vec<NoLinkSpan>,
    /// Merged time spans in which the path had ticks with link (start, end of the last tick).
    /// Cross-path analysis compares an episode only with paths present during it.
    pub(super) coverage: Vec<(DateTime<Utc>, DateTime<Utc>)>,
    pub(super) last_carrier: Option<DateTime<Utc>>,
    pub(super) degraded: DegradedAcc,
    pub(super) open: OpenEp,
    pub(super) hour_ticks: [u64; 24],
    pub(super) hour_loss: [u64; 24],
    /// Probe RTTs (ms) outside speed tests, by local hour. The overall, peak (18-24) and
    /// off-peak lists of the report are pooled from these when needed, so each value is kept once.
    pub(super) hour_gw: [Vec<f32>; 24],
    pub(super) hour_net: [Vec<f32>; 24],
    /// Per-minute RTT medians (raw values only for the newest minute).
    pub(super) minutes: super::minutes::MinuteRtts,
    pub(super) signal: Vec<(DateTime<Utc>, i32)>,
    pub(super) busy: Vec<(DateTime<Utc>, f64)>,
    pub(super) rx_busy: Vec<(DateTime<Utc>, f64)>,
    pub(super) speed: Vec<(DateTime<Utc>, f64)>,
    pub(super) roams: u32,
    pub(super) reconnects: u32,
    pub(super) stalls: u32,
    pub(super) last_stall: Option<DateTime<Utc>>,
    pub(super) overrun_ticks: u64,
    pub(super) self_traffic_ticks: u64,
    /// Own heavy-traffic ticks in the evening hours (18-24 local).
    pub(super) evening_self_ticks: u64,
    pub(super) self_traffic_stalls: u32,
    pub(super) last_self_traffic: Option<DateTime<Utc>>,
    /// Own scan ticks and the ticks just after them (`classify::ScanTail`), and the run it
    /// belongs to: a new run starts a new tail, as the live classifier does.
    pub(super) scan_tail: crate::classify::ScanTail,
    pub(super) scan_tail_run: String,
    pub(super) stall_events: Vec<(DateTime<Utc>, u64)>,
    pub(super) loaded_gw: Vec<f32>,
    pub(super) loaded_net: Vec<f32>,
    pub(super) had_link: bool,
    /// Frequency of the last sample that carried one. Only samples set it, so the result does
    /// not depend on how the Wi-Fi stream and the sample stream interleave while they are read.
    pub(super) last_freq_mhz: Option<u32>,
    pub(super) wifi_freqs: Vec<(DateTime<Utc>, u32)>,
    pub(super) bands: BTreeMap<String, BandAcc>,
    pub(super) prev_wifi_counters: Option<PrevWifiCounters>,
    pub(super) tx_retries_total: u64,
    pub(super) tx_failed_total: u64,
    pub(super) beacon_loss_total: u64,
    pub(super) wifi_counter_secs: f64,
}

/// What the host (the measuring device) reported during the session.
#[derive(Default)]
pub(super) struct HostAcc {
    /// Host samples seen.
    pub(super) samples: u64,
    /// Time-sorted after `seal`.
    pub(super) throttled_at: Vec<DateTime<Utc>>,
    pub(super) power_save_ifaces: BTreeSet<String>,
    /// Readings of the power-save state, and how many of them said "on".
    pub(super) power_save_known: u64,
    pub(super) power_save_on: u64,
    pub(super) clock_unsynced: bool,
    pub(super) max_cpu: Option<f64>,
    pub(super) max_temp: Option<f64>,
}
