//! Named thresholds of the classifier (docs/ARCHITECTURE.md, P8). Every number that decides a
//! path state or a layer verdict is here, with the reason for its value.
//!
//! "Engineering estimate" means that no measurement backs the value yet. Such a value can
//! change when a labelled session shows it is wrong (docs/ARCHITECTURE.md §4.3).
//!
//! The defaults of the `[classify]` config keys live with their struct in the shared types
//! (`model::classify_cfg`, ADR 0007). The thresholds here are not configurable.

// ---------- thresholds in the code ----------

/// A failed DNS answer counts for the path state only from this many failures in a row.
/// Engineering estimate: DNS runs less often than ticks and one lost UDP query is common
/// (see `classify::PathClassifier::feed`).
pub const DNS_FAILS_TO_COUNT: u32 = 2;
/// A server class names the DNS cause of an incident (task 0224: `dns_router`, `dns_provider`,
/// `dns_all`) only with at least this many failed queries of that class in the incident.
/// The same rule as [`DNS_FAILS_TO_COUNT`]: one lost or refused query (a rate limit) proves nothing.
pub const DNS_CLASS_FAILS_MIN: u32 = DNS_FAILS_TO_COUNT;
/// `dns_all` (every class fails: port 53 blocked or intercepted) needs at least this many server
/// classes with queries in the incident. Rule, not a measurement: with one class, "all" is
/// that class, and a missing class is unknown, never good.
pub const DNS_ALL_MIN_CLASSES: usize = 2;
/// `Degraded` needs at least this many counted ticks in the window.
/// Engineering estimate: with fewer ticks a median and a loss share are noise.
pub const MIN_EVIDENCE_TICKS: usize = 5;
/// `Degraded` also needs counted ticks for at least one part in this many of the window
/// (2 = half of the window).
/// Engineering estimate: ticks of our own speed tests and scans do not count, so a window that
/// is mostly ours says nothing about the path.
pub const EVIDENCE_WINDOW_DIVISOR: usize = 2;
/// A tick where only some of the internet targets answered counts as this share of a failed tick.
/// Engineering estimate: one of three targets lost is a partial loss; the path still carries
/// traffic, so it weighs half.
pub const PARTIAL_LOSS_WEIGHT: f64 = 0.5;
/// Router loss counts only after at least this many lost router probes in the window.
/// Engineering estimate: one lost ICMP reply is noise whatever the percentage says.
pub const MIN_LOST_GW_PROBES: usize = 2;
/// One path in the verdict: its layer comes from that path alone (`classify::one_path`).
/// Rule, not a measurement: the count of "alone".
pub const ONE_PATH_COUNT: usize = 1;
/// A cross-path verdict needs at least this many paths.
/// Rule, not a measurement: with one path nothing can be compared, so the verdict is
/// `SinglePath`, `Unknown`, or a layer that the one path proves (ADR 0010).
pub const MIN_COMPARABLE_PATHS: usize = ONE_PATH_COUNT + 1;
/// A wired path that lost carrier still takes part in the cross-path verdict for this long (s).
/// Engineering estimate: a router failure drops all links within seconds, so a cable down for
/// longer than this is an old unplug, not evidence against the router.
pub const WIRED_LINK_LOSS_WINDOW_S: i64 = 15;
/// A path has the proof of a layer beyond the router only when the router answered in at least
/// this share of the episode's bad ticks (`classify::GatewayEvidence`, ADR 0010, ADR 0027).
/// Rule plus estimate: it must be above `1 - NEAR_STATE_SHARE` (0.75 of the ticks, stage
/// `episodes`), so an episode with a quarter of its ticks at the router or nearer never names a
/// layer beyond it; a mixed episode with 20 % of such ticks does not either. 5 % is left for
/// single lost ICMP replies of a healthy gateway in a long outage.
pub const GATEWAY_EVIDENCE_SHARE: f64 = 0.95;
/// One path alone names a layer beyond the router only with at least this many bad ticks that
/// are not our own activity (`classify::GatewayEvidence`, ADR 0010, task 0316).
/// Rule plus estimate: a share of one or two ticks is no proof, for example the one tick after
/// our 45 s speed test. The proof needs the configured debounce (`Classify::debounce_ticks`) of
/// such ticks, and this many when the debounce is lower (the `light` profile: 1 tick). It
/// equals the default debounce (`DEFAULT_DEBOUNCE_TICKS`).
pub const MIN_GATEWAY_EVIDENCE_TICKS: u32 = 3;
/// When another path fails too, a path has the proof with at least this many counted bad ticks,
/// whatever the debounce is (ADR 0027).
/// Rule, not a measurement: with one path the ticks must also show that the failure is not one
/// lost reply of the radio. Here the second path that fails at the same time shows it, so one
/// tick with a router answer in that same tick is enough. No tick is never a proof.
pub const MIN_COMPARED_EVIDENCE_TICKS: u32 = 1;
/// A path that does not have the longest outage names a layer only when its ticks with a router answer
/// are at least this share of the counted bad ticks of the longest one (`classify::cross_path`,
/// ADR 0027, task 0819).
/// Rule plus estimate: [`GATEWAY_EVIDENCE_SHARE`] (0.95) minus 0.20 for the time in which a second path
/// notices the same fault: 5 s of an outage of 25 s. It equals `1 - NEAR_STATE_SHARE` (stage
/// `episodes`): a router that is silent in a quarter of an outage or more can be its cause.
pub const LONGEST_OUTAGE_COVER_SHARE: f64 = 0.75;
/// A tick is `overrun` when it started later than this many periods after the previous tick
/// start (after a long probe run of that tick: after the end of that run), or when its probes ran
/// longer than this many periods (`run::tick`, `timing::TickClock::overrun`). The probe timeout is shorter than one period (`lw-config`
/// `validate_inputs`), so a probe phase on a responsive host always ends within one period; half a
/// period more leaves room for scheduler jitter. A longer tick means the measuring host itself was
/// stalled (CPU, disk, swap, USB reset), and its RTTs and timeouts are no network evidence. The
/// analysis reads a long probe run from the gap between two tick times (`analyze::ingest`).
pub const OVERRUN_PERIODS: f64 = 1.5;
/// The live verdict is held over at most this many late ticks in a row (`run::tick`).
/// Engineering estimate: a stall of a few seconds is a hiccup of the host; if every tick is late
/// for longer than this, the host is overloaded for good and a real outage must still be named
/// and alerted.
pub const MAX_HELD_OVERRUN_TICKS: u32 = 5;
/// A verdict marked as a possible host stall (`run::tick`) loses the mark only after this many
/// ticks on time in a row (and never fewer than `Classify::debounce_ticks`).
/// Rule plus estimate: the verdict comes from debounced path states, which keep the stall for
/// the debounce (3 ticks by default) after the host is on time again; 2 more ticks let a host
/// that just came back show that it stays on time.
pub const STALL_CLEAR_ON_TIME_TICKS: u32 = 5;

/// A tick up to this many seconds after the last tick of the monitor's own Wi-Fi scan counts as
/// part of the scan (`classify::ScanTail`): the classifier opens no outage on it, a DNS loss or a
/// slow tick on it does not count, and the analyzer marks its failure observer-caused.
/// Measured (task 0191, a 6-day Wi-Fi session): the radio comes back from the off-channel scan
/// late; 18 drop runs started 1.0 s to 2.9 s after the last scan tick, about 100 times more than
/// chance, and none started later in the window. 3 s covers 18 of 18. A longer hold would hide
/// real drops: a scan runs every 900 s, so each second of hold hides 1/900 of the time.
pub const SCAN_TAIL_HOLD_S: f64 = 3.0;

/// A run of mid-run `Unknown` ticks (no probe measured the internet) holds the debounced state for
/// at most this many TCP periods (`classify::Debounce`, task 0503). Rule: a host without ping
/// permission measures only on its TCP ticks, so the hold must cover the gap between two of them
/// with room for one lost TCP round; a longer run is a host fault (e.g. `fd_limit` on every probe),
/// and holding a bad state over it would count host-fault time as network down time.
/// Bound in time: 2 x `tcp_s` (10 s at the default 5 s, 60 s at 30 s, up to 2 days at the largest
/// `tcp_s` of 86400 s). The hold applies also on a host with ping permission, which needs none: in
/// that time a host fault during an outage still shows the outage and adds down time (review 0503
/// r1 f2).
pub const UNKNOWN_HOLD_TCP_PERIODS: u64 = 2;
/// The hold of [`UNKNOWN_HOLD_TCP_PERIODS`] is never shorter than this many ticks.
/// Engineering estimate: 10 s at the default probe interval; a few lost ticks of a busy host are
/// no reason to drop a measured state, and the default (TCP every 5 ticks) gives the same value.
pub const MIN_UNKNOWN_HOLD_TICKS: u32 = 10;

/// The hold of a run of mid-run `Unknown` ticks in ticks for the TCP period `tcp_s` and the probe
/// interval `probe_ms`: [`UNKNOWN_HOLD_TCP_PERIODS`] TCP periods in ticks (the TCP period in ticks
/// of the tick loop), at least [`MIN_UNKNOWN_HOLD_TICKS`].
pub fn unknown_hold_ticks(tcp_s: u64, probe_ms: u64) -> u32 {
    let tcp_every = (tcp_s.saturating_mul(1000) / probe_ms.max(1)).max(1);
    u32::try_from(tcp_every.saturating_mul(UNKNOWN_HOLD_TCP_PERIODS)).unwrap_or(u32::MAX).max(MIN_UNKNOWN_HOLD_TICKS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::classify_cfg::{DEGRADED_GW_RTT_MS, DEGRADED_NET_RTT_MS};

    #[test]
    fn limits_keep_their_documented_relations() {
        const { assert!(MIN_EVIDENCE_TICKS >= MIN_LOST_GW_PROBES) };
        const { assert!(EVIDENCE_WINDOW_DIVISOR >= 1) };
        const { assert!(MIN_COMPARABLE_PATHS >= 2) };
        const { assert!(STALL_CLEAR_ON_TIME_TICKS >= crate::model::classify_cfg::DEFAULT_DEBOUNCE_TICKS) };
        const { assert!(PARTIAL_LOSS_WEIGHT > 0.0 && PARTIAL_LOSS_WEIGHT <= 1.0) };
        // A mixed episode with 20 % of its ticks without a router answer proves no layer.
        const { assert!(GATEWAY_EVIDENCE_SHARE > 0.8 && GATEWAY_EVIDENCE_SHARE <= 1.0) };
        // A live outage after our own activity is recorded no earlier than its evidence counts.
        const { assert!(MIN_GATEWAY_EVIDENCE_TICKS >= crate::model::classify_cfg::DEFAULT_DEBOUNCE_TICKS) };
        // A path with a failing witness needs fewer ticks than a path alone, but never none.
        const { assert!(MIN_COMPARED_EVIDENCE_TICKS >= 1 && MIN_COMPARED_EVIDENCE_TICKS <= MIN_GATEWAY_EVIDENCE_TICKS) };
        // The answers of a part of an outage never prove more than the answers of all of it.
        const { assert!(LONGEST_OUTAGE_COVER_SHARE > 0.5 && LONGEST_OUTAGE_COVER_SHARE < GATEWAY_EVIDENCE_SHARE) };
        // The router is nearer than the internet, so its RTT limit is the lower one.
        const { assert!(DEGRADED_GW_RTT_MS < DEGRADED_NET_RTT_MS) };
        // The hold covers the measured tail (up to 2.9 s) and stays a few ticks long.
        const { assert!(SCAN_TAIL_HOLD_S >= 2.9 && SCAN_TAIL_HOLD_S <= 5.0) };
        // The hold covers more than one TCP period, so a host without ping permission is steady.
        const { assert!(UNKNOWN_HOLD_TCP_PERIODS > 1) };
        const { assert!(MIN_UNKNOWN_HOLD_TICKS > crate::model::classify_cfg::DEFAULT_DEBOUNCE_TICKS) };
    }

    /// Task 0503: the hold is 2 TCP periods in ticks, at least 10 ticks.
    #[test]
    fn the_unknown_hold_is_two_tcp_periods_and_at_least_ten_ticks() {
        for (tcp_s, probe_ms, want) in [(5, 1000, 10), (30, 1000, 60), (2, 500, 10), (30, 500, 120), (1, 1000, 10), (5, 0, 10_000)] {
            assert_eq!(unknown_hold_ticks(tcp_s, probe_ms), want, "tcp_s {tcp_s}, probe_ms {probe_ms}");
        }
    }
}
