//! Named thresholds of the headline rule (docs/ARCHITECTURE.md, P8), with the reason for each
//! value. The analyzer's thresholds are in `analyze::limits`, the classifier's in
//! `classify::limits`.

/// When `UpstreamProblem` (ISP hop unseen) wins the headline vote, the headline names the
/// located layer (`LineProblem` or `InternetProblem`) instead only when located incidents are at
/// least this share of all network incidents beyond the router (ADR 0009 addendum; one vote per
/// incident since task 0496).
/// Engineering estimate: one short located incident must not speak for many unlocated ones, but
/// when one beyond-router incident in three saw the hop, the session has evidence for the layer.
pub(crate) const LOCATED_SHARE_MIN: f64 = 1.0 / 3.0;

/// In the live view a DHCP server change yields its headline to the layer sentence of a live
/// outage only when it came more than this before the outage began (task 0291). The detector
/// reads the measuring host's own lease every 5 s, so the event comes within seconds of the new
/// lease. A rogue router then takes effect at once on the gateway and DNS of that lease, but an
/// outage it causes can show later: the debounce of the path states, the neighbour (ARP) cache
/// of the old gateway, and DNS caches with common TTLs of up to 300 s. Engineering estimate: 600 s
/// covers these with margin; a change older than that does not explain an outage that begins now.
pub(crate) const DHCP_CHANGE_OLD_S: i64 = 600;

/// The step beside a signal limit that `dbm::printed_dbm_for` prints for a signal that would round
/// onto the limit from the wrong side (a not weak signal above -75, a degraded one below -67): one
/// printed decimal.
pub(crate) const BESIDE_LIMIT_PRINT_STEP_DB: f64 = 0.1;

/// With no episode, a report whose most measured path has under this share of the longest seen
/// time of a path (with and without link and an address) gets `little_measured`, not a healthy
/// sentence (tasks 0390 and 0398, owner decisions 2026-12-08). Engineering estimate: under 5 % a
/// "healthy" sentence describes minutes, not the run; one measured minute of a 20 h run is 0.08 %.
pub(crate) const MIN_MEASURED_SHARE: f64 = 0.05;
