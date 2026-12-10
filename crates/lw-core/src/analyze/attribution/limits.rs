//! Every threshold of the detective, with the reason for its value. Table in
//! docs/INCIDENT-ATTRIBUTION.md ("Thresholds and why"). Most are engineering estimates.

/// A scan keeps the radio off-channel for a few seconds in total. Engineering estimate. It is the
/// allowance after the last scan tick; bad ticks in the measured scan tail
/// (`classify::limits::SCAN_TAIL_HOLD_S`) replace it when they are longer.
pub(super) const SCAN_BASE_S: f64 = 2.0;
/// A full multi-band scan rarely blocks the link longer than this. Engineering estimate.
pub(super) const SCAN_MAX_S: f64 = 12.0;
/// A speed test loads the line for a while after its last bad tick. Engineering estimate.
pub(super) const SPEEDTEST_BASE_S: f64 = 5.0;
/// Longest stretch a speed test can plausibly disturb the path. Engineering estimate.
pub(super) const SPEEDTEST_MAX_S: f64 = 30.0;
/// Queues need a few seconds to drain after heavy own traffic. Engineering estimate.
pub(super) const SELF_TRAFFIC_BASE_S: f64 = 5.0;
/// Longest stretch own traffic can plausibly disturb the path. Engineering estimate.
pub(super) const SELF_TRAFFIC_MAX_S: f64 = 30.0;
/// Throttling is only a hint: it can delay ticks for a short time. Engineering estimate.
pub(super) const THROTTLE_MAX_S: f64 = 15.0;
/// Low memory is only a hint: it can stall the probes for a short time. Engineering estimate.
pub(super) const LOW_MEMORY_MAX_S: f64 = 15.0;
/// A clock step distorts the timing of about one short window. Engineering estimate.
pub(super) const CLOCK_JUMP_MAX_S: f64 = 5.0;
/// A host suspend explains at most this much of an outage near it (task 0496, arch review A f1).
/// After resume the host re-associates to the access point (a few seconds) and renews its DHCP
/// lease (a few seconds more); the monitor measures nothing during the sleep itself. Bad ticks
/// after this bound are real network evidence: an ISP line that is down after resume is not
/// the host's fault. Engineering estimate; a suspend is exact only up to this bound, so the
/// observer share rule (`OBSERVER_RATIO`) does not round it up (`grade::covers`).
pub(super) const SUSPEND_RECOVER_MAX_S: f64 = 30.0;
/// A driver reset at the start explains at most this much of the outage (task 0502, review 0496
/// r1 f1). The kernel re-probes the adapter and loads its firmware (a few seconds; a USB adapter
/// re-enumerates), then the host re-associates and renews its DHCP lease: the recovery after a
/// resume (`SUSPEND_RECOVER_MAX_S`), so twice that bound. Bad ticks after it are real network
/// evidence: an ISP line that stays down is not the adapter's fault. Engineering estimate; as a
/// suspend, a reset is exact only up to this bound, so `OBSERVER_RATIO` does not round it up.
pub(super) const DRIVER_RESET_RECOVER_MAX_S: f64 = 2.0 * SUSPEND_RECOVER_MAX_S;
/// A driver reset after this offset is a consequence of the outage, not its cause. Engineering estimate.
/// For causes other than `gone` the window is at least `DRIVER_GONE_MAX_OFFSET_TICKS` ticks (task
/// 0335): the alert is stamped by the next tick, so at a 5 s tick a reset at the start shows at
/// +5 s plus the wake jitter, and a fixed 5 s window would blame the network.
pub(super) const DRIVER_RESET_MAX_OFFSET_S: f64 = 5.0;
/// An "interface gone" alert has the time of the first tick without the interface (task 0334). A
/// cause is seen at most one tick after the start, plus the wake jitter of the timer and the work
/// before the alert is sent: the same margin as a late tick (`classify::limits::OVERRUN_PERIODS`,
/// 1.5 ticks), so the two cannot drift apart. Two ticks or later is a consequence (an adapter
/// pulled during the outage).
pub(super) const DRIVER_GONE_MAX_OFFSET_TICKS: f64 = crate::classify::limits::OVERRUN_PERIODS;
// The next tick must fit in the window, and two ticks or later must stay a consequence.
const _: () = assert!(1.0 < DRIVER_GONE_MAX_OFFSET_TICKS && DRIVER_GONE_MAX_OFFSET_TICKS < 2.0);
/// Power-save delays frames and loses a few beacons (interval about 102 ms, IEEE 802.11); a long full loss is not power-save. The 2-tick limit is an engineering estimate.
pub(super) const POWER_SAVE_MAX_TICKS: u32 = 2;
/// One late tick explains at most this many ticks of wall time (task 0350; owner decision
/// 2026-12-07, review 0350 f2). A freeze blinds about 3 ticks; the bad ticks on time after it
/// are real network evidence, so a longer freeze does not explain them. An alias of
/// `analyze::limits::MAX_SAMPLE_INTERVAL_TICKS`, the bound at which stage `ingest` stops reading
/// a gap as one interval, so the two cannot drift apart. No floor in seconds.
pub(super) const OVERRUN_TICK_MAX_TICKS: f64 = crate::analyze::limits::MAX_SAMPLE_INTERVAL_TICKS;
/// Late ticks are a strong suspect when they make up at least half of the bad ticks. Engineering estimate.
pub(super) const OVERRUN_STRONG_SHARE: f64 = 0.5;
/// A channel busy this much of the time or more leaves little air time: the congested limit of
/// the UI and the pack (`lw_model::limits::BUSY_CONGESTED_PCT`), one definition (task 0361).
pub(super) const BUSY_CHANNEL_PCT: f64 = lw_model::limits::BUSY_CONGESTED_PCT;
/// A host effect that covers 80 % or more of the outage counts as covering it. Engineering estimate.
pub(super) const OBSERVER_RATIO: f64 = 0.8;
/// A host effect below 10 % of the outage is noise. Engineering estimate.
pub(super) const MIXED_RATIO: f64 = 0.1;
