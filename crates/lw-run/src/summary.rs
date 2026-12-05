//! Totals of one run of a session: what `summary.json` says when the session closes.

use super::Ctx;
use crate::clock;
use crate::live::LiveSnapshot;
use crate::model::*;
use std::collections::BTreeMap;
use std::time::Duration;

#[cfg(test)]
mod tests;

/// Totals for summary.json.
#[derive(Default)]
pub(crate) struct Summary {
    pub(crate) ticks: u64,
    state_s: BTreeMap<String, BTreeMap<String, f64>>,
    verdict_s: BTreeMap<String, f64>,
    transitions: BTreeMap<String, u64>,
}

impl Summary {
    /// One sample of one path: its debounced state, and whether that state just changed.
    pub(crate) fn path_tick(&mut self, s: &Sample, debounced: PathState, changed: bool, period: Duration) {
        if changed {
            *self.transitions.entry(s.iface.clone()).or_default() += 1;
        }
        *self.state_s.entry(s.iface.clone()).or_default().entry(debounced.as_str().to_string()).or_default() += period.as_secs_f64();
    }

    /// The layer verdict of one tick.
    pub(crate) fn verdict_tick(&mut self, v: Verdict, period: Duration) {
        *self.verdict_s.entry(v.as_str().to_string()).or_default() += period.as_secs_f64();
    }

    pub(crate) fn to_json(&self, ctx: &Ctx) -> serde_json::Value {
        let uptime_s = (clock::mono_ns().saturating_sub(ctx.started_mono)) as f64 / 1e9;
        self.json(&ctx.live.snapshot(), uptime_s)
    }

    fn json(&self, snap: &LiveSnapshot, uptime_s: f64) -> serde_json::Value {
        let total: f64 = self.verdict_s.values().sum();
        let ok: f64 = self.verdict_s.get("all_ok").copied().unwrap_or(0.0);
        // Worst verdict by time spent, excluding all_ok/unknown, for the site plan colour.
        let worst = self
            .verdict_s
            .iter()
            .filter(|(k, _)| k.as_str() != "all_ok" && k.as_str() != "unknown")
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(k, _)| k.clone())
            .unwrap_or_else(|| "all_ok".into());
        serde_json::json!({
            "v": SCHEMA_VERSION,
            "availability_pct": if total > 0.0 { 100.0 * ok / total } else { 0.0 },
            "verdict": worst,
            "ended": chrono::Utc::now(),
            "session": snap.session.as_ref().map(|s| s.session.clone()),
            "point": snap.session.as_ref().and_then(|s| s.point.clone()),
            "uptime_s": uptime_s,
            "ticks": self.ticks,
            "state_seconds": self.state_s,
            "verdict_seconds": self.verdict_s,
            "transitions": self.transitions,
            "speed": snap.speed.iter().map(|(t, r)| serde_json::json!({"ts": t, "result": r})).collect::<Vec<_>>(),
            "dropped_records": snap.dropped_records,
            "isp_hop": snap.isp_hop,
        })
    }
}
