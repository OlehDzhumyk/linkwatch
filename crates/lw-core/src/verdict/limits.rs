//! Named thresholds of the headline rule (docs/ARCHITECTURE.md, P8), with the reason for each
//! value. The analyzer's thresholds are in `analyze::limits`, the classifier's in
//! `classify::limits`.

/// When `UpstreamProblem` (ISP hop unseen) wins the headline vote, the headline names the
/// located layer (`LineProblem` or `InternetProblem`) instead only when located episodes are at
/// least this share of all episodes beyond the router (ADR 0009 addendum).
/// Engineering estimate: one short located episode must not speak for many unlocated ones, but
/// when one beyond-router episode in three saw the hop, the session has evidence for the layer.
pub(crate) const LOCATED_SHARE_MIN: f64 = 1.0 / 3.0;

/// Wi-Fi with a median signal below this is weak: the headline names it, and the support pack
/// counts it as a Wi-Fi symptom (a finding, never a headline on its own, task 0217). Common rule
/// of thumb: Wi-Fi gets unreliable at -75 dBm or weaker. The attribution has the same value in
/// `analyze::attribution::limits::WEAK_SIGNAL_DBM`, which is private to that module.
pub const WEAK_SIGNAL_DBM: f64 = -75.0;

/// In the live view a DHCP server change yields its headline to the layer sentence of a live
/// outage only when it came more than this before the outage began (task 0291). The detector
/// reads the measuring host's own lease every 5 s, so the event comes within seconds of the new
/// lease. A rogue router then takes effect at once on the gateway and DNS of that lease, but an
/// outage it causes can show later: the debounce of the path states, the neighbour (ARP) cache
/// of the old gateway, and DNS caches with common TTLs of up to 300 s. Engineering estimate: 600 s
/// covers these with margin; a change older than that does not explain an outage that begins now.
pub(crate) const DHCP_CHANGE_OLD_S: i64 = 600;
