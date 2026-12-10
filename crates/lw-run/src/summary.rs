//! Totals of one run of a session: what `summary.json` says when the session closes.
//!
//! `availability_pct` follows the rule of the report, from its one place
//! (`lw_core::analyze::availability`, tasks 0192, 0261): the session list shows it when the web
//! has not built the report of the session (docs/ARCHITECTURE.md §3.2). Without a measured path it
//! is null, never 0 (task 0297 item 1). So does the verdict of a run that measured too little to be
//! called healthy (`lw_core::verdict::unmeasured`, task 0390). Which ticks are measured is the one
//! rule `lw_core::classify::tick_class` (task 0470): `measured_pct` and `no_link_s` say how much of
//! the run was not measured, so no list shows the availability without it.

use super::Ctx;
use crate::clock;
use crate::live::LiveSnapshot;
use crate::model::*;
use lw_core::analyze::availability::{self, PathTicks};
use std::collections::BTreeMap;
use std::time::Duration;

#[cfg(test)]
mod tests;

/// Totals for summary.json.
#[derive(Default)]
pub(crate) struct Summary {
    pub(crate) ticks: u64,
    paths: BTreeMap<String, PathTicks>,
    /// Seconds without link or address of each path (the ticks that [`PathTicks`] counts as no link).
    no_link_s: BTreeMap<String, f64>,
    /// Seconds of each path that [`PathTicks`] did not count as measured (no link, no result).
    not_measured_s: BTreeMap<String, f64>,
    state_s: BTreeMap<String, BTreeMap<String, f64>>,
    /// Seconds of each verdict that the run saw, one entry per verdict. A list, because
    /// [`Verdict`] has no order and no hash; it has only a few values.
    verdict_s: Vec<(Verdict, f64)>,
    transitions: BTreeMap<String, u64>,
}

impl Summary {
    /// One sample of one path: its debounced state, and whether that state just changed.
    pub(crate) fn path_tick(&mut self, s: &Sample, debounced: PathState, changed: bool, period: Duration) {
        // The instantaneous state, as recorded: every bad tick counts, also one that the debounce hides.
        let p = self.paths.entry(s.iface.clone()).or_default();
        let (no_link, measured) = (p.no_link, p.measured);
        p.add(s.role, s.link.carrier, s.state);
        if p.no_link > no_link {
            *self.no_link_s.entry(s.iface.clone()).or_default() += period.as_secs_f64();
        }
        if p.measured == measured {
            *self.not_measured_s.entry(s.iface.clone()).or_default() += period.as_secs_f64();
        }
        if changed {
            *self.transitions.entry(s.iface.clone()).or_default() += 1;
        }
        *self.state_s.entry(s.iface.clone()).or_default().entry(debounced.as_str().to_string()).or_default() += period.as_secs_f64();
    }

    /// The layer verdict of one tick.
    pub(crate) fn verdict_tick(&mut self, v: Verdict, period: Duration) {
        match self.verdict_s.iter_mut().find(|(seen, _)| *seen == v) {
            Some((_, seconds)) => *seconds += period.as_secs_f64(),
            None => self.verdict_s.push((v, period.as_secs_f64())),
        }
    }

    pub(crate) fn to_json(&self, ctx: &Ctx) -> serde_json::Value {
        let uptime_s = (clock::mono_ns().saturating_sub(ctx.started_mono)) as f64 / 1e9;
        self.json(&ctx.live.snapshot(), uptime_s)
    }

    /// The lowest availability of the measured paths (`availability::lowest`); `None` when no path
    /// was measured. Observer episodes are not left out: only the analyzer finds them.
    fn availability_pct(&self) -> Option<f64> {
        availability::lowest(self.paths.values().map(PathTicks::pct))
    }

    /// The path that `availability_pct` names: the first measured path with the lowest availability.
    fn lowest_path(&self) -> Option<(&String, &PathTicks)> {
        let pct = |p: &PathTicks| p.pct().unwrap_or(f64::INFINITY);
        self.paths.iter().filter(|(_, p)| p.pct().is_some()).min_by(|a, b| pct(a.1).total_cmp(&pct(b.1)))
    }

    /// The measured share (whole percent, rounded down, as `analyze::Coverage::measured_pct`) of
    /// [`Self::lowest_path`] and its not-measured seconds. `None` when no path was measured.
    fn coverage(&self) -> Option<(u64, f64)> {
        let (name, p) = self.lowest_path()?;
        let pct = p.measured * 100 / (p.measured + p.no_link + p.no_result);
        Some((pct, self.not_measured_s.get(name).copied().unwrap_or(0.0)))
    }

    /// The run measured nothing or almost nothing, even on its best path.
    fn unmeasured(&self) -> bool {
        lw_core::verdict::unmeasured(self.paths.values().map(|p| (p.measured, p.no_link))).is_some()
    }

    fn json(&self, snap: &LiveSnapshot, uptime_s: f64) -> serde_json::Value {
        // The failing verdict with the most time (`Verdict::names_failure`), for the site plan colour.
        // Without one: all_ok only when some tick was healthy and enough was measured; a session
        // whose verdict was only unknown (no path had link) is not "All OK" in the session list
        // (task 0383 r1 f2), nor is one that measured almost nothing (task 0390).
        // By name: the order of `verdict_seconds`; of two equal times the later name wins.
        let by_name: BTreeMap<&str, (Verdict, f64)> = self.verdict_s.iter().map(|&(v, s)| (v.as_str(), (v, s))).collect();
        let healthy = !self.unmeasured() && self.verdict_s.iter().any(|&(v, _)| v == Verdict::AllOk);
        let worst = by_name
            .values()
            .filter(|(v, _)| v.names_failure())
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(if healthy { Verdict::AllOk } else { Verdict::Unknown }, |&(v, _)| v);
        let verdict_seconds: BTreeMap<&str, f64> = by_name.iter().map(|(&name, &(_, s))| (name, s)).collect();
        serde_json::json!({
            "v": SCHEMA_VERSION,
            "availability_pct": self.availability_pct(),
            "measured_pct": self.coverage().map(|c| c.0),
            "not_measured_s": self.coverage().map(|c| c.1),
            "no_link_s": self.no_link_s,
            "verdict": worst.as_str(),
            "ended": chrono::Utc::now(),
            "session": snap.session.as_ref().map(|s| s.session.clone()),
            "point": snap.session.as_ref().and_then(|s| s.point.clone()),
            "uptime_s": uptime_s,
            "ticks": self.ticks,
            "state_seconds": self.state_s,
            "verdict_seconds": verdict_seconds,
            "transitions": self.transitions,
            "speed": snap.speed.iter().map(|(t, r)| serde_json::json!({"ts": t, "result": r})).collect::<Vec<_>>(),
            "dropped_records": snap.dropped_records,
            "isp_hop": snap.isp_hop,
        })
    }
}
