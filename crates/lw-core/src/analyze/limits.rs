//! Named thresholds of the analyzer (docs/ARCHITECTURE.md, P8), with the reason for each value.
//!
//! "Engineering estimate" means that no measurement backs the value yet. Such a value can
//! change when a labelled session shows it is wrong (docs/ARCHITECTURE.md §4.3). The thresholds
//! of the per-tick classifier are in `classify::limits`.

/// Smallest tick length we trust; guards against a zero or tiny `tick_s`. Engineering estimate.
const MIN_TICK_S: f64 = 0.2;

/// `tick_s`, or a sample interval that stands in for it, never below [`MIN_TICK_S`]: the one
/// place for this floor, so a zero or tiny length does not blow up a rate or a dose.
pub(crate) fn tick_floor(tick_s: f64) -> f64 {
    tick_s.max(MIN_TICK_S)
}

/// Another path counts as failing too (stage `cross_path`) only when its outages cover at least
/// this share of the episode (task 0496, arch review A f3). The layer verdict of the whole episode
/// takes the state of that path, so a short blip there must not name the layer of a long outage:
/// a 4 s router blip on the cable inside a 600 s Wi-Fi outage is not a router fault. Half: the
/// other path then failed for most of the time that the two can be compared. Engineering estimate.
pub(crate) const CROSS_PATH_OVERLAP_SHARE: f64 = 0.5;

/// A time between two measured ticks counts as not measured only when it is longer than this part of
/// a tick (task 0622). Reason: the timer keeps its grid, so a tick is a few milliseconds late, and
/// one skipped tick leaves a whole tick. Engineering estimate.
pub(crate) const NOT_MEASURED_MIN_TICKS: f64 = 0.5;
/// The list of the not-measured times of a path has at most this number of entries (task 0622), 24
/// bytes each: 96 KiB per path. Reason: the memory must not grow with the session (as tasks 0238 and
/// 0615). It is one entry in 10 minutes for 30 days, much more than a healthy path has. Above it, the
/// entries that are near to each other are joined. Engineering estimate.
pub(crate) const NOT_MEASURED_MAX_SPANS: usize = 4096;

/// A path that was `Degraded` for at least this share (%) of its ticks gets a quality finding.
/// Engineering estimate: the classifier already needs 2 % loss or a slow median to say
/// `Degraded`; if that holds for one tick in twenty, a user feels it every day, while a few
/// stray windows stay below the line.
pub const DEGRADED_SHARE_PCT: f64 = 5.0;
/// A path that stayed `Degraded` for one unbroken run of at least this many seconds gets a
/// quality finding, even when the run is a small share of a long session.
/// Engineering estimate: five minutes is longer than a video call needs to fall apart and
/// longer than any single burst the 30 s classifier window can explain.
pub const DEGRADED_RUN_S: f64 = 300.0;
/// The share rule needs at least this many seconds of `Degraded` time in total.
/// Engineering estimate: a share of a very short session is noise (3 ticks of 50 are 6 %);
/// one minute is two classifier windows.
pub const DEGRADED_MIN_S: f64 = 60.0;

/// An outage that began during our own speed test counts as load-provoked only up to this length
/// (s); a longer one stays a network candidate. Engineering estimate. It is 15 s longer than the
/// 30 s that attribution gives a speed test (`SPEEDTEST_MAX_S` in `analyze::attribution::limits`).
/// The two rules answer different questions: attribution bounds how long a test can disturb the
/// path, this bound decides when an outage is too long to blame on our own load. No measurement
/// links the two values, so they stay different; making them equal is a behaviour change.
pub const LOAD_EPISODE_MAX_S: f64 = 45.0;

/// A session longer than this many days gets the "too long" limit line (docs/LIMITS.md); exactly
/// this long does not. Owner decision O3 (docs/RELEASE-1.0.md): longer sessions are not supported
/// until the continuous mode (task 0326). The analyzer memory grows with the session.
pub const LONG_SESSION_DAYS: u32 = 30;

/// Two samples of a run further apart than this are not one interval of their byte deltas but a
/// forward clock step or a suspend: then the nominal tick is used. A late tick takes seconds, not
/// more. The limit is the larger of this and [`MAX_SAMPLE_INTERVAL_TICKS`] ticks.
pub const MAX_SAMPLE_INTERVAL_S: f64 = 10.0;
/// With a long tick (the Light profile: 5 s) one skipped tick is a little longer than
/// [`MAX_SAMPLE_INTERVAL_S`] (10.003 s); the nominal tick would then halve the time and double
/// the rate (review 8 S1). Two skipped ticks are three ticks plus the wake-up jitter of the
/// loop (milliseconds; the timer keeps its grid), so half a tick more is still one real interval.
pub const MAX_SAMPLE_INTERVAL_TICKS: f64 = 3.5;

/// A monitor restart gap longer than this (s) is a named monitor gap (see [`named_gap`]).
/// Engineering estimate: shorter gaps are a normal service restart.
pub const START_GAP_MIN_S: f64 = 5.0;

/// The length (s) of the monitor gap that `ev` ends, when the report names it in `monitor_gaps`:
/// a restart with `gap_s` above [`START_GAP_MIN_S`], or a host suspend. The one rule for the
/// notices, the `monitor_gap` blinds, the cut episodes (ADR 0011) and the session gaps.
pub fn named_gap(ev: &crate::model::EventKind) -> Option<f64> {
    use crate::model::EventKind;
    match ev {
        EventKind::Start { gap_s: Some(g), .. } if *g > START_GAP_MIN_S => Some(*g),
        EventKind::SuspendGap { secs } if *secs > 0.0 => Some(*secs),
        _ => None,
    }
}

/// A named monitor gap ends at most this far (s) from the first tick of a path after it: the
/// `start` event comes just before the first tick, a suspend event in the tick that sees the jump.
/// Engineering estimate: 5 ticks of 1 s, room for a slow first probe round and for a suspend
/// event that comes one tick late, and still short, so a path that is first seen later saw its
/// outage begin. Task 0337 found no real data for it: the one committed restart
/// (`upgrade-v0.13.0`) puts the first tick 0.12 s after the `start`, but its synthetic generator
/// sets that delay, and no golden session has a suspend.
pub(crate) const RUN_START_SLACK_S: i64 = 5;

/// A minute of channel busy time below this share (%) is never an anomaly, however quiet the channel
/// usually is (task 0198). Source: one vendor's voice guideline, "keep below 20 % for clear audio"
/// (Plasma Cloud, <https://support.plasma-cloud.com/hc/en-us/articles/12710618586141>); other
/// vendors' values not checked. It is not a measurement of ours.
pub const BUSY_ANOMALY_FLOOR_PCT: f64 = 20.0;

/// An episode takes the ISP hop as known when it was known in at least one tick of this many that
/// have the episode state, that is, in half of them or more. Engineering estimate: a hop that was
/// unknown in most of those ticks must not name a layer.
pub(crate) const ISP_KNOWN_ONE_IN: u32 = 2;

/// The router layer of a path counts as not measured when the gateway answered in less than this
/// share of the ticks that can tell (`GatewayReplies::silent`, task 0525). Such a tick has a
/// gateway reply, or an internet reply without one: then the path worked and the router only
/// dropped our probe. Engineering estimate: a router that limits ICMP still answers most probes of
/// one per second; below half, the usual tick says nothing about the router.
pub(crate) const GATEWAY_REPLY_MIN_SHARE: f64 = 0.5;
/// The share above needs at least this many such ticks. One classifier window
/// (`DEFAULT_WINDOW_TICKS`): a few lost replies at the start of a session are no habit of the
/// router.
pub(crate) const GATEWAY_REPLY_MIN_TICKS: u64 = 30;
/// "The router answered no probe" needs at least this many probes. Engineering estimate: a live
/// session that loses its first probes has no silent router. When a router loses even 1 probe in 10
/// by chance, 5 lost in a row at the start come once in 100 000 sessions.
pub(crate) const GATEWAY_SILENT_MIN_PROBES: u64 = 5;

/// The Markdown anomaly list prints at most this many periods, the longest, so a long session stays readable.
pub const MARKDOWN_ANOMALY_LINES: usize = 100;

/// A metric needs at least this many minutes (half an hour) before its median says what is usual.
/// Engineering estimate.
pub(crate) const ANOMALY_MIN_MINUTES: usize = 30;
/// The robust spread (MAD) is at least this, so a flat series does not divide by zero. A numeric
/// guard, not a threshold of the network.
pub(crate) const ANOMALY_MAD_FLOOR: f64 = 1e-6;
/// MAD times this is the standard deviation of normally distributed data (1 / 0.6745, the usual
/// consistency constant), so `z` counts in sigmas.
pub(crate) const MAD_TO_SIGMA: f64 = 1.4826;
/// A minute closer than this to the median (ms, dB or %) is no anomaly: on a flat 1 ms baseline,
/// 1 ms more is many sigmas and nobody feels it. Engineering estimate.
pub(crate) const ANOMALY_MIN_DEVIATION: f64 = 5.0;
/// The length (s) of one value of an anomaly series: the series has one value per minute.
pub(crate) const ANOMALY_BUCKET_S: i64 = 60;
/// An anomalous minute that starts at most this long (s) after an interval ends joins it, so one
/// rough period is not a list of single minutes. Engineering estimate.
pub(crate) const ANOMALY_MERGE_GAP_S: i64 = 180;

/// The timer pattern needs at least this many episodes (three gaps) to see a period.
/// Engineering estimate.
pub(crate) const TIMER_MIN_EPISODES: usize = 4;
/// Drops that repeat with a mean period at or below this (s) are flapping, not a timer.
/// Engineering estimate.
pub(crate) const TIMER_MIN_PERIOD_S: f64 = 60.0;
/// Gaps count as regular when their standard deviation is below this part of their mean.
/// Engineering estimate.
pub(crate) const TIMER_MAX_SPREAD: f64 = 0.15;
/// The same-hour pattern needs at least this many outages (longer than a micro-drop); fewer fall
/// into one hour by chance. Engineering estimate.
pub(crate) const HOUR_PATTERN_MIN_OUTAGES: u32 = 4;
/// At least this share of the outages in one local hour is a pattern; an even spread gives each
/// hour about 4 %. Engineering estimate.
pub(crate) const HOUR_PATTERN_MIN_SHARE: f64 = 0.4;
/// The evening pattern needs at least this many drops. Engineering estimate.
pub(crate) const EVENING_PATTERN_MIN_DROPS: usize = 5;
/// More than this share of the drops in the evening hours is a pattern; an even spread puts 25 %
/// there. Engineering estimate.
pub(crate) const EVENING_PATTERN_SHARE: f64 = 0.6;

/// A probe interval above this (s), the default, gets a note that shorter drops can be missed.
pub(crate) const RESOLUTION_NOTE_TICK_S: f64 = 1.0;
/// An evening speed below this part of the overall median is evening congestion.
/// Engineering estimate.
pub(crate) const EVENING_SPEED_RATIO: f64 = 0.6;
/// The evening speed median needs this many evening tests (task 0541): one or two slow tests are
/// the household's own use or chance, not congestion. Engineering estimate.
pub(crate) const EVENING_SPEED_MIN_TESTS: usize = 4;
/// ... on this many local days: one bad evening is no pattern. Engineering estimate.
pub(crate) const EVENING_SPEED_MIN_DAYS: usize = 3;
/// Internet RTT during speed tests this far (ms) above idle is bufferbloat. Engineering estimate.
pub(crate) const BUFFERBLOAT_RTT_RISE_MS: f64 = 100.0;
/// More access point switches than this in a session point to a booster that pulls the client.
/// Engineering estimate.
pub(crate) const ROAMS_FINDING_ABOVE: u32 = 5;
/// A median busy share above this is a busy-channel finding (and, with RX busy, airtime
/// saturation): the crowded limit of the UI colours (`lw_model::limits::BUSY_CROWDED_PCT`), so a
/// finding never names a channel that the UI shows as good (task 0361).
pub(crate) const BUSY_FINDING_PCT: f64 = lw_model::limits::BUSY_CROWDED_PCT;
/// With a busy channel, a median RX share (%) above this says that other devices hold the airtime.
/// Engineering estimate.
pub(crate) const RX_BUSY_FINDING_PCT: f64 = 30.0;
/// This many stalls from airtime congestion are an airtime finding, whatever the medians say.
/// Engineering estimate.
pub(crate) const AIRTIME_MIN_STALLS: u32 = 3;
/// Evening internet RTT p95 of at least this multiple of off-peak is a spike. Engineering estimate.
pub(crate) const EVENING_RTT_RATIO: f64 = 2.0;
/// The evening spike must also add at least this many ms, so a doubling of a few ms does not count.
/// Engineering estimate.
pub(crate) const EVENING_RTT_RISE_MS: f64 = 25.0;
/// The evening spike blames the shared line only while the median router RTT (ms) is below this.
/// Engineering estimate.
pub(crate) const EVENING_RTT_MAX_GW_MS: f64 = 20.0;
/// An evening median of LAN devices of at least this multiple of off-peak is an increase.
/// Engineering estimate.
pub(crate) const LAN_EVENING_RATIO: f64 = 1.5;
/// The increase must also be at least this many devices, so 2 to 3 does not count.
/// Engineering estimate.
pub(crate) const LAN_EVENING_RISE: f64 = 3.0;

/// A path with at least this much not-measured time (s) gets the coverage line (`f_coverage`) and
/// shows its coverage next to its availability on every surface (task 0470). Reason: below one
/// minute the line is noise; a restart gap is about 10 to 30 s.
pub const COVERAGE_NOTE_MIN_S: u64 = 60;

/// What a clean failure leaves of a polluted outage is no `not_confirmed` row in the comparison when
/// it is shorter than this (s) (task 0599, from 0412 r2 f2). Reason: a clean observer that sees the
/// same outage starts and ends a few ticks apart, which leaves edges such as 2395 to 2398 s; a
/// reader would count them as outages. Engineering estimate: some ticks of the slowest profile (5 s).
/// An outage is a row at any length when at least the clock tolerance (2 s) is between it and the
/// clean failure.
pub(crate) const SHORT_PART_S: i64 = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_keep_their_documented_relations() {
        // One run that meets the run rule also meets the minimum of the share rule.
        const { assert!(DEGRADED_RUN_S >= DEGRADED_MIN_S) };
        const { assert!(DEGRADED_SHARE_PCT > 0.0 && DEGRADED_SHARE_PCT < 100.0) };
    }

    #[test]
    fn tick_floor_raises_only_a_tiny_tick() {
        for (tick_s, want) in [(0.0, 0.2), (0.1, 0.2), (1.0, 1.0)] {
            assert_eq!(tick_floor(tick_s), want, "tick_s {tick_s}");
        }
    }
}
