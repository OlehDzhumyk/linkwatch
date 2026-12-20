//! Our speed test loads the WAN that every path behind the same gateway shares (rule A15 of
//! docs/INCIDENT-ATTRIBUTION.md, task 0541). A sample carries `speedtest_active` only on the
//! interface that the test runs on (task 0354), so this stage adds the test to the episodes of
//! the other paths behind the same gateway. The attribution then treats it as for the tested path:
//! with another path failing too it is a load incident, alone it is own load (A14).
//!
//! The rule lives here once: the samples keep the per-interface flag; the analyzer decides from
//! the `speed` stream and the gateways which paths share the WAN.

use super::episodes::ClosedEp;
use crate::analyze::accs::{LinkAcc, Parts};
use crate::analyze::limits::tick_floor;
use crate::model::SpeedResult;
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeSet;
use std::net::Ipv4Addr;

/// The time one speed test loaded the WAN: from the `speed` record, which the store writes when
/// the test ends. `secs` is the time of the body, so the window starts one tick earlier for the
/// connection set-up ([`SpeedLoad::of`]).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::analyze) struct SpeedLoad {
    pub iface: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

impl SpeedLoad {
    /// The load window of the test `r` that ended at `end`. A test that moved no bytes loaded
    /// nothing: `None`.
    pub(in crate::analyze) fn of(end: DateTime<Utc>, r: &SpeedResult, tick_s: f64) -> Option<Self> {
        if r.bytes == 0 || !r.secs.is_finite() || r.secs <= 0.0 {
            return None;
        }
        let lead_ms = ((r.secs + tick_floor(tick_s)) * 1000.0).round() as i64;
        Some(Self { iface: r.iface.clone(), start: end - Duration::milliseconds(lead_ms), end })
    }
}

/// Two paths share the WAN when they reached the same default gateway at some time of the
/// session. A path without a known gateway shares nothing: its drop stays network evidence.
fn share_wan(a: Option<&BTreeSet<Ipv4Addr>>, b: Option<&BTreeSet<Ipv4Addr>>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if !a.is_disjoint(b))
}

/// Adds the ticks of a speed test on another path behind the same gateway to the own speed-test
/// ticks of each episode (`flags.own.speedtest`). A count from the samples (the tested path, or an
/// old session that flagged every path) stays when it is larger. Also adds the note of the test.
pub(in crate::analyze) fn add_shared_load(episodes: &mut [ClosedEp], loads: &[SpeedLoad], links: &Parts<LinkAcc>, tick_s: f64) {
    let tick_ms = (tick_floor(tick_s) * 1000.0) as i64;
    for ep in episodes.iter_mut() {
        let mine = links.get(ep.iface.as_str()).map(|l| &l.gateways);
        let overlap_ms: i64 = loads
            .iter()
            .filter(|l| l.iface != ep.iface && share_wan(mine, links.get(l.iface.as_str()).map(|o| &o.gateways)))
            .map(|l| (ep.end.min(l.end) - ep.start.max(l.start)).num_milliseconds().max(0))
            .sum();
        if overlap_ms == 0 {
            continue;
        }
        // Each bad tick of the episode in the window counts, at least one.
        let ticks = u32::try_from((overlap_ms + tick_ms - 1) / tick_ms).unwrap_or(u32::MAX).clamp(1, ep.ticks.max(1));
        if ticks > ep.flags.own.speedtest {
            ep.flags.own.speedtest = ticks;
        }
        if !ep.context.iter().any(|m| m.code == "c_own_speed") {
            ep.context.push(crate::msg!("c_own_speed", "monitor's own speed test was running"));
        }
    }
}
