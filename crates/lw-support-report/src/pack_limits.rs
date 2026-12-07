//! Thresholds that only the support pack uses, each with its reason (task 0131). The limits that
//! the core shares with the pack (weak signal, retry rate) stay in `lw_core::limits`; the limits
//! that the pack shares with the web UI (availability bands, degraded signal) are in
//! `lw_model::limits`; the limits of the pack rules (readiness, ruled-out) are in
//! `lw_core::pack_rules::limits`.

/// This many outages per hour or more make a point poor: a call drops at least once an hour.
/// Engineering estimate.
pub(crate) const POOR_OUTAGES_PER_H: f64 = 1.0;

/// This many outages per hour or more (one in 4 hours) make a point degraded: a person notices
/// them over an evening. Engineering estimate.
pub(crate) const DEGRADED_OUTAGES_PER_H: f64 = 0.25;

/// This many micro-drops per hour or more make a point degraded. A micro-drop is short, so only
/// a frequent one matters. Engineering estimate.
pub(crate) const DEGRADED_MICRO_PER_H: f64 = 1.0;
